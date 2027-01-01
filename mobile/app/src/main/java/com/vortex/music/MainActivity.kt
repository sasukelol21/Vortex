package com.vortex.music

import com.vortex.music.ui.theme.vShape
import com.vortex.music.ui.theme.VortexTypography
import com.vortex.music.ui.theme.VortexCorners
import com.vortex.music.ui.components.VortexIntro
import com.vortex.music.ui.components.LocalIsPlaying
import com.vortex.music.ui.components.LocalAnimationsEnabled
import com.vortex.music.model.AppStyle
import androidx.core.view.WindowCompat
import androidx.compose.ui.unit.Density
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.material.icons.rounded.Tune
import android.app.Activity
import android.Manifest
import android.content.Intent
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.vortex.music.data.UpdateCheckJobService
import com.vortex.music.data.VortexMessagingService
import com.vortex.music.model.TrackSource
import com.vortex.music.model.AppLanguage
import com.vortex.music.model.ShareLinkCodec
import com.vortex.music.model.ThemeMode
import com.vortex.music.model.TrackItem
import com.vortex.music.model.VortexI18n
import com.vortex.music.player.VortexPlayerController
import com.vortex.music.ui.components.AddToPlaylistDialog
import com.vortex.music.ui.components.FullPlayerOverlay
import com.vortex.music.ui.components.MiniPlayerBar
import com.vortex.music.ui.components.TrackOptionsSheet
import com.vortex.music.ui.screens.AlbumDetailScreen
import com.vortex.music.ui.screens.ArtistDetailScreen
import com.vortex.music.ui.screens.HomeScreen
import com.vortex.music.ui.screens.LibraryScreen
import com.vortex.music.ui.screens.ProfilePickerScreen
import com.vortex.music.ui.screens.SearchScreen
import com.vortex.music.ui.screens.SettingsScreen
import com.vortex.music.ui.theme.AuroraBackdrop
import com.vortex.music.ui.theme.VortexPalette
import com.vortex.music.ui.theme.paletteFor

private enum class MainTab(val es: String, val en: String, val icon: ImageVector) {
    Home("Inicio", "Home", Icons.Rounded.Home),
    Search("Buscar", "Search", Icons.Rounded.Search),
    Library("Biblioteca", "Library", Icons.Rounded.LibraryMusic),
    Settings("Ajustes", "Settings", Icons.Rounded.Tune);

    fun title(lang: AppLanguage): String = if (lang == AppLanguage.En) en else es
}

private enum class DetailScreen {
    None,
    Artist,
    Album,
}

class MainActivity : ComponentActivity() {
    private lateinit var controller: VortexPlayerController
    private var openUpdatesSignal by mutableStateOf(0)

    private val permissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()
    ) {
        controller.refreshLocalMusic()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        super.onCreate(savedInstanceState)
        // Volume keys always change the music volume, also while paused (not the ringtone).
        volumeControlStream = android.media.AudioManager.STREAM_MUSIC
        setUpImageCache()

        controller = VortexPlayerController.getInstance(applicationContext)
        UpdateCheckJobService.schedule(applicationContext)
        VortexMessagingService.subscribeToUpdates()
        // Only on a fresh start: a recreated activity (rotation) or a relaunch from Recents
        // carries the old intent and must not replay the shared link or import.
        val fromHistory = (intent?.flags ?: 0) and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (savedInstanceState == null && !fromHistory) handleIncomingIntent(intent)
        requestInitialPermissions()

        setContent {
            VortexMobileRoot(
                controller = controller,
                openUpdatesSignal = openUpdatesSignal,
                onRequestAudioPermission = { requestAudioPermission() },
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIncomingIntent(intent)
    }

    /** Covers never change, so keep them on the phone instead of downloading them again. */
    private fun setUpImageCache() {
        if (imageCacheReady) return
        imageCacheReady = true
        val app = applicationContext
        coil.Coil.setImageLoader(
            coil.ImageLoader.Builder(app)
                .respectCacheHeaders(false)
                .crossfade(150)
                .diskCache {
                    coil.disk.DiskCache.Builder()
                        .directory(app.cacheDir.resolve("covers"))
                        .maxSizeBytes(150L * 1024L * 1024L)
                        .build()
                }
                .build()
        )
    }

    private fun handleIncomingIntent(intent: Intent?) {
        if (intent == null) return
        if (intent.getBooleanExtra(com.vortex.music.data.AppUpdater.EXTRA_OPEN_UPDATES, false)) {
            openUpdatesSignal++
        }
        val text = intent.dataString
            ?: if (intent.action == Intent.ACTION_SEND) intent.getStringExtra(Intent.EXTRA_TEXT) else null
        if (!text.isNullOrBlank() && text.length <= 65_536) {
            controller.handleDeepLink(text)
        }
    }

    private fun requestInitialPermissions() {
        val perms = mutableListOf<String>()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            perms.add(Manifest.permission.POST_NOTIFICATIONS)
            perms.add(Manifest.permission.READ_MEDIA_AUDIO)
        } else {
            perms.add(Manifest.permission.READ_EXTERNAL_STORAGE)
        }
        permissionLauncher.launch(perms.toTypedArray())
    }

    private fun requestAudioPermission() {
        val perm = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Manifest.permission.READ_MEDIA_AUDIO
        } else {
            Manifest.permission.READ_EXTERNAL_STORAGE
        }
        permissionLauncher.launch(arrayOf(perm))
    }

    override fun onDestroy() {
        super.onDestroy()
        // Keep the singleton VortexPlayerController alive across configuration changes / background
        // activity recreation so screen-off playback continues uninterrupted; flush state on finish.
        if (isFinishing && !isChangingConfigurations) {
            controller.flushState()
        }
    }
}

/** Only one image cache may exist per process, also if the activity is recreated. */
private var imageCacheReady = false

@Composable
private fun VortexMobileRoot(
    controller: VortexPlayerController,
    openUpdatesSignal: Int,
    onRequestAudioPermission: () -> Unit,
) {
    val state by controller.state.collectAsState()
    val cfg = state.settings
    val palette = remember(cfg.style, cfg.themeId, cfg.themeMode, cfg.custom) {
        paletteFor(cfg)
    }
    val custom = cfg.style == AppStyle.Custom
    SideEffect {
        VortexCorners.scale = if (custom) cfg.custom.corners.coerceIn(0f, 1.6f) else 1f
    }
    val view = LocalView.current
    LaunchedEffect(palette.isLight) {
        (view.context as? Activity)?.window?.let { window ->
            WindowCompat.getInsetsController(window, view).apply {
                isAppearanceLightStatusBars = palette.isLight
                isAppearanceLightNavigationBars = palette.isLight
            }
        }
    }
    var showIntro by rememberSaveable { mutableStateOf(true) }
    val density = LocalDensity.current
    val textScale = if (custom) cfg.custom.textScale.coerceIn(0.9f, 1.15f) else 1f
    val colorScheme = if (palette.isLight) {
        lightColorScheme(primary = palette.accentText, background = palette.deep, surface = palette.raised)
    } else {
        darkColorScheme(primary = palette.accentText, background = palette.deep, surface = palette.raised)
    }

    var currentTab by remember { mutableStateOf(MainTab.Home) }
    var detailScreen by remember { mutableStateOf(DetailScreen.None) }
    var playerExpanded by remember { mutableStateOf(false) }

    LaunchedEffect(openUpdatesSignal) {
        if (openUpdatesSignal > 0) {
            currentTab = MainTab.Settings
            detailScreen = DetailScreen.None
            playerExpanded = false
        }
    }
    var menuTrack by remember { mutableStateOf<Pair<TrackItem, String?>?>(null) }
    var playlistPickerTrack by remember { mutableStateOf<TrackItem?>(null) }
    var createPlaylistFromPicker by remember { mutableStateOf(false) }
    val context = LocalContext.current

    BackHandler(enabled = playerExpanded || detailScreen != DetailScreen.None) {
        when {
            playerExpanded -> playerExpanded = false
            detailScreen != DetailScreen.None -> detailScreen = DetailScreen.None
        }
    }

    val bottomInsetPadding = if (state.currentTrack != null) 168.dp else 98.dp

    MaterialTheme(colorScheme = colorScheme, typography = VortexTypography) {
        CompositionLocalProvider(
            LocalDensity provides Density(density.density, density.fontScale * textScale),
            LocalAnimationsEnabled provides cfg.animationsEnabled,
            LocalIsPlaying provides state.isPlaying,
        ) {
        AnimatedContent(
            targetState = state.showProfileGate,
            transitionSpec = {
                (fadeIn(tween(300)) + scaleIn(tween(300), initialScale = 0.96f)) togetherWith
                    (fadeOut(tween(220)) + scaleOut(tween(220), targetScale = 1.03f))
            },
            label = "profile_gate_transition",
        ) { showGate ->
            if (showGate) {
                ProfilePickerScreen(
                    profiles = state.profiles,
                    activeProfileId = state.activeProfileId,
                    language = state.settings.language,
                    previewCovers = (state.likedTracks + state.history).mapNotNull { it.bestCoverUrl() }.distinct().take(4),
                    palette = palette,
                    auroraEnabled = state.settings.auroraEnabled,
                    wallpaperPath = state.settings.wallpaperPath,
                    wallpaperDim = state.settings.wallpaperDim,
                    wallpaperBlur = state.settings.wallpaperBlur,
                    onSelectLanguage = { controller.setLanguage(it) },
                    onSelectProfile = { controller.selectProfile(it) },
                    onCreateProfile = { name, color, url, artist -> controller.createProfile(name, color, url, artist) },
                    onUpdateProfile = { id, name, color, url, artist -> controller.updateProfile(id, name, color, url, artist) },
                    onSearchArtists = { q -> controller.searchArtistsForAvatar(q) },
                    onDeleteProfile = { controller.deleteProfile(it) },
                )
            } else {
                Box(modifier = Modifier.fillMaxSize()) {
            AuroraBackdrop(
                palette = palette,
                enabled = state.settings.auroraEnabled && state.settings.animationsEnabled,
                wallpaperPath = state.settings.wallpaperPath,
                wallpaperDim = state.settings.wallpaperDim,
                wallpaperBlur = state.settings.wallpaperBlur,
            )

            // Main screen viewport
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding(),
            ) {
                val animate = cfg.animationsEnabled
                AnimatedContent(
                    targetState = detailScreen to currentTab,
                    transitionSpec = {
                        if (animate) {
                            (fadeIn(tween(220)) + slideInVertically(tween(260)) { it / 20 }) togetherWith fadeOut(tween(120))
                        } else {
                            fadeIn(tween(0)) togetherWith fadeOut(tween(0))
                        }
                    },
                    label = "screen_transition",
                ) { (shownDetail, shownTab) ->
                when (shownDetail) {
                    DetailScreen.Artist -> ArtistDetailScreen(
                        state = state,
                        controller = controller,
                        palette = palette,
                        onBack = { detailScreen = DetailScreen.None },
                        onTrackMenu = { tr -> menuTrack = tr to null },
                        onOpenAlbum = { id, title, cover ->
                            controller.openAlbum(id, title, cover)
                            detailScreen = DetailScreen.Album
                        },
                        onOpenArtist = { id, name, cover ->
                            controller.openArtist(id, name, cover)
                            detailScreen = DetailScreen.Artist
                        },
                        bottomInsetPadding = bottomInsetPadding,
                    )

                    DetailScreen.Album -> AlbumDetailScreen(
                        state = state,
                        controller = controller,
                        palette = palette,
                        onBack = { detailScreen = DetailScreen.None },
                        onTrackMenu = { tr -> menuTrack = tr to null },
                        bottomInsetPadding = bottomInsetPadding,
                    )

                    DetailScreen.None -> when (shownTab) {
                        MainTab.Home -> HomeScreen(
                            state = state,
                            controller = controller,
                            palette = palette,
                            onTrackMenu = { tr -> menuTrack = tr to null },
                            onOpenSearch = { currentTab = MainTab.Search },
                            bottomInsetPadding = bottomInsetPadding,
                        )

                        MainTab.Search -> SearchScreen(
                            state = state,
                            controller = controller,
                            palette = palette,
                            onTrackMenu = { tr -> menuTrack = tr to null },
                            onOpenArtist = { id, name, cover ->
                                controller.openArtist(id, name, cover)
                                detailScreen = DetailScreen.Artist
                            },
                            onOpenAlbum = { id, title, cover ->
                                controller.openAlbum(id, title, cover)
                                detailScreen = DetailScreen.Album
                            },
                            bottomInsetPadding = bottomInsetPadding,
                        )

                        MainTab.Library -> LibraryScreen(
                            state = state,
                            controller = controller,
                            palette = palette,
                            onTrackMenu = { tr, pid -> menuTrack = tr to pid },
                            onRequestAudioPermission = onRequestAudioPermission,
                            showCreateDialogExternal = createPlaylistFromPicker,
                            onDismissCreateDialogExternal = { createPlaylistFromPicker = false },
                            bottomInsetPadding = bottomInsetPadding,
                        )

                        MainTab.Settings -> SettingsScreen(
                            state = state,
                            controller = controller,
                            palette = palette,
                            bottomInsetPadding = bottomInsetPadding,
                        )
                    }
                }
                }
            }

            // Floating Mini-Player + Glass Bottom Navigation Bar
            Column(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(bottom = 8.dp),
            ) {
                if (state.currentTrack != null) {
                    MiniPlayerBar(
                        state = state,
                        palette = palette,
                        onExpand = { playerExpanded = true },
                        onTogglePlay = { controller.togglePlayPause() },
                        onNext = { controller.nextTrack() },
                        onToggleLike = { state.currentTrack?.let { controller.toggleLike(it) } },
                    )
                    Spacer(Modifier.height(8.dp))
                }

                FloatingBottomNav(
                    currentTab = currentTab,
                    language = state.settings.language,
                    hasUpdate = state.updateAvailable != null,
                    palette = palette,
                    onSelect = { tab ->
                        currentTab = tab
                        detailScreen = DetailScreen.None
                    },
                )
            }

            // Sleek Toast / Live Import notification pill
            val bannerText = state.toast ?: state.importProgressText
            AnimatedVisibility(
                visible = bannerText != null,
                enter = fadeIn() + slideInVertically { it / 2 },
                exit = fadeOut() + slideOutVertically { it / 2 },
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .statusBarsPadding()
                    .padding(top = 12.dp, start = 20.dp, end = 20.dp),
            ) {
                bannerText?.let { msg ->
                    Box(
                        modifier = Modifier
                            .clip(vShape(16.dp))
                            .background(palette.popover)
                            .border(1.dp, palette.rim, vShape(16.dp))
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                    ) {
                        Text(msg, color = palette.ink, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                }
            }

            // Expandable Full-Screen Now Playing Sheet
            AnimatedVisibility(
                visible = playerExpanded && state.currentTrack != null,
                enter = slideInVertically { it } + fadeIn(),
                exit = slideOutVertically { it } + fadeOut(),
            ) {
                FullPlayerOverlay(
                    state = state,
                    controller = controller,
                    palette = palette,
                    onClose = { playerExpanded = false },
                    onOpenArtist = { id, name, cover ->
                        controller.openArtist(id, name, cover)
                        detailScreen = DetailScreen.Artist
                    },
                    onOpenPlaylistPicker = { tr -> playlistPickerTrack = tr },
                )
            }

            // Track context options bottom sheet
            menuTrack?.let { (track, playlistCtxId) ->
                TrackOptionsSheet(
                    track = track,
                    liked = state.isLiked(track.id),
                    palette = palette,
                    onDismiss = { menuTrack = null },
                    onPlayNext = { controller.playNext(track) },
                    onEnqueue = { controller.enqueue(track) },
                    onToggleLike = { controller.toggleLike(track) },
                    downloaded = state.isDownloaded(track.id),
                    downloading = track.id in state.downloadingIds,
                    onToggleDownload = if (track.source == TrackSource.Local) null else {
                        {
                            if (state.isDownloaded(track.id) || track.id in state.downloadingIds) {
                                controller.removeDownload(track)
                            } else {
                                controller.downloadTracks(listOf(track))
                            }
                        }
                    },
                    onAddToPlaylist = { playlistPickerTrack = track },
                    onGoToArtist = {
                        controller.openArtist(track.artistId, track.artist, track.bestCoverUrl())
                        detailScreen = DetailScreen.Artist
                    },
                    onShare = {
                        val shareText = ShareLinkCodec.encodeTrackShare(track)
                        val sendIntent = Intent(Intent.ACTION_SEND).apply {
                            type = "text/plain"
                            putExtra(Intent.EXTRA_TEXT, shareText)
                        }
                        context.startActivity(Intent.createChooser(sendIntent, VortexI18n.t("Compartir con Vortex", "Share with Vortex")))
                    },
                    onRemoveFromPlaylist = playlistCtxId?.let { pid ->
                        { controller.removeTrackFromPlaylist(pid, track.id) }
                    },
                )
            }

            // Add-to-playlist picker dialog
            playlistPickerTrack?.let { track ->
                AddToPlaylistDialog(
                    track = track,
                    playlists = state.playlists,
                    palette = palette,
                    onDismiss = { playlistPickerTrack = null },
                    onPick = { pid -> controller.addTrackToPlaylist(pid, track) },
                    onCreateNew = {
                        currentTab = MainTab.Library
                        detailScreen = DetailScreen.None
                        createPlaylistFromPicker = true
                    },
                )
            }
        }
            }
        }
        if (showIntro && cfg.animationsEnabled) {
            VortexIntro(palette = palette, onDone = { showIntro = false })
        }
        }
    }
}

@Composable
private fun FloatingBottomNav(
    currentTab: MainTab,
    language: AppLanguage,
    hasUpdate: Boolean,
    palette: VortexPalette,
    onSelect: (MainTab) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp)
            .clip(vShape(22.dp))
            .background(palette.popover)
            .border(1.dp, palette.rim, vShape(22.dp))
            .padding(horizontal = 8.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.SpaceEvenly,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        MainTab.entries.forEach { tab ->
            val selected = currentTab == tab
            val lbl = tab.title(language)
            Column(
                modifier = Modifier
                    .weight(1f)
                    .clip(vShape(16.dp))
                    .background(if (selected) palette.accent.copy(alpha = 0.22f) else Color.Transparent)
                    .clickable { onSelect(tab) }
                    .padding(vertical = 13.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Box {
                    Icon(
                        imageVector = tab.icon,
                        contentDescription = lbl,
                        tint = if (selected) palette.accentText else palette.ink3,
                        modifier = Modifier.size(24.dp),
                    )
                    if (tab == MainTab.Settings && hasUpdate) {
                        Box(
                            modifier = Modifier
                                .align(Alignment.TopEnd)
                                .size(8.dp)
                                .clip(CircleShape)
                                .background(palette.accent),
                        )
                    }
                }
            }
        }
    }
}
