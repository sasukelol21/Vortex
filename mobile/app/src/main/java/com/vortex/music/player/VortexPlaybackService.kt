package com.vortex.music.player

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.audiofx.Equalizer
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import java.util.concurrent.ConcurrentHashMap
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaLibraryService.MediaLibrarySession
import androidx.media3.session.MediaSession
import com.google.common.util.concurrent.ListenableFuture
import com.vortex.music.MainActivity
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.guava.future
import okhttp3.OkHttpClient
import java.util.concurrent.TimeUnit
import kotlin.math.roundToInt

/**
 * Native AndroidX Media3 background playback service with:
 * - Full 3-button lock-screen & notification controls (Previous | Play/Pause | Next) + Bluetooth skip
 * - Auto-pause when headphones disconnect (`handleAudioBecomingNoisy`)
 * - Immediate stop & notification removal when the user swipes Vortex away from Recent Apps
 * - Playback resumption: Android's media card after a reboot, and headphone play with the app closed
 * - Lazy native Android Equalizer attached to ExoPlayer's audioSessionId
 */
class VortexPlaybackService : MediaLibraryService() {

    private var mediaSession: MediaLibrarySession? = null
    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    @OptIn(UnstableApi::class)
    private val sessionCallback = object : MediaLibrarySession.Callback {
        override fun onPlaybackResumption(
            mediaSession: MediaSession,
            controller: MediaSession.ControllerInfo,
        ): ListenableFuture<MediaSession.MediaItemsWithStartPosition> = serviceScope.future {
            val (item, positionMs) = VortexPlayerController.getInstance(applicationContext).resumptionItem()
                ?: throw UnsupportedOperationException("Nothing to resume")
            MediaSession.MediaItemsWithStartPosition(listOf(item), 0, positionMs)
        }
    }
    private var player: ExoPlayer? = null
    private var equalizer: Equalizer? = null
    private var transitionWakeLock: PowerManager.WakeLock? = null
    private val mainHandler = Handler(Looper.getMainLooper())

    companion object {
        @Volatile
        private var instance: VortexPlaybackService? = null

        @Volatile
        var onSkipNext: (() -> Unit)? = null

        @Volatile
        var onSkipPrevious: (() -> Unit)? = null

        @Volatile
        var onTrackEnded: (() -> Unit)? = null

        @Volatile
        var onAutoTransition: ((String) -> Unit)? = null

        /** Called when the app is swiped away, so the UI side lets go of the service. */
        @Volatile
        var onShutdown: (() -> Unit)? = null

        @Volatile
        var currentUserAgent: String =
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"

        private val uriUserAgents = ConcurrentHashMap<String, String>()

        fun registerUserAgent(url: String, ua: String) {
            if (uriUserAgents.size > 32) uriUserAgents.clear()
            uriUserAgents[url] = ua
            currentUserAgent = ua
        }

        fun userAgentFor(uri: Uri): String {
            return uriUserAgents[uri.toString()] ?: currentUserAgent
        }

        fun acquireTransitionWakeLock() {
            instance?.acquireWakeLockInternal()
        }

        fun releaseTransitionWakeLock() {
            instance?.releaseWakeLockInternal()
        }

        /** Direct playback hook inside the Foreground Service so track changes work even while screen is locked/Doze. */
        fun playDirect(item: MediaItem): Boolean {
            val svc = instance ?: return false
            val exo = svc.player ?: return false
            svc.mainHandler.post {
                try {
                    exo.setMediaItem(item)
                    exo.prepare()
                    exo.play()
                } catch (_: Throwable) {
                }
            }
            return true
        }

        /**
         * Jumps to the already pre-loaded next song, so skipping does not resolve or buffer it again.
         * Must be called on the main thread; returns false when that song is not ready in the player.
         */
        fun advanceToPrequeued(mediaId: String): Boolean {
            if (Looper.myLooper() != Looper.getMainLooper()) return false
            val exo = instance?.player ?: return false
            return try {
                val next = exo.currentMediaItemIndex + 1
                if (exo.playbackState == Player.STATE_IDLE || next >= exo.mediaItemCount ||
                    exo.getMediaItemAt(next).mediaId != mediaId
                ) {
                    false
                } else {
                    exo.seekTo(next, 0L)
                    exo.play()
                    true
                }
            } catch (_: Throwable) {
                false
            }
        }

        /**
         * Pre-queues the next MediaItem directly inside ExoPlayer's native playlist while the current
         * song is still playing. When the current song ends (even with the screen locked under HyperOS/MIUI),
         * ExoPlayer advances gaplessly inside its native audio thread without ever hitting STATE_ENDED!
         */
        fun setNextMediaItemDirect(nextItem: MediaItem?) {
            val svc = instance ?: return
            val exo = svc.player ?: return
            svc.mainHandler.post {
                try {
                    val curIdx = exo.currentMediaItemIndex
                    val count = exo.mediaItemCount
                    if (curIdx >= 0 && count > curIdx + 1) {
                        exo.removeMediaItems(curIdx + 1, count)
                    }
                    if (nextItem != null && count > 0) {
                        exo.addMediaItem(nextItem)
                    }
                    // Songs already played are not needed in the player's list.
                    if (curIdx > 0) {
                        exo.removeMediaItems(0, curIdx)
                    }
                } catch (_: Throwable) {
                }
            }
        }

        fun setRepeatOne(enabled: Boolean) {
            val svc = instance ?: return
            val exo = svc.player ?: return
            svc.mainHandler.post {
                try {
                    exo.repeatMode = if (enabled) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF
                } catch (_: Throwable) {
                }
            }
        }

        fun applyEqualizer(enabled: Boolean, bandsDb: List<Float>) {
            instance?.updateEqualizer(enabled, bandsDb)
        }

        fun applySpeedPitch(speed: Float, pitch: Float) {
            try {
                instance?.player?.playbackParameters = PlaybackParameters(
                    speed.coerceIn(0.5f, 2.0f),
                    pitch.coerceIn(0.5f, 2.0f),
                )
            } catch (_: Throwable) {
            }
        }
    }

    @OptIn(UnstableApi::class)
    override fun onCreate() {
        super.onCreate()
        instance = this

        val okHttp = OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(25, TimeUnit.SECONDS)
            .followRedirects(true)
            .build()

        val dataSourceFactory = VortexChunkedDataSource.Factory(
            context = this,
            okHttp = okHttp,
            userAgentProvider = { uri -> userAgentFor(uri) },
        )

        val audioAttrs = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()

        val loadControl = DefaultLoadControl.Builder()
            .setBufferDurationsMs(
                /* minBufferMs = */ 30_000,
                /* maxBufferMs = */ 120_000,
                /* bufferForPlaybackMs = */ 1_200,
                /* bufferForPlaybackAfterRebufferMs = */ 2_500,
            )
            .setPrioritizeTimeOverSizeThresholds(true)
            .build()

        val exo = ExoPlayer.Builder(this)
            .setMediaSourceFactory(
                DefaultMediaSourceFactory(dataSourceFactory)
                    // Keep retrying through short signal drops instead of failing the song.
                    .setLoadErrorHandlingPolicy(DefaultLoadErrorHandlingPolicy(8))
            )
            .setLoadControl(loadControl)
            .setAudioAttributes(audioAttrs, /* handleAudioFocus = */ true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()

        // Directly detect gapless auto-transitions AND track completion inside the Foreground Service
        exo.addListener(object : Player.Listener {
            override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
                if (reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO && mediaItem != null) {
                    acquireWakeLockInternal()
                    val mid = mediaItem.mediaId
                    mainHandler.post { onAutoTransition?.invoke(mid) }
                }
            }

            override fun onPlaybackStateChanged(playbackState: Int) {
                when (playbackState) {
                    Player.STATE_ENDED -> {
                        acquireWakeLockInternal()
                        mainHandler.post { onTrackEnded?.invoke() }
                    }
                    Player.STATE_READY -> {
                        releaseWakeLockInternal()
                    }
                }
            }
        })

        // Buffer the first seconds of the next song ahead of time.
        exo.setPreloadConfiguration(ExoPlayer.PreloadConfiguration(10_000_000L))

        player = exo

        // Wrap ExoPlayer so Android Media Notification & Lock Screen ALWAYS render
        // Previous | Play/Pause | Next in the exact centered 3-button layout,
        // and route hardware/lock-screen skip actions straight into Vortex's queue!
        val sessionPlayer = object : ForwardingPlayer(exo) {
            override fun getAvailableCommands(): Player.Commands {
                return super.getAvailableCommands().buildUpon()
                    .addAll(
                        Player.COMMAND_SEEK_TO_PREVIOUS,
                        Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
                        Player.COMMAND_SEEK_TO_NEXT,
                        Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                    )
                    .build()
            }

            override fun isCommandAvailable(command: Int): Boolean {
                return when (command) {
                    Player.COMMAND_SEEK_TO_PREVIOUS,
                    Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
                    Player.COMMAND_SEEK_TO_NEXT,
                    Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM -> true
                    else -> super.isCommandAvailable(command)
                }
            }

            override fun hasNextMediaItem(): Boolean = true
            override fun hasPreviousMediaItem(): Boolean = true

            override fun seekToNext() {
                mainHandler.post { onSkipNext?.invoke() }
            }

            override fun seekToNextMediaItem() {
                mainHandler.post { onSkipNext?.invoke() }
            }

            override fun seekToPrevious() {
                mainHandler.post { onSkipPrevious?.invoke() }
            }

            override fun seekToPreviousMediaItem() {
                mainHandler.post { onSkipPrevious?.invoke() }
            }

            // Some headphones send "rewind" / "fast forward" instead of previous / next.
            override fun seekBack() {
                mainHandler.post { onSkipPrevious?.invoke() }
            }

            override fun seekForward() {
                mainHandler.post { onSkipNext?.invoke() }
            }
        }

        val openIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pendingActivity = PendingIntent.getActivity(
            this,
            0,
            openIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

        mediaSession = MediaLibrarySession.Builder(this, sessionPlayer, sessionCallback)
            .setSessionActivity(pendingActivity)
            .build()

        // The system can start this service without opening the app: the queue lives in the controller.
        VortexPlayerController.getInstance(applicationContext)
    }

    private fun initEqualizer(sessionId: Int) {
        if (sessionId == C.AUDIO_SESSION_ID_UNSET || sessionId <= 0) return
        try {
            equalizer?.release()
            equalizer = Equalizer(0, sessionId)
        } catch (_: Throwable) {
            equalizer = null
        }
    }

    private fun updateEqualizer(enabled: Boolean, bandsDb: List<Float>) {
        if (!enabled && equalizer == null) return
        if (equalizer == null) {
            player?.audioSessionId?.let { initEqualizer(it) }
        }
        val eq = equalizer ?: return
        try {
            eq.enabled = enabled
            if (!enabled) return
            val count = eq.numberOfBands.toInt().coerceAtLeast(1)
            val range = eq.bandLevelRange
            val minMb = range[0].toInt()
            val maxMb = range[1].toInt()
            for (i in 0 until count) {
                val srcIdx = if (count == 1) 0 else (i * (bandsDb.size - 1)) / (count - 1)
                val db = bandsDb.getOrElse(srcIdx) { 0f }.coerceIn(-12f, 12f)
                val mb = (db * 100f).roundToInt().coerceIn(minMb, maxMb).toShort()
                eq.setBandLevel(i.toShort(), mb)
            }
        } catch (_: Throwable) {
            // Some devices restrict AudioEffect when idle
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaLibrarySession? = mediaSession

    /**
     * Spotify-style swipe-to-close behavior:
     * Swiping Vortex out of Recent Apps immediately stops playback and clears the media notification,
     * while simply minimizing/locking the phone continues background playback normally.
     */
    override fun onTaskRemoved(rootIntent: Intent?) {
        // Order matters: the app's controller keeps the service bound, so it has to let go first,
        // and the session and player are released here instead of waiting for onDestroy.
        instance = null
        mainHandler.removeCallbacksAndMessages(null)
        try {
            onShutdown?.invoke()
        } catch (_: Throwable) {
        }
        try {
            player?.run {
                pause()
                stop()
                clearMediaItems()
            }
            mediaSession?.let {
                removeSession(it)
                it.release()
            }
            mediaSession = null
            player?.release()
            player = null
            stopForeground(STOP_FOREGROUND_REMOVE)
        } catch (_: Throwable) {
        }
        releaseWakeLockInternal()
        stopSelf()
        super.onTaskRemoved(rootIntent)
    }

    private fun acquireWakeLockInternal() {
        try {
            if (transitionWakeLock == null) {
                val pm = getSystemService(Context.POWER_SERVICE) as? PowerManager
                transitionWakeLock = pm?.newWakeLock(
                    PowerManager.PARTIAL_WAKE_LOCK,
                    "Vortex::TrackTransitionWakeLock",
                )?.apply {
                    setReferenceCounted(false)
                }
            }
            transitionWakeLock?.acquire(25_000L)
        } catch (_: Throwable) {
        }
    }

    private fun releaseWakeLockInternal() {
        try {
            transitionWakeLock?.let { wl ->
                if (wl.isHeld) wl.release()
            }
        } catch (_: Throwable) {
        }
    }

    override fun onDestroy() {
        instance = null
        serviceScope.cancel()
        releaseWakeLockInternal()
        transitionWakeLock = null
        try {
            equalizer?.release()
        } catch (_: Throwable) {
        }
        equalizer = null
        mediaSession?.release()
        mediaSession = null
        player?.release()
        player = null
        super.onDestroy()
    }
}
