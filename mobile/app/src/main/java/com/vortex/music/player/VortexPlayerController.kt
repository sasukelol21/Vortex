package com.vortex.music.player

import kotlinx.coroutines.withContext
import java.io.File
import com.vortex.music.model.BackupProfile
import com.vortex.music.model.BackupFile
import com.vortex.music.model.CustomStyle
import com.vortex.music.model.AppStyle
import android.content.ComponentName
import android.content.Context
import android.net.Uri
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.vortex.music.BuildConfig
import com.vortex.music.data.AppUpdater
import com.vortex.music.data.DownloadStore
import com.vortex.music.data.InnertubeClient
import com.vortex.music.data.LocalMusicScanner
import com.vortex.music.data.ResumeState
import com.vortex.music.data.SoundCloudClient
import com.vortex.music.data.SpotifyImporter
import com.vortex.music.data.UpdateRelease
import com.vortex.music.data.VortexStore
import com.vortex.music.model.AlbumPage
import com.vortex.music.model.AppLanguage
import com.vortex.music.model.AppSettings
import com.vortex.music.model.ArtistPage
import com.vortex.music.model.LyricLine
import com.vortex.music.model.MOBILE_EQ_PRESETS
import com.vortex.music.model.PersistedState
import com.vortex.music.model.Playlist
import com.vortex.music.model.ProfileIndex
import com.vortex.music.model.RepeatMode
import com.vortex.music.model.SearchBundle
import com.vortex.music.model.SearchEntity
import com.vortex.music.model.SearchEntityKind
import com.vortex.music.model.ShareLinkCodec
import com.vortex.music.model.StatsData
import com.vortex.music.model.ThemeMode
import com.vortex.music.model.TrackItem
import com.vortex.music.model.TrackSource
import com.vortex.music.model.UserProfile
import com.vortex.music.model.VortexI18n
import com.vortex.music.model.VortexThemeId
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.guava.await
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull
import java.util.UUID
import kotlin.random.Random

data class VortexUiState(
    val profiles: List<UserProfile> = emptyList(),
    val activeProfileId: String? = null,
    val askProfileOnLaunch: Boolean = true,
    val showProfileGate: Boolean = true,
    val settings: AppSettings = AppSettings(),
    val queue: List<TrackItem> = emptyList(),
    val queueIndex: Int = -1,
    val isPlaying: Boolean = false,
    val isLoadingTrack: Boolean = false,
    val positionMs: Long = 0L,
    val durationMs: Long = 0L,
    val lyrics: List<LyricLine> = emptyList(),
    val lyricsLoading: Boolean = false,
    val discoverTracks: List<TrackItem> = emptyList(),
    val discoverLoading: Boolean = false,
    val stopAfterCurrent: Boolean = false,
    val localTracks: List<TrackItem> = emptyList(),
    val likedTracks: List<TrackItem> = emptyList(),
    val downloadedTracks: List<TrackItem> = emptyList(),
    val downloadingIds: Set<String> = emptySet(),
    val playlists: List<Playlist> = emptyList(),
    val history: List<TrackItem> = emptyList(),
    val recentSearches: List<String> = emptyList(),
    val stats: StatsData = StatsData(),
    val searchQuery: String = "",
    val searchBundle: SearchBundle = SearchBundle(),
    val searching: Boolean = false,
    val activeArtist: ArtistPage? = null,
    val artistLoading: Boolean = false,
    val activeAlbum: AlbumPage? = null,
    val albumLoading: Boolean = false,
    val sleepRemainingSec: Long? = null,
    val importing: Boolean = false,
    val importProgressText: String? = null,
    val updateChecking: Boolean = false,
    val updateDownloading: Boolean = false,
    val updateProgressPct: Int = 0,
    val updateAvailable: UpdateRelease? = null,
    val updateStatusText: String? = null,
    val toast: String? = null,
) {
    val currentTrack: TrackItem?
        get() = queue.getOrNull(queueIndex)

    val activeProfile: UserProfile?
        get() = profiles.find { it.id == activeProfileId }

    fun isLiked(trackId: String): Boolean = likedTracks.any { it.id == trackId }

    fun isDownloaded(trackId: String): Boolean = downloadedTracks.any { it.id == trackId }
}

class VortexPlayerController(private val appContext: Context) {
    companion object {
        @Volatile
        private var sharedInstance: VortexPlayerController? = null

        fun getInstance(context: Context): VortexPlayerController {
            return sharedInstance ?: synchronized(this) {
                sharedInstance ?: VortexPlayerController(context.applicationContext).also {
                    sharedInstance = it
                }
            }
        }
    }

    private val errorHandler = CoroutineExceptionHandler { _, err ->
        _state.update { it.copy(isLoadingTrack = false, isPlaying = false) }
        showToast("Error: ${err.localizedMessage ?: err.javaClass.simpleName}")
    }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate + errorHandler)
    private val store = VortexStore(appContext)
    private val downloads = DownloadStore(appContext)
    private val downloadQueue = Channel<TrackItem>(Channel.UNLIMITED)
    private var downloadFailures = 0
    private val api = InnertubeClient()
    private val sc = SoundCloudClient()
    private val updater = AppUpdater()
    private val importer = SpotifyImporter(api)

    private val _state = MutableStateFlow(VortexUiState())
    val state: StateFlow<VortexUiState> = _state.asStateFlow()

    private var controller: MediaController? = null
    private var discoverJob: Job? = null
    private var playJob: Job? = null
    private var prequeueJob: Job? = null
    private var artistAllSongsJob: Job? = null
    private var searchJob: Job? = null
    private var sleepDeadlineMs: Long? = null
    private var lastTickAtMs: Long = System.currentTimeMillis()
    private var unsavedListenedMs: Long = 0L
    private var toastJob: Job? = null
    private var consecutiveErrors: Int = 0
    private var lastTrackEndedAtMs: Long = 0L
    private var retriedTrackId: String? = null
    private var retryCount = 0
    private var lastRetryAtMs = 0L
    private var retryJob: Job? = null
    private var bufferingSinceMs = 0L
    private var lastResumeSaveMs = 0L
    private val connectLock = Mutex()
    private val startupLoaded = CompletableDeferred<Unit>()
    private var prequeuedNextIndex: Int = -1
    private var prequeuedTrackId: String? = null
    // Tracks added with "Play next": they win over shuffle while they sit right after the current one.
    private val forcedNextIds = mutableSetOf<String>()
    private val spToYtCache = java.util.concurrent.ConcurrentHashMap<String, String>()

    init {
        VortexPlaybackService.onSkipNext = { nextTrack() }
        VortexPlaybackService.onSkipPrevious = { prevTrack() }
        VortexPlaybackService.onTrackEnded = { onTrackEnded() }
        VortexPlaybackService.onAutoTransition = { mediaId -> onNativeAutoTransition(mediaId) }
        VortexPlaybackService.onShutdown = { onServiceShutdown() }
        scope.launch {
            val idx = store.loadIndex()
            val activeId = idx.activeProfileId?.takeIf { id -> idx.profiles.any { it.id == id } }
                ?: idx.profiles.firstOrNull()?.id
            val saved = if (activeId != null) {
                store.loadProfile(activeId, migrateLegacyIfMissing = true)
            } else {
                PersistedState()
            }
            VortexI18n.current = saved.settings.language
            val offline = downloads.load()
            _state.update {
                it.copy(
                    profiles = idx.profiles,
                    activeProfileId = activeId,
                    askProfileOnLaunch = idx.askOnLaunch,
                    showProfileGate = idx.askOnLaunch || idx.profiles.isEmpty(),
                    settings = saved.settings,
                    likedTracks = saved.likedTracks,
                    downloadedTracks = offline,
                    playlists = saved.playlists,
                    history = saved.history,
                    recentSearches = saved.recentSearches,
                    stats = saved.stats,
                )
            }
            try {
                restoreResume(activeId)
            } finally {
                startupLoaded.complete(Unit)
            }
            connectMediaSession()
            refreshLocalMusic()
            loadDiscoverIfNeeded()
            startTicker()
            AppUpdater.cleanupUpdateCache(appContext)
            checkForUpdates(silent = true)
        }
    }

    init {
        scope.launch { runDownloads() }
    }

    /** Saves songs for offline listening, one at a time. */
    fun downloadTracks(tracks: List<TrackItem>) {
        val s = _state.value
        val pending = tracks.distinctBy { it.id }.filter {
            it.source != TrackSource.Local && it.id !in s.downloadingIds && !s.isDownloaded(it.id)
        }
        if (pending.isEmpty()) {
            showToast(VortexI18n.t("Ya están descargadas", "Already downloaded"))
            return
        }
        _state.update { it.copy(downloadingIds = it.downloadingIds + pending.map { t -> t.id }) }
        showToast(VortexI18n.t("Descargando… deja Vortex abierta", "Downloading… keep Vortex open"))
        pending.forEach { downloadQueue.trySend(it) }
    }

    fun cancelDownloads() {
        _state.update { it.copy(downloadingIds = emptySet()) }
    }

    fun removeDownload(track: TrackItem) {
        _state.update { s ->
            s.copy(
                downloadedTracks = s.downloadedTracks.filterNot { it.id == track.id },
                downloadingIds = s.downloadingIds - track.id,
            )
        }
        scope.launch {
            downloads.delete(track.id)
            downloads.saveIndex(_state.value.downloadedTracks)
        }
    }

    private suspend fun runDownloads() {
        for (track in downloadQueue) {
            // Removed from the set means it was cancelled while waiting.
            if (track.id !in _state.value.downloadingIds) continue
            startupLoaded.await()
            val ok = downloadOne(track) || downloadOne(track)
            val wanted = track.id in _state.value.downloadingIds
            if (ok && wanted) {
                _state.update { s ->
                    s.copy(downloadedTracks = listOf(track) + s.downloadedTracks.filterNot { it.id == track.id })
                }
                downloads.saveIndex(_state.value.downloadedTracks)
            } else if (ok) {
                downloads.delete(track.id)
            } else if (wanted) {
                downloadFailures += 1
            }
            _state.update { it.copy(downloadingIds = it.downloadingIds - track.id) }
            if (_state.value.downloadingIds.isEmpty()) {
                showToast(
                    if (downloadFailures == 0) VortexI18n.t("Descargas terminadas", "Downloads finished")
                    else VortexI18n.t("No se pudieron descargar $downloadFailures", "$downloadFailures downloads failed")
                )
                downloadFailures = 0
            }
        }
    }

    private suspend fun downloadOne(track: TrackItem): Boolean = try {
        val remote = resolveRemote(track)
        if (remote == null) {
            false
        } else {
            val url = remote.uri.toString()
            downloads.download(
                trackId = track.id,
                url = url,
                userAgent = VortexPlaybackService.userAgentFor(remote.uri),
                isHls = remote.mimeType == MimeTypes.APPLICATION_M3U8 || url.contains(".m3u8"),
            )
            true
        }
    } catch (e: kotlinx.coroutines.CancellationException) {
        throw e
    } catch (_: Throwable) {
        if (!track.id.startsWith("sc:")) api.invalidateStreamCache(spToYtCache[track.id] ?: track.id)
        false
    }

    private suspend fun connectMediaSession() {
        connectLock.withLock { connectLocked() }
    }

    private suspend fun connectLocked() {
        if (controller?.isConnected == true) return
        try {
            val token = SessionToken(appContext, ComponentName(appContext, VortexPlaybackService::class.java))
            val ctrl = MediaController.Builder(appContext, token).buildAsync().await()
            ctrl.addListener(object : Player.Listener {
                override fun onIsPlayingChanged(isPlaying: Boolean) {
                    _state.update { it.copy(isPlaying = isPlaying) }
                    if (!isPlaying) saveResumeAsync()
                }

                override fun onPlaybackStateChanged(playbackState: Int) {
                    if (playbackState == Player.STATE_ENDED) {
                        onTrackEnded()
                    } else if (playbackState == Player.STATE_READY) {
                        consecutiveErrors = 0
                        val dur = ctrl.duration.takeIf { it > 0L }
                        _state.update { s ->
                            s.copy(
                                isLoadingTrack = false,
                                durationMs = dur ?: s.durationMs,
                            )
                        }
                        val cfg = _state.value.settings
                        VortexPlaybackService.applyEqualizer(cfg.eqEnabled, cfg.eqBands)
                        VortexPlaybackService.applySpeedPitch(cfg.speed, cfg.pitch)
                        // Playback resumed by the system arrives with a single song: queue the next one.
                        if (ctrl.mediaItemCount == 1 && prequeuedTrackId == null && prequeueJob?.isActive != true && playJob?.isActive != true) {
                            prequeueNextTrack()
                        }
                    }
                }

                override fun onPlayerError(error: PlaybackException) {
                    val curTrack = _state.value.currentTrack
                    val resumePos = (ctrl.currentPosition.takeIf { it > 0L } ?: _state.value.positionMs).coerceAtLeast(0L)
                    // Mid-song recovery: NEVER skip to the next song on a transient chunk/stream error!
                    // Instead, invalidate the cached URL, re-resolve a fresh stream for the SAME song, and resume at resumePos!
                    if (curTrack != null && retrySameTrack(curTrack, resumePos, if (resumePos > 5_000L) 6 else 3)) return
                    _state.update { it.copy(isLoadingTrack = false, isPlaying = false) }
                    if (resumePos > 10_000L) {
                        // Stay on this song; pressing play carries on from here.
                        _state.update { it.copy(positionMs = resumePos) }
                        showToast(VortexI18n.t("Se cortó la conexión. Pulsa play para seguir", "Connection lost. Press play to continue"))
                        return
                    }
                    consecutiveErrors += 1
                    if (consecutiveErrors <= 2 && _state.value.queue.size > 1) {
                        showToast(VortexI18n.t("No se pudo reproducir — saltando a la siguiente…", "Could not play — skipping to next…"))
                        nextTrack()
                    } else {
                        consecutiveErrors = 0
                        showToast(VortexI18n.t("Sin conexión o pista no disponible", "Offline or track unavailable"))
                    }
                }
            })
            controller?.release()
            controller = ctrl
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (_: Throwable) {
            showToast(VortexI18n.t("Iniciando motor de audio…", "Starting audio engine…"))
        }
    }

    /** Fresh attempts on the same song, with a growing pause so a short signal drop can pass. */
    private fun retrySameTrack(track: TrackItem, resumePos: Long, maxAttempts: Int = 3): Boolean {
        val now = System.currentTimeMillis()
        if (retriedTrackId != track.id || now - lastRetryAtMs > 60_000L) retryCount = 0
        if (retryCount >= maxAttempts) return false
        retriedTrackId = track.id
        lastRetryAtMs = now
        val wait = longArrayOf(0L, 2_000L, 4_000L, 8_000L, 12_000L, 16_000L)[retryCount.coerceAtMost(5)]
        retryCount += 1
        val ytId = if (track.id.startsWith("sp:")) spToYtCache[track.id] else track.id
        if (!ytId.isNullOrBlank()) api.invalidateStreamCache(ytId)
        VortexPlaybackService.acquireTransitionWakeLock()
        bufferingSinceMs = 0L
        retryJob?.cancel()
        retryJob = scope.launch {
            delay(wait)
            // At least 1 ms so the retry is not counted as a new play.
            if (_state.value.currentTrack?.id == track.id) startCurrentTrack(resumeFromMs = resumePos.coerceAtLeast(1L))
        }
        return true
    }

    private fun saveResumeAsync() {
        val s = _state.value
        val pid = s.activeProfileId ?: return
        if (s.queueIndex !in s.queue.indices) return
        val from = (s.queueIndex - 50).coerceAtLeast(0)
        val to = (from + 200).coerceAtMost(s.queue.size)
        val snapshot = ResumeState(pid, s.queue.subList(from, to).toList(), s.queueIndex - from, s.positionMs)
        scope.launch { store.saveResume(snapshot) }
    }

    private suspend fun restoreResume(profileId: String?) {
        val saved = store.loadResume() ?: return
        if (saved.profileId != profileId || saved.index !in saved.queue.indices) return
        _state.update {
            if (it.queue.isNotEmpty()) it else it.copy(
                queue = saved.queue,
                queueIndex = saved.index,
                positionMs = saved.positionMs,
                durationMs = saved.queue[saved.index].durationMs,
            )
        }
    }

    /**
     * Song and position for Android's "resume playback" card (after a reboot) and for the
     * play button of headphones when the app is closed.
     */
    suspend fun resumptionItem(): Pair<MediaItem, Long>? {
        startupLoaded.await()
        val s = _state.value
        val track = s.currentTrack ?: return null
        val built = withTimeoutOrNull(4_000L) {
            try {
                buildPlayableMediaItem(track)
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Throwable) {
                null
            }
        }
        // With no network yet (just after booting) the card still shows the song; playing it
        // then goes through the normal retry, which fetches a fresh stream.
        val item = built?.first ?: MediaItem.Builder()
            .setMediaId(track.id)
            .setUri(Uri.parse("https://offline.invalid/"))
            .setMediaMetadata(
                MediaMetadata.Builder()
                    .setTitle(track.title)
                    .setArtist(track.artist)
                    .apply { track.bestCoverUrl()?.let { setArtworkUri(Uri.parse(it)) } }
                    .build()
            )
            .build()
        if (controller?.isConnected != true) scope.launch { connectMediaSession() }
        return item to s.positionMs
    }

    private fun startTicker() {
        scope.launch {
            while (isActive) {
                delay(400L)
                val now = System.currentTimeMillis()
                val dt = (now - lastTickAtMs).coerceIn(0L, 2000L)
                lastTickAtMs = now

                val ctrl = controller
                // An empty player reports position 0; keep the restored one until something is loaded.
                val hasItem = ctrl != null && ctrl.mediaItemCount > 0
                val pos = if (ctrl != null && hasItem) ctrl.currentPosition.coerceAtLeast(0L) else _state.value.positionMs
                val dur = ctrl?.duration?.takeIf { hasItem && it > 0L } ?: _state.value.durationMs
                val playing = ctrl?.isPlaying == true

                val sleepRem = sleepDeadlineMs?.let { dl ->
                    val rem = ((dl - now) / 1000L).coerceAtLeast(0L)
                    if (rem == 0L) {
                        sleepDeadlineMs = null
                        ctrl?.pause()
                        showToast(VortexI18n.t("Temporizador finalizado — música pausada", "Sleep timer ended — music paused"))
                        null
                    } else rem
                }

                // Stuck loading for 15 s while it should be playing: ask for a fresh stream.
                val stuck = ctrl != null && ctrl.playWhenReady &&
                    ctrl.playbackState == Player.STATE_BUFFERING && !_state.value.isLoadingTrack
                if (!stuck) {
                    bufferingSinceMs = 0L
                } else if (bufferingSinceMs == 0L) {
                    bufferingSinceMs = now
                } else if (now - bufferingSinceMs > 15_000L) {
                    bufferingSinceMs = 0L
                    _state.value.currentTrack?.let { retrySameTrack(it, pos) }
                }

                if (playing && now - lastResumeSaveMs >= 5_000L) {
                    lastResumeSaveMs = now
                    saveResumeAsync()
                }

                if (playing) {
                    unsavedListenedMs += dt
                    if (unsavedListenedMs >= 5_000L) {
                        val add = unsavedListenedMs
                        unsavedListenedMs = 0L
                        _state.update { s ->
                            s.copy(stats = s.stats.copy(totalListenedMs = s.stats.totalListenedMs + add))
                        }
                        persistAsync()
                    }
                }

                _state.update { s ->
                    s.copy(
                        positionMs = pos,
                        durationMs = if (dur > 0L) dur else s.durationMs,
                        isPlaying = playing,
                        sleepRemainingSec = sleepRem,
                    )
                }
            }
        }
    }

    fun showToast(msg: String) {
        _state.update { it.copy(toast = msg) }
        toastJob?.cancel()
        toastJob = scope.launch {
            delay(3200L)
            _state.update { it.copy(toast = null) }
        }
    }

    private fun persistAsync() {
        val s = _state.value
        val pid = s.activeProfileId ?: return
        val snapshot = PersistedState(
            settings = s.settings,
            likedTracks = s.likedTracks,
            playlists = s.playlists,
            history = s.history.take(80),
            recentSearches = s.recentSearches.take(15),
            stats = s.stats,
        )
        scope.launch { store.saveProfile(pid, snapshot) }
    }

    private fun persistIndexAsync() {
        val s = _state.value
        val idx = ProfileIndex(
            profiles = s.profiles,
            activeProfileId = s.activeProfileId,
            askOnLaunch = s.askProfileOnLaunch,
        )
        scope.launch { store.saveIndex(idx) }
    }

    fun selectProfile(profileId: String) {
        val target = _state.value.profiles.find { it.id == profileId } ?: return
        val switching = _state.value.activeProfileId != profileId
        if (switching) {
            persistAsync()
            controller?.pause()
            forcedNextIds.clear()
        }
        scope.launch {
            val loaded = store.loadProfile(profileId, migrateLegacyIfMissing = false)
            // It may have been deleted while loading.
            if (_state.value.profiles.none { it.id == profileId }) return@launch
            VortexI18n.current = loaded.settings.language
            _state.update {
                it.copy(
                    activeProfileId = profileId,
                    showProfileGate = false,
                    settings = loaded.settings,
                    likedTracks = loaded.likedTracks,
                    playlists = loaded.playlists,
                    history = loaded.history,
                    recentSearches = loaded.recentSearches,
                    stats = loaded.stats,
                    queue = if (switching) emptyList() else it.queue,
                    queueIndex = if (switching) -1 else it.queueIndex,
                    isPlaying = if (switching) false else it.isPlaying,
                    discoverTracks = if (switching) emptyList() else it.discoverTracks,
                    stopAfterCurrent = false,
                )
            }
            persistIndexAsync()
            loadDiscoverIfNeeded(force = switching)
            VortexPlaybackService.applySpeedPitch(loaded.settings.speed, loaded.settings.pitch)
            VortexPlaybackService.applyEqualizer(loaded.settings.eqEnabled, loaded.settings.eqBands)
            showToast(VortexI18n.t("Perfil activo: ${target.name}", "Active profile: ${target.name}"))
        }
    }

    fun createProfile(
        name: String,
        colorHex: Long,
        avatarUrl: String? = null,
        avatarArtist: String? = null,
    ) {
        val clean = name.trim()
        if (clean.isEmpty()) return
        val wasEmpty = _state.value.profiles.isEmpty()
        val newProfile = UserProfile(
            id = UUID.randomUUID().toString(),
            name = clean,
            colorHex = colorHex,
            avatarUrl = avatarUrl,
            avatarArtist = avatarArtist,
        )
        _state.update { it.copy(profiles = it.profiles + newProfile) }
        persistIndexAsync()
        scope.launch {
            if (wasEmpty) {
                // Migrate any existing pre-profile playlists/likes into the user's very first created profile!
                store.loadProfile(newProfile.id, migrateLegacyIfMissing = true)
            }
            selectProfile(newProfile.id)
        }
    }

    fun updateProfile(
        profileId: String,
        name: String,
        colorHex: Long,
        avatarUrl: String?,
        avatarArtist: String?,
    ) {
        val clean = name.trim()
        if (clean.isEmpty()) return
        _state.update { s ->
            s.copy(
                profiles = s.profiles.map { p ->
                    if (p.id == profileId) {
                        p.copy(
                            name = clean,
                            colorHex = colorHex,
                            avatarUrl = avatarUrl,
                            avatarArtist = avatarArtist,
                        )
                    } else p
                }
            )
        }
        persistIndexAsync()
        showToast(VortexI18n.t("Perfil actualizado", "Profile updated"))
    }

    suspend fun searchArtistsForAvatar(query: String): List<SearchEntity> {
        val q = query.trim()
        if (q.length < 2) return emptyList()
        val bundle = api.search(q)
        val out = mutableListOf<SearchEntity>()
        val seen = mutableSetOf<String>()
        bundle.topEntity?.takeIf { it.kind == SearchEntityKind.Artist && !it.coverUrl.isNullOrBlank() }?.let {
            if (seen.add(it.title.lowercase())) out.add(it)
        }
        for (art in bundle.artists) {
            if (!art.coverUrl.isNullOrBlank() && seen.add(art.title.lowercase())) {
                out.add(art)
                if (out.size >= 6) break
            }
        }
        return out
    }

    fun deleteProfile(profileId: String) {
        val wasActive = _state.value.activeProfileId == profileId
        if (wasActive) stopAndClearQueue()
        _state.update {
            val nextList = it.profiles.filterNot { p -> p.id == profileId }
            val base = it.copy(
                profiles = nextList,
                showProfileGate = it.showProfileGate || wasActive || nextList.isEmpty(),
            )
            if (!wasActive) {
                base
            } else {
                // Drop the deleted profile's data and leave no active profile, so nothing
                // can be saved until the user picks one and it is loaded from disk.
                base.copy(
                    activeProfileId = null,
                    likedTracks = emptyList(),
                    playlists = emptyList(),
                    history = emptyList(),
                    recentSearches = emptyList(),
                    stats = StatsData(),
                    discoverTracks = emptyList(),
                )
            }
        }
        persistIndexAsync()
        scope.launch { store.deleteProfileFile(profileId) }
        scope.launch(Dispatchers.IO) { deleteWallpapers(profileId, keep = null) }
        showToast(VortexI18n.t("Perfil eliminado", "Profile deleted"))
    }

    private fun stopAndClearQueue() {
        playJob?.cancel()
        prequeueJob?.cancel()
        prequeuedNextIndex = -1
        prequeuedTrackId = null
        forcedNextIds.clear()
        unsavedListenedMs = 0L
        controller?.stop()
        controller?.clearMediaItems()
        _state.update {
            it.copy(
                queue = emptyList(),
                queueIndex = -1,
                isPlaying = false,
                isLoadingTrack = false,
                positionMs = 0L,
                durationMs = 0L,
                lyrics = emptyList(),
                lyricsLoading = false,
            )
        }
    }

    fun openProfileGate() {
        persistAsync()
        _state.update { it.copy(showProfileGate = true) }
    }

    fun toggleAskProfileOnLaunch() {
        _state.update { it.copy(askProfileOnLaunch = !it.askProfileOnLaunch) }
        persistIndexAsync()
    }

    fun refreshLocalMusic() {
        scope.launch {
            val found = LocalMusicScanner.scan(appContext)
            _state.update { it.copy(localTracks = found) }
        }
    }

    /** Recommendations built from what this profile listens to and likes. */
    fun loadDiscoverIfNeeded(force: Boolean = false) {
        if (!force && (_state.value.discoverTracks.isNotEmpty() || discoverJob?.isActive == true)) return
        discoverJob?.cancel()
        discoverJob = scope.launch {
            val s = _state.value
            val profileId = s.activeProfileId
            _state.update { it.copy(discoverLoading = true) }
            val liked = s.likedTracks + s.playlists.flatMap { it.tracks }
            // Recent listening first, plus some favourites; one seed per artist.
            val seeds = (s.history.take(12) + liked.shuffled().take(8))
                .filter { it.source != TrackSource.Local }
                .distinctBy { it.artist.trim().lowercase() }
                .take(12)
                .shuffled()
                .take(5)
            val known = s.history + liked
            var tracks = if (seeds.isEmpty()) emptyList() else api.fetchRecommendations(seeds, known)
            if (tracks.isEmpty()) tracks = api.fetchDiscoverTracks()
            // Do not show one profile's recommendations in another one.
            if (_state.value.activeProfileId == profileId) {
                _state.update {
                    it.copy(
                        discoverTracks = if (tracks.isNotEmpty()) tracks else it.discoverTracks,
                        discoverLoading = false,
                    )
                }
            }
        }
    }

    // ---- Estilo, fondo y animaciones ----

    private fun updateSettings(persist: Boolean = true, change: (AppSettings) -> AppSettings) {
        _state.update { it.copy(settings = change(it.settings)) }
        if (persist) persistAsync()
    }

    fun setStyle(style: AppStyle) = updateSettings { it.copy(style = style) }

    fun setCustomStyle(custom: CustomStyle, persist: Boolean = true) =
        updateSettings(persist) { it.copy(style = AppStyle.Custom, custom = custom) }

    fun setWallpaperLook(dim: Float, blur: Float, persist: Boolean = true) =
        updateSettings(persist) { it.copy(wallpaperDim = dim.coerceIn(0f, 0.9f), wallpaperBlur = blur.coerceIn(0f, 30f)) }

    fun saveSettingsNow() = persistAsync()

    fun toggleAnimations() = updateSettings { it.copy(animationsEnabled = !it.animationsEnabled) }

    fun setWallpaper(uri: Uri) {
        val profileId = _state.value.activeProfileId ?: return
        scope.launch {
            val saved = withContext(Dispatchers.IO) { copyWallpaper(uri, profileId) }
            if (saved == null) {
                showToast(VortexI18n.t("No se pudo usar esa imagen (máximo 20 MB)", "Could not use that image (20 MB max)"))
            } else if (_state.value.activeProfileId == profileId) {
                updateSettings { it.copy(wallpaperPath = saved) }
            }
        }
    }

    fun clearWallpaper() {
        val profileId = _state.value.activeProfileId ?: return
        updateSettings { it.copy(wallpaperPath = null) }
        scope.launch(Dispatchers.IO) { deleteWallpapers(profileId, keep = null) }
    }

    private fun wallpaperPrefix(profileId: String): String =
        "wallpaper_" + profileId.replace(Regex("[^A-Za-z0-9_-]"), "_") + "_"

    private fun deleteWallpapers(profileId: String, keep: File?) {
        val prefix = wallpaperPrefix(profileId)
        appContext.filesDir.listFiles()?.forEach { f ->
            if (f.name.startsWith(prefix) && f.name != keep?.name) f.delete()
        }
    }

    private fun copyWallpaper(uri: Uri, profileId: String): String? {
        val target = File(appContext.filesDir, wallpaperPrefix(profileId) + System.currentTimeMillis())
        return try {
            val input = appContext.contentResolver.openInputStream(uri) ?: return null
            var total = 0L
            input.use { src ->
                target.outputStream().use { out ->
                    val buf = ByteArray(64 * 1024)
                    while (true) {
                        val n = src.read(buf)
                        if (n < 0) break
                        total += n
                        if (total > 20L * 1024 * 1024) throw java.io.IOException("too large")
                        out.write(buf, 0, n)
                    }
                }
            }
            deleteWallpapers(profileId, keep = target)
            target.absolutePath
        } catch (_: Throwable) {
            target.delete()
            null
        }
    }

    // ---- Cola ----

    fun moveInQueue(from: Int, to: Int) {
        val s = _state.value
        if (from !in s.queue.indices || to !in s.queue.indices || from == to) return
        val current = s.currentTrack
        val list = s.queue.toMutableList()
        val item = list.removeAt(from)
        list.add(to, item)
        val newIndex = when {
            s.queueIndex == from -> to
            from < s.queueIndex && to >= s.queueIndex -> s.queueIndex - 1
            from > s.queueIndex && to <= s.queueIndex -> s.queueIndex + 1
            else -> s.queueIndex
        }
        if (current == null) return
        _state.update { it.copy(queue = list, queueIndex = newIndex) }
        prequeueNextTrack()
    }

    fun toggleStopAfterCurrent() {
        _state.update { it.copy(stopAfterCurrent = !it.stopAfterCurrent) }
        prequeueNextTrack()
    }

    // ---- Copia de seguridad ----

    fun exportBackup(uri: Uri) {
        persistAsync()
        scope.launch {
            val s = _state.value
            val entries = s.profiles.map { p ->
                val saved = store.loadProfile(p.id, migrateLegacyIfMissing = false)
                // The wallpaper is a file on this phone, so it is not part of the copy.
                BackupProfile(p, saved.copy(settings = saved.settings.copy(wallpaperPath = null)))
            }
            val ok = withContext(Dispatchers.IO) {
                try {
                    val out = appContext.contentResolver.openOutputStream(uri, "wt")
                        ?: return@withContext false
                    out.use { it.write(store.encodeBackup(BackupFile(profiles = entries)).toByteArray(Charsets.UTF_8)) }
                    true
                } catch (_: Throwable) {
                    false
                }
            }
            showToast(
                if (ok) VortexI18n.t("Copia guardada (${entries.size} perfiles)", "Backup saved (${entries.size} profiles)")
                else VortexI18n.t("No se pudo guardar la copia", "Could not save the backup")
            )
        }
    }

    /** Adds the profiles in the file as new ones; nothing already on the phone is overwritten. */
    fun importBackup(uri: Uri) {
        scope.launch {
            val backup = withContext(Dispatchers.IO) {
                try {
                    val input = appContext.contentResolver.openInputStream(uri)
                        ?: return@withContext null
                    val bytes = input.use { src ->
                        val out = java.io.ByteArrayOutputStream()
                        val buf = ByteArray(64 * 1024)
                        while (true) {
                            val n = src.read(buf)
                            if (n < 0) break
                            out.write(buf, 0, n)
                            if (out.size() > 20 * 1024 * 1024) return@withContext null
                        }
                        out.toByteArray()
                    }
                    store.decodeBackup(String(bytes, Charsets.UTF_8))
                } catch (_: Throwable) {
                    null
                }
            }
            if (backup == null || backup.app != "vortex" || backup.profiles.isEmpty()) {
                showToast(VortexI18n.t("Ese archivo no es una copia de Vortex", "That file is not a Vortex backup"))
                return@launch
            }
            val added = backup.profiles.take(20).map { entry ->
                val profile = entry.profile.copy(id = UUID.randomUUID().toString())
                val st = entry.state
                store.saveProfile(
                    profile.id,
                    st.copy(
                        settings = st.settings.copy(wallpaperPath = null),
                        history = st.history.take(80),
                        recentSearches = st.recentSearches.take(15),
                    ),
                )
                profile
            }
            _state.update { it.copy(profiles = it.profiles + added) }
            persistIndexAsync()
            showToast(VortexI18n.t("Recuperados ${added.size} perfiles", "Restored ${added.size} profiles"))
        }
    }

    fun playFromList(tracks: List<TrackItem>, index: Int) {
        if (tracks.isEmpty() || index !in tracks.indices) return
        consecutiveErrors = 0
        forcedNextIds.clear()
        _state.update {
            it.copy(
                queue = tracks,
                queueIndex = index,
                stopAfterCurrent = false,
                positionMs = 0L,
                durationMs = tracks[index].durationMs,
            )
        }
        startCurrentTrack()
    }

    fun playShuffled(tracks: List<TrackItem>) {
        if (tracks.isEmpty()) return
        val shuffled = tracks.shuffled()
        _state.update { it.copy(settings = it.settings.copy(shuffle = true)) }
        persistAsync()
        playFromList(shuffled, 0)
    }

    fun playQueueIndex(index: Int) {
        val q = _state.value.queue
        if (index !in q.indices) return
        _state.update { it.copy(queueIndex = index, positionMs = 0L, durationMs = q[index].durationMs) }
        startCurrentTrack()
    }

    fun playNext(track: TrackItem) {
        val s = _state.value
        if (s.queue.isEmpty() || s.queueIndex < 0) {
            playFromList(listOf(track), 0)
            return
        }
        val nextList = s.queue.toMutableList()
        nextList.add((s.queueIndex + 1).coerceAtMost(nextList.size), track)
        forcedNextIds.add(track.id)
        _state.update { it.copy(queue = nextList) }
        prequeueNextTrack()
        showToast(VortexI18n.t("«${track.title}» sonará a continuación", "\"${track.title}\" will play next"))
    }

    fun enqueue(track: TrackItem) {
        val s = _state.value
        if (s.queue.isEmpty() || s.queueIndex < 0) {
            playFromList(listOf(track), 0)
            return
        }
        _state.update { it.copy(queue = it.queue + track) }
        prequeueNextTrack()
        showToast(VortexI18n.t("«${track.title}» añadida a la cola", "\"${track.title}\" added to queue"))
    }

    fun enqueueAll(tracks: List<TrackItem>) {
        if (tracks.isEmpty()) return
        val s = _state.value
        if (s.queue.isEmpty() || s.queueIndex < 0) {
            playFromList(tracks, 0)
            return
        }
        _state.update { it.copy(queue = it.queue + tracks) }
        prequeueNextTrack()
        showToast(VortexI18n.t("${tracks.size} canciones añadidas a la cola", "${tracks.size} songs added to queue"))
    }

    fun saveTracksAsPlaylist(title: String, tracks: List<TrackItem>) {
        if (tracks.isEmpty()) return
        val clean = title.trim().ifBlank { "Playlist" }
        val pl = Playlist(
            id = "pl-${System.currentTimeMillis()}-${Random.nextInt(1000, 9999)}",
            title = clean,
            tracks = tracks.distinctBy { it.id },
        )
        _state.update { it.copy(playlists = listOf(pl) + it.playlists) }
        persistAsync()
        showToast(VortexI18n.t("Playlist «$clean» guardada (${pl.tracks.size} pistas)", "Saved playlist \"$clean\" (${pl.tracks.size} tracks)"))
    }

    fun removeFromQueue(index: Int) {
        val s = _state.value
        if (index !in s.queue.indices || index == s.queueIndex) return
        val next = s.queue.toMutableList().apply { removeAt(index) }
        val newIdx = if (index < s.queueIndex) s.queueIndex - 1 else s.queueIndex
        _state.update { it.copy(queue = next, queueIndex = newIdx) }
        prequeueNextTrack()
    }

    private class RemoteAudio(val uri: Uri, val mimeType: String?, val durationMs: Long?)

    private suspend fun resolveRemote(track: TrackItem): RemoteAudio? {
        val mediaUri: Uri
        var mimeType: String? = null
        var resolvedDur: Long? = null

        when {
            track.source == TrackSource.SoundCloud -> {
                val scStream = sc.resolveAudioStream(track.id)
                if (scStream != null) {
                    VortexPlaybackService.registerUserAgent(scStream.url, scStream.userAgent)
                    mediaUri = Uri.parse(scStream.url)
                    if (scStream.isHls) mimeType = MimeTypes.APPLICATION_M3U8
                    resolvedDur = scStream.durationMs
                } else {
                    val ytFallback = api.search("${track.artist} ${track.title}").songs.firstOrNull()
                    val ytStream = ytFallback?.let { api.resolveAudioStream(it.id) } ?: return null
                    VortexPlaybackService.registerUserAgent(ytStream.url, ytStream.userAgent)
                    mediaUri = Uri.parse(ytStream.url)
                    resolvedDur = ytStream.durationMs
                }
            }
            else -> {
                val ytId = if (track.id.startsWith("sp:")) {
                    spToYtCache[track.id] ?: run {
                        val hit = api.searchFirstSongFast("${track.artist} ${track.title}") ?: return null
                        spToYtCache[track.id] = hit.id
                        hit.id
                    }
                } else {
                    track.id
                }
                val stream = api.resolveAudioStream(ytId)
                if (stream != null) {
                    VortexPlaybackService.registerUserAgent(stream.url, stream.userAgent)
                    mediaUri = Uri.parse(stream.url)
                    resolvedDur = stream.durationMs
                } else {
                    val scFallback = sc.searchTracks("${track.artist} ${track.title}", limit = 3).firstOrNull()
                    val scStream = scFallback?.let { sc.resolveAudioStream(it.id) } ?: return null
                    VortexPlaybackService.registerUserAgent(scStream.url, scStream.userAgent)
                    mediaUri = Uri.parse(scStream.url)
                    if (scStream.isHls) mimeType = MimeTypes.APPLICATION_M3U8
                    resolvedDur = scStream.durationMs
                }
            }
        }

        return RemoteAudio(mediaUri, mimeType, resolvedDur)
    }

    private suspend fun buildPlayableMediaItem(track: TrackItem): Pair<MediaItem, Long?>? {
        // A downloaded copy wins: it starts at once and needs no connection.
        val saved = downloads.localFile(track.id)
        val audio = when {
            saved != null -> RemoteAudio(Uri.fromFile(saved), null, null)
            track.source == TrackSource.Local && !track.localUri.isNullOrBlank() ->
                RemoteAudio(Uri.parse(track.localUri), null, null)
            else -> resolveRemote(track) ?: return null
        }
        val mediaUri = audio.uri
        val mimeType = audio.mimeType
        val resolvedDur = audio.durationMs

        val meta = MediaMetadata.Builder()
            .setTitle(track.title)
            .setArtist(track.artist)
            .setAlbumTitle(track.album.ifBlank { "Vortex" })
            .apply {
                track.bestCoverUrl()?.let { setArtworkUri(Uri.parse(it)) }
            }
            .build()

        val item = MediaItem.Builder()
            .setMediaId(track.id)
            .setUri(mediaUri)
            .apply { mimeType?.let { setMimeType(it) } }
            .setMediaMetadata(meta)
            .build()

        return item to resolvedDur
    }

    private fun computeNextIndex(s: VortexUiState): Int {
        if (s.queue.isEmpty()) return -1
        return when {
            s.queue.getOrNull(s.queueIndex + 1)?.id in forcedNextIds -> s.queueIndex + 1
            s.settings.shuffle && s.queue.size > 1 -> {
                var pick = Random.nextInt(s.queue.size)
                if (pick == s.queueIndex) pick = (pick + 1) % s.queue.size
                pick
            }
            s.queueIndex + 1 < s.queue.size -> s.queueIndex + 1
            s.settings.repeat == RepeatMode.All -> 0
            else -> -1
        }
    }

    /**
     * Resolves and appends the next track directly into ExoPlayer's native playlist while the current
     * track is still playing — guaranteeing gapless background playback even when the screen is off!
     */
    private fun prequeueNextTrack() {
        prequeueJob?.cancel()
        val s = _state.value
        val curId = s.currentTrack?.id ?: return
        val repeatOne = s.settings.repeat == RepeatMode.One && !s.stopAfterCurrent
        VortexPlaybackService.setRepeatOne(repeatOne)
        // Nothing is queued in the player when it has to stop (or repeat) after this song.
        if (repeatOne || s.stopAfterCurrent) {
            prequeuedNextIndex = -1
            prequeuedTrackId = null
            VortexPlaybackService.setNextMediaItemDirect(null)
            return
        }
        val nextIdx = computeNextIndex(s)
        val nextTrack = s.queue.getOrNull(nextIdx)
        if (nextTrack == null) {
            prequeuedNextIndex = -1
            prequeuedTrackId = null
            VortexPlaybackService.setNextMediaItemDirect(null)
            return
        }
        // Until the new one is ready, whatever was queued before must not be used.
        prequeuedNextIndex = -1
        prequeuedTrackId = null
        prequeueJob = scope.launch {
            var built: Pair<MediaItem, Long?>? = null
            for (wait in longArrayOf(0L, 3_000L, 10_000L)) {
                delay(wait)
                built = buildOrNull(nextTrack)
                if (built != null) break
            }
            val ready = built ?: return@launch
            if (_state.value.currentTrack?.id != curId) return@launch
            prequeuedNextIndex = nextIdx
            prequeuedTrackId = nextTrack.id
            VortexPlaybackService.setNextMediaItemDirect(ready.first)
            // Also fetch the address of the one after, for quick double skips.
            val now = _state.value
            if (!now.settings.shuffle) now.queue.getOrNull(nextIdx + 1)?.let { buildOrNull(it) }
        }
    }

    private suspend fun buildOrNull(track: TrackItem): Pair<MediaItem, Long?>? = try {
        buildPlayableMediaItem(track)
    } catch (e: kotlinx.coroutines.CancellationException) {
        throw e
    } catch (_: Throwable) {
        null
    }

    private fun onNativeAutoTransition(mediaId: String) {
        val s = _state.value
        val targetIdx = if (prequeuedNextIndex in s.queue.indices && s.queue[prequeuedNextIndex].id == mediaId) {
            prequeuedNextIndex
        } else {
            s.queue.indexOfFirst { it.id == mediaId }
        }
        if (targetIdx !in s.queue.indices) return
        val track = s.queue[targetIdx]
        forcedNextIds.remove(track.id)
        prequeuedNextIndex = -1
        prequeuedTrackId = null
        consecutiveErrors = 0

        _state.update { st ->
            val newHist = (listOf(track) + st.history.filterNot { it.id == track.id }).take(80)
            val byArtist = st.stats.playsByArtist.toMutableMap().apply {
                put(track.artist, (get(track.artist) ?: 0) + 1)
            }
            val byTrack = st.stats.playsByTrack.toMutableMap().apply {
                put(track.title, (get(track.title) ?: 0) + 1)
            }
            st.copy(
                queueIndex = targetIdx,
                positionMs = 0L,
                durationMs = track.durationMs,
                isLoadingTrack = false,
                isPlaying = true,
                lyrics = emptyList(),
                lyricsLoading = true,
                history = newHist,
                stats = st.stats.copy(
                    totalPlays = st.stats.totalPlays + 1,
                    playsByArtist = byArtist,
                    playsByTrack = byTrack,
                ),
            )
        }
        persistAsync()
        saveResumeAsync()

        val cfg = _state.value.settings
        VortexPlaybackService.applySpeedPitch(cfg.speed, cfg.pitch)
        if (cfg.eqEnabled) {
            VortexPlaybackService.applyEqualizer(true, cfg.eqBands)
        }

        scope.launch {
            val lines = api.fetchLyrics(track)
            if (_state.value.currentTrack?.id == track.id) {
                _state.update { it.copy(lyrics = lines, lyricsLoading = false) }
            }
        }

        // Immediately pre-queue the NEXT track after this one so playback continues infinitely with screen off!
        prequeueNextTrack()
    }

    private fun startCurrentTrack(resumeFromMs: Long = 0L) {
        val track = _state.value.currentTrack ?: return
        forcedNextIds.remove(track.id)
        VortexPlaybackService.acquireTransitionWakeLock()
        playJob?.cancel()
        prequeueJob?.cancel()
        prequeuedNextIndex = -1
        prequeuedTrackId = null
        if (resumeFromMs == 0L) {
            retriedTrackId = null
            retryJob?.cancel()
        }
        bufferingSinceMs = 0L
        saveResumeAsync()
        playJob = scope.launch {
            _state.update {
                it.copy(
                    isLoadingTrack = true,
                    positionMs = resumeFromMs,
                    durationMs = if (track.durationMs > 0L) track.durationMs else it.durationMs,
                    lyrics = if (resumeFromMs > 0L) it.lyrics else emptyList(),
                    lyricsLoading = resumeFromMs == 0L,
                )
            }

            if (resumeFromMs == 0L) {
                // Record history & stats immediately
                _state.update { s ->
                    val newHist = (listOf(track) + s.history.filterNot { it.id == track.id }).take(80)
                    val byArtist = s.stats.playsByArtist.toMutableMap().apply {
                        put(track.artist, (get(track.artist) ?: 0) + 1)
                    }
                    val byTrack = s.stats.playsByTrack.toMutableMap().apply {
                        put(track.title, (get(track.title) ?: 0) + 1)
                    }
                    s.copy(
                        history = newHist,
                        stats = s.stats.copy(
                            totalPlays = s.stats.totalPlays + 1,
                            playsByArtist = byArtist,
                            playsByTrack = byTrack,
                        ),
                    )
                }
                persistAsync()
            }

            // Load synced lyrics in parallel!
            if (resumeFromMs == 0L || _state.value.lyrics.isEmpty()) {
                launch {
                    val lines = api.fetchLyrics(track)
                    if (_state.value.currentTrack?.id == track.id) {
                        _state.update { it.copy(lyrics = lines, lyricsLoading = false) }
                    }
                }
            }

            // Ensure MediaController is ready
            if (controller?.isConnected != true) connectMediaSession()
            val ctrl = controller
            if (ctrl == null) {
                _state.update { it.copy(isLoadingTrack = false) }
                showToast(VortexI18n.t("No se pudo conectar al servicio de audio", "Could not connect to audio service"))
                return@launch
            }

            val built = buildOrNull(track)
            if (built == null) {
                if (track.source != TrackSource.Local &&
                    retrySameTrack(track, resumeFromMs, if (resumeFromMs > 5_000L) 6 else 2)
                ) return@launch
                VortexPlaybackService.releaseTransitionWakeLock()
                _state.update { it.copy(isLoadingTrack = false, isPlaying = false) }
                showToast(VortexI18n.t("No se encontró flujo de audio para «${track.title}»", "No audio stream found for \"${track.title}\""))
                // Do not leave the music stopped because one song is unavailable.
                consecutiveErrors += 1
                if (resumeFromMs <= 5_000L && consecutiveErrors <= 2 && _state.value.queue.size > 1) {
                    nextTrack()
                } else {
                    consecutiveErrors = 0
                }
                return@launch
            }
            val (item, resolvedDur) = built

            // isActive: a job cancelled by the swipe-away must not start the service again.
            if (!isActive || _state.value.currentTrack?.id != track.id) return@launch

            try {
                if (ctrl.isConnected) {
                    if (resumeFromMs > 0L) {
                        ctrl.setMediaItem(item, resumeFromMs)
                    } else {
                        ctrl.setMediaItem(item)
                    }
                    ctrl.prepare()
                    ctrl.play()
                } else if (!VortexPlaybackService.playDirect(item)) {
                    connectMediaSession()
                    controller?.let { c ->
                        if (resumeFromMs > 0L) c.setMediaItem(item, resumeFromMs) else c.setMediaItem(item)
                        c.prepare()
                        c.play()
                    }
                }

                val cfg = _state.value.settings
                VortexPlaybackService.setRepeatOne(cfg.repeat == RepeatMode.One)
                VortexPlaybackService.applySpeedPitch(cfg.speed, cfg.pitch)
                if (cfg.eqEnabled) {
                    VortexPlaybackService.applyEqualizer(true, cfg.eqBands)
                }

                _state.update { s ->
                    s.copy(
                        isLoadingTrack = false,
                        isPlaying = true,
                        durationMs = resolvedDur ?: s.durationMs,
                    )
                }
            } catch (e: Throwable) {
                VortexPlaybackService.releaseTransitionWakeLock()
                _state.update { it.copy(isLoadingTrack = false, isPlaying = false) }
                showToast("Error al reproducir: ${e.localizedMessage ?: e.javaClass.simpleName}")
                return@launch
            }

            // Pre-queue the NEXT track directly inside ExoPlayer's playlist for gapless screen-off playback!
            prequeueNextTrack()
        }
    }

    /** The app was swiped away: stop everything, but keep the song and position to resume later. */
    private fun onServiceShutdown() {
        playJob?.cancel()
        prequeueJob?.cancel()
        prequeuedNextIndex = -1
        prequeuedTrackId = null
        sleepDeadlineMs = null
        retryJob?.cancel()
        controller?.release()
        controller = null
        _state.update { it.copy(isPlaying = false, isLoadingTrack = false, sleepRemainingSec = null) }
        persistAsync()
        saveResumeAsync()
    }

    fun togglePlayPause() {
        val s = _state.value
        val ctrl = controller
        if (ctrl == null) {
            // Reopened after a swipe-away: reconnect and carry on from where it was.
            if (s.currentTrack != null) startCurrentTrack(resumeFromMs = s.positionMs)
            return
        }
        if (s.currentTrack == null) {
            val pool = (s.history + s.likedTracks + s.discoverTracks + s.localTracks).distinctBy { it.id }
            if (pool.isNotEmpty()) playFromList(pool, 0)
            return
        }
        if (ctrl.isPlaying) {
            ctrl.pause()
        } else {
            if (ctrl.playbackState == Player.STATE_IDLE || ctrl.playbackState == Player.STATE_ENDED) {
                // Idle means nothing loaded yet or a cut stream: carry on from the same point.
                startCurrentTrack(resumeFromMs = if (ctrl.playbackState == Player.STATE_IDLE) s.positionMs else 0L)
            } else {
                ctrl.play()
            }
        }
    }

    fun seekTo(ms: Long) {
        val clamped = ms.coerceAtLeast(0L)
        controller?.seekTo(clamped)
        _state.update { it.copy(positionMs = clamped) }
    }

    private fun onTrackEnded() {
        val now = System.currentTimeMillis()
        if (now - lastTrackEndedAtMs < 900L || _state.value.isLoadingTrack) return
        lastTrackEndedAtMs = now
        val s = _state.value
        if (s.stopAfterCurrent) {
            controller?.pause()
            _state.update { it.copy(isPlaying = false, stopAfterCurrent = false) }
            return
        }
        if (s.settings.repeat == RepeatMode.One) {
            seekTo(0L)
            controller?.play()
            return
        }
        nextTrack()
    }

    fun nextTrack() {
        val s = _state.value
        if (s.queue.isEmpty()) return
        val preparedId = prequeuedTrackId
        val prepared = prequeuedNextIndex.takeIf {
            it != s.queueIndex && preparedId != null && s.queue.getOrNull(it)?.id == preparedId
        }
        // With shuffle on, go to the song that was already picked and pre-loaded.
        val forced = s.queue.getOrNull(s.queueIndex + 1)?.id in forcedNextIds
        val next = if (!forced && s.settings.shuffle && prepared != null) prepared else computeNextIndex(s)
        if (prepared != null && preparedId != null && next == prepared &&
            VortexPlaybackService.advanceToPrequeued(preparedId)
        ) {
            playJob?.cancel()
            retryJob?.cancel()
            retriedTrackId = null
            bufferingSinceMs = 0L
            onNativeAutoTransition(preparedId)
            return
        }
        if (next >= 0) {
            _state.update { it.copy(queueIndex = next) }
            startCurrentTrack()
        } else {
            controller?.pause()
            _state.update { it.copy(isPlaying = false) }
        }
    }

    fun prevTrack() {
        if (_state.value.positionMs > 3500L) {
            seekTo(0L)
            return
        }
        val prev = _state.value.queueIndex - 1
        if (prev >= 0) {
            _state.update { it.copy(queueIndex = prev) }
            startCurrentTrack()
        } else {
            seekTo(0L)
        }
    }

    fun toggleShuffle() {
        _state.update { it.copy(settings = it.settings.copy(shuffle = !it.settings.shuffle)) }
        persistAsync()
        prequeueNextTrack()
    }

    fun cycleRepeat() {
        val next = when (_state.value.settings.repeat) {
            RepeatMode.Off -> RepeatMode.All
            RepeatMode.All -> RepeatMode.One
            RepeatMode.One -> RepeatMode.Off
        }
        _state.update { it.copy(settings = it.settings.copy(repeat = next)) }
        persistAsync()
        prequeueNextTrack()
    }

    fun toggleLike(track: TrackItem) {
        _state.update { s ->
            val exists = s.likedTracks.any { it.id == track.id }
            val updated = if (exists) {
                s.likedTracks.filterNot { it.id == track.id }
            } else {
                listOf(track) + s.likedTracks
            }
            s.copy(likedTracks = updated)
        }
        persistAsync()
    }

    // ---- Playlists ----

    fun createPlaylist(name: String) {
        val clean = name.trim()
        if (clean.isEmpty()) return
        val pl = Playlist(id = UUID.randomUUID().toString(), title = clean)
        _state.update { it.copy(playlists = listOf(pl) + it.playlists) }
        persistAsync()
        showToast(VortexI18n.t("Playlist «$clean» creada", "Playlist \"$clean\" created"))
    }

    fun deletePlaylist(playlistId: String) {
        _state.update { it.copy(playlists = it.playlists.filterNot { p -> p.id == playlistId }) }
        persistAsync()
        showToast(VortexI18n.t("Playlist eliminada", "Playlist deleted"))
    }

    fun addTrackToPlaylist(playlistId: String, track: TrackItem) {
        var addedTitle = ""
        _state.update { s ->
            val updated = s.playlists.map { p ->
                if (p.id == playlistId) {
                    addedTitle = p.title
                    if (p.tracks.any { it.id == track.id }) p else p.copy(tracks = p.tracks + track)
                } else p
            }
            s.copy(playlists = updated)
        }
        persistAsync()
        if (addedTitle.isNotEmpty()) showToast(VortexI18n.t("Añadida a «$addedTitle»", "Added to \"$addedTitle\""))
    }

    fun removeTrackFromPlaylist(playlistId: String, trackId: String) {
        _state.update { s ->
            val updated = s.playlists.map { p ->
                if (p.id == playlistId) p.copy(tracks = p.tracks.filterNot { it.id == trackId }) else p
            }
            s.copy(playlists = updated)
        }
        persistAsync()
    }

    // ---- Search, Artist, Album & Share links ----

    fun onSearchQueryChanged(q: String) {
        _state.update { it.copy(searchQuery = q) }
        val trimmed = q.trim()
        if (trimmed.startsWith("vortex://share") || trimmed.startsWith("nuvo://share")) {
            handleDeepLink(trimmed)
            return
        }
        if (sc.isSoundCloudUrl(trimmed)) {
            _state.update { it.copy(searchQuery = "") }
            scope.launch {
                val resolved = sc.resolveUrl(trimmed)
                if (resolved != null && resolved.second.isNotEmpty()) {
                    val (title, tracks) = resolved
                    if (tracks.size == 1) {
                        playFromList(tracks, 0)
                    } else {
                        val pl = Playlist(id = UUID.randomUUID().toString(), title = title, tracks = tracks)
                        _state.update { it.copy(playlists = listOf(pl) + it.playlists) }
                        persistAsync()
                        showToast(VortexI18n.t("Playlist «$title» importada (${tracks.size} pistas)", "Playlist \"$title\" imported (${tracks.size} tracks)"))
                    }
                } else {
                    showToast(VortexI18n.t("No se pudo abrir el enlace de SoundCloud", "Could not open SoundCloud link"))
                }
            }
            return
        }
        if (importer.looksLikeImportableUrl(trimmed)) {
            _state.update { it.copy(searchQuery = "") }
            importFromUrl(trimmed)
            return
        }
        api.extractYouTubeVideoId(trimmed)?.let { vid ->
            val tr = TrackItem(
                id = vid,
                title = "Canción de YouTube ($vid)",
                artist = "Enlace directo",
                source = TrackSource.YouTube,
                coverUrl = "https://i.ytimg.com/vi/$vid/hqdefault.jpg",
            )
            playFromList(listOf(tr), 0)
            _state.update { it.copy(searchQuery = "") }
            return
        }

        searchJob?.cancel()
        if (trimmed.length < 2) {
            lastSearchedQuery = ""
            _state.update { it.copy(searching = false, searchBundle = SearchBundle()) }
            return
        }
        // If only trailing spaces changed (e.g. "ado" -> "ado "), do NOT re-search or touch searchQuery!
        if (trimmed == lastSearchedQuery && _state.value.searchBundle.songs.isNotEmpty()) {
            return
        }
        searchJob = scope.launch {
            delay(260L)
            submitSearch(trimmed, fromTyping = true)
        }
    }

    private var lastSearchedQuery: String = ""
    private val searchCache = LinkedHashMap<String, SearchBundle>()

    fun submitSearch(rawQuery: String = _state.value.searchQuery, fromTyping: Boolean = false) {
        val q = rawQuery.trim()
        if (q.isEmpty()) return
        searchJob?.cancel()

        // Instant 0 ms cache hit (case-sensitive so "9lana" vs "9Lana" can differ)
        searchCache[q]?.let { cached ->
            lastSearchedQuery = q
            _state.update { s ->
                val rec = if (fromTyping) s.recentSearches else (listOf(q) + s.recentSearches.filterNot { it.equals(q, true) }).take(12)
                s.copy(
                    searching = false,
                    searchQuery = if (fromTyping) s.searchQuery else q,
                    recentSearches = rec,
                    searchBundle = cached,
                )
            }
            if (!fromTyping) persistAsync()
            return
        }

        lastSearchedQuery = q
        searchJob = scope.launch {
            _state.update { s ->
                val rec = if (fromTyping) s.recentSearches else (listOf(q) + s.recentSearches.filterNot { it.equals(q, true) }).take(12)
                s.copy(
                    searching = true,
                    // Never overwrite searchQuery while user is typing (keeps trailing spaces intact!)
                    searchQuery = if (fromTyping) s.searchQuery else q,
                    recentSearches = rec,
                )
            }
            if (!fromTyping) persistAsync()

            val localMatches = (_state.value.localTracks + _state.value.likedTracks + _state.value.history)
                .distinctBy { it.id }
                .filter { it.title.contains(q, true) || it.artist.contains(q, true) }

            // Show instant 0 ms local/library matches immediately while YouTube Music loads!
            if (localMatches.isNotEmpty() && _state.value.searchBundle.songs.isEmpty()) {
                _state.update { s ->
                    s.copy(searchBundle = s.searchBundle.copy(songs = localMatches.take(6)))
                }
            }

            // Fire YouTube Music & SoundCloud in parallel, rendering YouTube + Local IMMEDIATELY
            // so SoundCloud NEVER slows down search!
            val ytDeferred = async { api.search(q) }
            val scDeferred = async {
                kotlinx.coroutines.withTimeoutOrNull(3500L) { sc.searchTracks(q, limit = 15) } ?: emptyList()
            }

            val bundle = ytDeferred.await()
            val ytMerged = (localMatches.take(4) + bundle.songs).distinctBy { t -> t.id }
            val initialBundle = bundle.copy(songs = ytMerged)
            _state.update {
                it.copy(
                    searching = false,
                    searchBundle = initialBundle,
                )
            }

            val scTracks = scDeferred.await()
            val finalBundle = if (scTracks.isNotEmpty()) {
                val merged = (localMatches.take(4) + bundle.songs + scTracks.take(6)).distinctBy { t -> t.id }
                bundle.copy(songs = merged, soundCloudSongs = scTracks)
            } else {
                initialBundle
            }
            if (searchCache.size >= 40) searchCache.clear()
            searchCache[q] = finalBundle
            if (scTracks.isNotEmpty() && lastSearchedQuery == q) {
                _state.update { it.copy(searchBundle = finalBundle) }
            }
        }
    }

    fun openArtist(artistId: String?, name: String, coverUrl: String?) {
        artistAllSongsJob?.cancel()
        scope.launch {
            _state.update {
                it.copy(
                    artistLoading = true,
                    activeArtist = ArtistPage(
                        id = artistId.orEmpty(),
                        name = name,
                        coverUrl = coverUrl,
                        bannerUrl = coverUrl,
                        allTracksLoading = true,
                    ),
                )
            }
            val page = api.fetchArtistPage(artistId, name, coverUrl)
            _state.update { it.copy(activeArtist = page, artistLoading = false) }

            // Stage 2 background fetch: load ALL songs of the artist (past 100, up to 500+ across discography!)
            artistAllSongsJob = scope.launch {
                val all = api.fetchArtistAllSongs(page)
                _state.update { s ->
                    val cur = s.activeArtist
                    if (cur != null && cur.id == page.id && cur.name == page.name) {
                        val mergedTracks = if (cur.tracks.size < 10 && all.isNotEmpty()) all.take(15) else cur.tracks
                        s.copy(
                            activeArtist = cur.copy(
                                tracks = mergedTracks,
                                allTracks = if (all.isNotEmpty()) all else cur.tracks,
                                allTracksLoading = false,
                            )
                        )
                    } else s
                }
            }
        }
    }

    fun openAlbum(browseId: String, title: String, coverUrl: String?) {
        scope.launch {
            _state.update {
                it.copy(
                    albumLoading = true,
                    activeAlbum = AlbumPage(id = browseId, title = title, coverUrl = coverUrl),
                )
            }
            val page = api.fetchAlbumOrPlaylist(browseId, title, coverUrl)
            _state.update { it.copy(activeAlbum = page, albumLoading = false) }
        }
    }

    fun importFromUrl(rawUrl: String) {
        if (_state.value.importing) {
            showToast(VortexI18n.t("Ya hay una importación en curso…", "An import is already in progress…"))
            return
        }
        scope.launch {
            _state.update { it.copy(importing = true, importProgressText = VortexI18n.t("Leyendo enlace…", "Reading link…")) }
            val result = importer.importUrl(rawUrl) { done, total, label ->
                val text = if (total > 0) {
                    VortexI18n.t("Importando «$label» ($done / $total)…", "Importing \"$label\" ($done / $total)…")
                } else {
                    label
                }
                _state.update { it.copy(importProgressText = text) }
            }
            _state.update { it.copy(importing = false, importProgressText = null) }

            result.onSuccess { imp ->
                if (imp.isSingleTrack && imp.tracks.isNotEmpty()) {
                    showToast(VortexI18n.t("Reproduciendo «${imp.tracks.first().title}» desde Spotify", "Playing \"${imp.tracks.first().title}\" from Spotify"))
                    playFromList(imp.tracks, 0)
                } else {
                    val pl = Playlist(
                        id = UUID.randomUUID().toString(),
                        title = imp.title,
                        tracks = imp.tracks,
                    )
                    _state.update { it.copy(playlists = listOf(pl) + it.playlists) }
                    persistAsync()
                    showToast(VortexI18n.t("Playlist «${imp.title}» importada (${imp.tracks.size} canciones)", "Playlist \"${imp.title}\" imported (${imp.tracks.size} songs)"))
                }
            }.onFailure { err ->
                showToast(err.message ?: VortexI18n.t("No se pudo importar el enlace", "Could not import link"))
            }
        }
    }

    fun handleDeepLink(rawUrl: String): Boolean {
        if (rawUrl.length > 65_536) return false
        val decoded = ShareLinkCodec.decodeShareLink(rawUrl)
        if (!decoded.isNullOrEmpty()) {
            showToast(VortexI18n.t("Enlace compartido abierto (${decoded.size} pista${if (decoded.size == 1) "" else "s"})", "Shared link opened (${decoded.size} track${if (decoded.size == 1) "" else "s"})"))
            playFromList(decoded, 0)
            return true
        }
        if (importer.looksLikeImportableUrl(rawUrl)) {
            importFromUrl(rawUrl)
            return true
        }
        return false
    }

    // ---- Sound & Settings ----

    fun setLanguage(lang: AppLanguage) {
        VortexI18n.current = lang
        _state.update { it.copy(settings = it.settings.copy(language = lang)) }
        persistAsync()
        showToast(if (lang == AppLanguage.En) "Language: English" else "Idioma: Español")
    }

    fun setTheme(themeId: VortexThemeId) {
        _state.update { it.copy(settings = it.settings.copy(themeId = themeId, style = AppStyle.Classic)) }
        persistAsync()
    }

    fun setThemeMode(mode: ThemeMode) {
        _state.update { it.copy(settings = it.settings.copy(themeMode = mode)) }
        persistAsync()
    }

    fun toggleAurora() {
        _state.update { it.copy(settings = it.settings.copy(auroraEnabled = !it.settings.auroraEnabled)) }
        persistAsync()
    }

    fun setSpeed(speed: Float) {
        val clean = speed.coerceIn(0.5f, 2.0f)
        _state.update { it.copy(settings = it.settings.copy(speed = clean)) }
        VortexPlaybackService.applySpeedPitch(clean, _state.value.settings.pitch)
        persistAsync()
    }

    fun setPitch(pitch: Float) {
        val clean = pitch.coerceIn(0.5f, 2.0f)
        _state.update { it.copy(settings = it.settings.copy(pitch = clean)) }
        VortexPlaybackService.applySpeedPitch(_state.value.settings.speed, clean)
        persistAsync()
    }

    fun toggleEq() {
        val next = !_state.value.settings.eqEnabled
        _state.update { it.copy(settings = it.settings.copy(eqEnabled = next)) }
        VortexPlaybackService.applyEqualizer(next, _state.value.settings.eqBands)
        persistAsync()
    }

    fun applyEqPreset(name: String) {
        val preset = MOBILE_EQ_PRESETS.find { it.name == name } ?: return
        _state.update {
            it.copy(
                settings = it.settings.copy(
                    eqEnabled = name != "Plano",
                    eqPreset = preset.name,
                    eqBands = preset.bandsDb,
                )
            )
        }
        VortexPlaybackService.applyEqualizer(name != "Plano", preset.bandsDb)
        persistAsync()
    }

    fun setEqBand(index: Int, db: Float) {
        val bands = _state.value.settings.eqBands.toMutableList()
        while (bands.size < 5) bands.add(0f)
        if (index !in bands.indices) return
        bands[index] = db.coerceIn(-12f, 12f)
        _state.update {
            it.copy(
                settings = it.settings.copy(
                    eqEnabled = true,
                    eqPreset = "Personalizado",
                    eqBands = bands,
                )
            )
        }
        VortexPlaybackService.applyEqualizer(true, bands)
        persistAsync()
    }

    fun setSleepTimerMinutes(minutes: Int?) {
        sleepDeadlineMs = minutes?.let { System.currentTimeMillis() + it * 60_000L }
        _state.update { it.copy(sleepRemainingSec = minutes?.times(60L)) }
        showToast(if (minutes == null) VortexI18n.t("Temporizador cancelado", "Sleep timer off") else VortexI18n.t("Temporizador: $minutes min", "Sleep timer: $minutes min"))
    }

    fun clearCache() {
        api.clearCache()
        showToast(VortexI18n.t("Caché de audio y letras limpiada", "Audio & lyrics cache cleared"))
    }

    fun checkForUpdates(silent: Boolean = false) {
        if (_state.value.updateChecking || _state.value.updateDownloading) return
        _state.update {
            it.copy(
                updateChecking = true,
                updateStatusText = if (silent) it.updateStatusText else VortexI18n.t("Comprobando…", "Checking…"),
            )
        }
        scope.launch {
            val res = updater.checkForUpdate(BuildConfig.VERSION_NAME)
            res.onSuccess { rel ->
                if (rel != null) {
                    _state.update {
                        it.copy(
                            updateChecking = false,
                            updateAvailable = rel,
                            updateStatusText = null,
                        )
                    }
                    updater.showUpdateNotification(appContext, rel)
                    showToast(
                        VortexI18n.t(
                            "Nueva versión Vortex v${rel.version} disponible (Ajustes)",
                            "New version Vortex v${rel.version} available (Settings)",
                        )
                    )
                } else {
                    _state.update {
                        it.copy(
                            updateChecking = false,
                            updateAvailable = null,
                            updateStatusText = if (silent) null else VortexI18n.t(
                                "Ya tienes la última versión instalada.",
                                "You already have the latest version installed.",
                            ),
                        )
                    }
                    if (!silent) {
                        showToast(
                            VortexI18n.t(
                                "Ya tienes la última versión instalada.",
                                "You already have the latest version installed.",
                            )
                        )
                    }
                }
            }.onFailure { err ->
                _state.update {
                    it.copy(
                        updateChecking = false,
                        updateStatusText = if (silent) it.updateStatusText else VortexI18n.t(
                            "No se pudo comprobar actualizaciones: ${err.localizedMessage ?: "error"}",
                            "Could not check for updates: ${err.localizedMessage ?: "error"}",
                        ),
                    )
                }
                if (!silent) {
                    showToast(VortexI18n.t("Error al comprobar actualizaciones", "Update check failed"))
                }
            }
        }
    }

    fun downloadAndInstallUpdate() {
        val rel = _state.value.updateAvailable ?: return
        if (_state.value.updateDownloading) return
        _state.update {
            it.copy(
                updateDownloading = true,
                updateProgressPct = 0,
                updateStatusText = VortexI18n.t("Descargando Vortex v${rel.version}…", "Downloading Vortex v${rel.version}…"),
            )
        }
        scope.launch {
            val res = updater.downloadAndInstallApk(
                context = appContext,
                downloadUrl = rel.downloadUrl,
                expectedSha256 = rel.sha256,
                currentVersion = BuildConfig.VERSION_NAME,
                onProgress = { pct ->
                    _state.update { it.copy(updateProgressPct = pct) }
                },
            )
            res.onSuccess {
                _state.update {
                    it.copy(
                        updateDownloading = false,
                        updateStatusText = VortexI18n.t(
                            "Instalador listo. Confirma la actualización en Android.",
                            "Installer ready. Confirm the update on Android.",
                        ),
                    )
                }
            }.onFailure { err ->
                _state.update {
                    it.copy(
                        updateDownloading = false,
                        updateStatusText = VortexI18n.t(
                            "Error al descargar: ${err.localizedMessage ?: "error"}",
                            "Download error: ${err.localizedMessage ?: "error"}",
                        ),
                    )
                }
                showToast(VortexI18n.t("No se pudo descargar la actualización", "Could not download update"))
            }
        }
    }

    fun flushState() {
        persistAsync()
        saveResumeAsync()
    }

    fun release() {
        VortexPlaybackService.onSkipNext = null
        VortexPlaybackService.onSkipPrevious = null
        persistAsync()
        controller?.release()
        controller = null
        scope.cancel()
    }
}
