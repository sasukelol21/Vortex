package com.vortex.music.ui.components

import com.vortex.music.ui.theme.vShape
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.Animatable
import android.content.Intent
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.PlaylistAdd
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Equalizer
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.Lyrics
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.DownloadDone
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import com.vortex.music.model.AppLanguage
import com.vortex.music.model.MOBILE_EQ_PRESETS
import com.vortex.music.model.Playlist
import com.vortex.music.model.RepeatMode
import com.vortex.music.model.ShareLinkCodec
import com.vortex.music.model.TrackItem
import com.vortex.music.model.TrackSource
import com.vortex.music.model.VortexI18n
import com.vortex.music.player.VortexPlayerController
import com.vortex.music.player.VortexUiState
import com.vortex.music.ui.theme.AuroraBackdrop
import com.vortex.music.ui.theme.VortexPalette

fun formatMs(ms: Long): String {
    val totalSec = (ms / 1000L).coerceAtLeast(0L)
    val m = totalSec / 60L
    val s = totalSec % 60L
    return "%d:%02d".format(m, s)
}

/** Lists show covers tiny, so ask the server for a small one: it loads much sooner. */
private fun smallCoverUrl(url: String): String = when {
    url.endsWith("/hqdefault.jpg") -> url.removeSuffix("hqdefault.jpg") + "mqdefault.jpg"
    "-t500x500." in url -> url.replace("-t500x500.", "-t300x300.")
    else -> url.replace(Regex("=w\\d+-h\\d+"), "=w226-h226")
}

@Composable
fun CoverArt(
    url: String?,
    palette: VortexPalette,
    size: Dp,
    radius: Dp = 10.dp,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .size(size)
            .clip(vShape(radius))
            .background(palette.raised),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = Icons.Rounded.MusicNote,
            contentDescription = null,
            tint = palette.ink3,
            modifier = Modifier.size(size * 0.42f),
        )
        if (!url.isNullOrBlank()) {
            AsyncImage(
                model = if (size <= 64.dp) smallCoverUrl(url) else url,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

@Composable
fun TrackRowItem(
    track: TrackItem,
    palette: VortexPalette,
    isCurrent: Boolean,
    onClick: () -> Unit,
    onMoreClick: () -> Unit,
    modifier: Modifier = Modifier,
    isLiked: Boolean = false,
    onToggleLike: (() -> Unit)? = null,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(vShape(14.dp))
            .background(if (isCurrent) palette.accent.copy(alpha = 0.16f) else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(contentAlignment = Alignment.Center) {
            CoverArt(url = track.bestCoverUrl(), palette = palette, size = 48.dp, radius = 10.dp)
            if (isCurrent) {
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(vShape(10.dp))
                        .background(Color.Black.copy(alpha = 0.45f)),
                    contentAlignment = Alignment.Center,
                ) {
                    PlayingBars(color = Color.White)
                }
            }
        }
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = track.title,
                color = if (isCurrent) palette.accentText else palette.ink,
                fontSize = 14.sp,
                fontWeight = if (isCurrent) FontWeight.SemiBold else FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(2.dp))
            val subText = buildString {
                append(track.artist)
                if (track.source == TrackSource.SoundCloud) append(" · SoundCloud")
                if (track.durationMs > 0L) append(" · ${formatMs(track.durationMs)}")
            }
            Text(
                text = subText,
                color = palette.ink3,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (onToggleLike != null) {
            IconButton(onClick = onToggleLike, modifier = Modifier.size(36.dp)) {
                LikeIcon(
                    liked = isLiked,
                    tint = if (isLiked) palette.accentText else palette.ink3,
                    modifier = Modifier.size(19.dp),
                )
            }
        }
        IconButton(onClick = onMoreClick, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = Icons.Rounded.MoreVert,
                contentDescription = "Opciones",
                tint = palette.ink3,
                modifier = Modifier.size(20.dp),
            )
        }
    }
}

/**
 * Floating Vortex Mini-Player capsule with full-width cover-tinted progress fill (matching Vortex Desktop!)
 */
@Composable
fun MiniPlayerBar(
    state: VortexUiState,
    palette: VortexPalette,
    onExpand: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    onToggleLike: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val track = state.currentTrack ?: return
    val progress = if (state.durationMs > 0L) {
        (state.positionMs.toFloat() / state.durationMs.toFloat()).coerceIn(0f, 1f)
    } else 0f
    val liked = state.isLiked(track.id)

    Box(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp)
            .height(64.dp)
            .clip(vShape(20.dp))
            .background(palette.popover)
            .border(1.dp, palette.rim, vShape(20.dp))
            .clickable(onClick = onExpand),
    ) {
        // Full-bar progress fill (Vortex Desktop IslandScrubber signature look!)
        Box(
            modifier = Modifier
                .fillMaxHeight()
                .fillMaxWidth(progress)
                .background(
                    Brush.horizontalGradient(
                        listOf(
                            palette.accent.copy(alpha = 0.30f),
                            palette.accent.copy(alpha = 0.16f),
                        )
                    )
                )
        )

        Row(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CoverArt(url = track.bestCoverUrl(), palette = palette, size = 44.dp, radius = 12.dp)
            Spacer(Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = track.title,
                    color = palette.ink,
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = track.artist,
                    color = palette.ink2,
                    fontSize = 11.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            IconButton(onClick = onToggleLike, modifier = Modifier.size(36.dp)) {
                Icon(
                    imageVector = if (liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                    contentDescription = "Me gusta",
                    tint = if (liked) palette.accentText else palette.ink2,
                    modifier = Modifier.size(20.dp),
                )
            }
            IconButton(onClick = onTogglePlay, modifier = Modifier.size(40.dp)) {
                if (state.isLoadingTrack) {
                    CircularProgressIndicator(
                        color = palette.accentText,
                        strokeWidth = 2.dp,
                        modifier = Modifier.size(20.dp),
                    )
                } else {
                    Icon(
                        imageVector = if (state.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                        contentDescription = "Reproducir o pausar",
                        tint = palette.ink,
                        modifier = Modifier.size(26.dp),
                    )
                }
            }
            IconButton(onClick = onNext, modifier = Modifier.size(36.dp)) {
                Icon(
                    imageVector = Icons.Rounded.SkipNext,
                    contentDescription = "Siguiente",
                    tint = palette.ink2,
                    modifier = Modifier.size(22.dp),
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FullPlayerOverlay(
    state: VortexUiState,
    controller: VortexPlayerController,
    palette: VortexPalette,
    onClose: () -> Unit,
    onOpenArtist: (String?, String, String?) -> Unit,
    onOpenPlaylistPicker: (TrackItem) -> Unit,
) {
    val track = state.currentTrack ?: return
    val isEn = state.settings.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es
    val context = LocalContext.current
    var activeTab by remember { mutableIntStateOf(0) } // 0=Now, 1=Letras, 2=Sonido, 3=Cola
    val liked = state.isLiked(track.id)

    // The player swallows taps on its empty areas; otherwise they reach the song list behind it.
    Box(modifier = Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { } }) {
        AuroraBackdrop(
            palette = palette,
            enabled = state.settings.auroraEnabled && state.settings.animationsEnabled,
            wallpaperPath = state.settings.wallpaperPath,
            wallpaperDim = state.settings.wallpaperDim,
            wallpaperBlur = state.settings.wallpaperBlur,
        )

        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 20.dp),
        ) {
            // Top bar
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                IconButton(onClick = onClose) {
                    Icon(
                        imageVector = Icons.Rounded.KeyboardArrowDown,
                        contentDescription = tr("Cerrar", "Close"),
                        tint = palette.ink,
                        modifier = Modifier.size(28.dp),
                    )
                }
                Text(
                    text = when (activeTab) {
                        1 -> tr("Letras", "Lyrics")
                        2 -> tr("Sonido y DSP", "Sound & DSP")
                        3 -> "${tr("Cola", "Queue")} (${state.queue.size})"
                        else -> tr("Reproduciendo", "Now playing")
                    },
                    color = palette.ink2,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                IconButton(onClick = {
                    val shareText = ShareLinkCodec.encodeTrackShare(track)
                    val sendIntent = Intent(Intent.ACTION_SEND).apply {
                        type = "text/plain"
                        putExtra(Intent.EXTRA_TEXT, shareText)
                    }
                    context.startActivity(Intent.createChooser(sendIntent, tr("Compartir con Vortex", "Share with Vortex")))
                }) {
                    Icon(
                        imageVector = Icons.Rounded.Share,
                        contentDescription = tr("Compartir", "Share"),
                        tint = palette.ink2,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }

            // Segmented tab selector
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(vShape(16.dp))
                    .background(palette.card(0.72f))
                    .padding(4.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
            ) {
                val tabs = listOf(
                    0 to tr("Portada", "Cover"),
                    1 to tr("Letras", "Lyrics"),
                    2 to tr("Sonido", "Sound"),
                    3 to tr("Cola", "Queue"),
                )
                tabs.forEach { (idx, label) ->
                    val sel = activeTab == idx
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .clip(vShape(12.dp))
                            .background(if (sel) palette.accent.copy(alpha = 0.28f) else Color.Transparent)
                            .clickable { activeTab = idx }
                            .padding(vertical = 8.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = label,
                            color = if (sel) palette.ink else palette.ink3,
                            fontSize = 12.sp,
                            fontWeight = if (sel) FontWeight.SemiBold else FontWeight.Medium,
                        )
                    }
                }
            }

            Spacer(Modifier.height(14.dp))

            // Main content area
            Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                AnimatedContent(
                    targetState = activeTab,
                    transitionSpec = { fadeIn() togetherWith fadeOut() },
                    label = "player_tab",
                ) { tab ->
                    when (tab) {
                        0 -> {
                            val spinning = LocalAnimationsEnabled.current
                            val angle = remember { Animatable(0f) }
                            LaunchedEffect(spinning, state.isPlaying) {
                                while (spinning && state.isPlaying) {
                                    angle.snapTo(angle.value % 360f)
                                    angle.animateTo(angle.value + 360f, tween(14_000, easing = LinearEasing))
                                }
                            }
                            val coverShape = if (spinning) CircleShape else vShape(24.dp)
                            Column(
                                modifier = Modifier.fillMaxSize(),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.Center,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth(0.86f)
                                        .aspectRatio(1f)
                                        .graphicsLayer { rotationZ = if (spinning) angle.value else 0f }
                                        .clip(coverShape)
                                        .background(palette.raised)
                                        .border(1.dp, palette.rim, coverShape),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.MusicNote,
                                        contentDescription = null,
                                        tint = palette.ink3,
                                        modifier = Modifier.size(64.dp),
                                    )
                                    track.bestCoverUrl()?.let { url ->
                                        AsyncImage(
                                            model = url,
                                            contentDescription = track.title,
                                            contentScale = ContentScale.Crop,
                                            modifier = Modifier.fillMaxSize(),
                                        )
                                    }
                                }
                                Spacer(Modifier.height(22.dp))
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = track.title,
                                            color = palette.ink,
                                            fontSize = 20.sp,
                                            fontWeight = FontWeight.Bold,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Spacer(Modifier.height(4.dp))
                                        Text(
                                            text = track.artist,
                                            color = palette.accentText,
                                            fontSize = 14.sp,
                                            fontWeight = FontWeight.Medium,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.clickable {
                                                onClose()
                                                onOpenArtist(track.artistId, track.artist, track.bestCoverUrl())
                                            },
                                        )
                                    }
                                    IconButton(onClick = { onOpenPlaylistPicker(track) }) {
                                        Icon(
                                            imageVector = Icons.AutoMirrored.Rounded.PlaylistAdd,
                                            contentDescription = "Añadir a playlist",
                                            tint = palette.ink2,
                                        )
                                    }
                                    IconButton(onClick = { controller.toggleLike(track) }) {
                                        LikeIcon(
                                            liked = liked,
                                            tint = if (liked) palette.accentText else palette.ink2,
                                        )
                                    }
                                }
                            }
                        }

                        1 -> {
                            // Synced Lyrics panel with auto-scroll & tap-to-seek!
                            val listState = rememberLazyListState()
                            val activeLineIdx = remember(state.positionMs, state.lyrics) {
                                state.lyrics.indexOfLast { it.timeMs >= 0L && it.timeMs <= state.positionMs + 250L }
                            }
                            LaunchedEffect(activeLineIdx) {
                                if (activeLineIdx >= 0) {
                                    listState.animateScrollToItem((activeLineIdx - 2).coerceAtLeast(0))
                                }
                            }

                            if (state.lyricsLoading) {
                                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                    CircularProgressIndicator(color = palette.accentText)
                                }
                            } else if (state.lyrics.isEmpty()) {
                                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                        Icon(Icons.Rounded.Lyrics, null, tint = palette.ink3, modifier = Modifier.size(40.dp))
                                        Spacer(Modifier.height(10.dp))
                                        Text(
                                            tr("No se encontraron letras para esta pista", "No lyrics found for this track"),
                                            color = palette.ink3,
                                            fontSize = 14.sp,
                                            textAlign = TextAlign.Center,
                                        )
                                    }
                                }
                            } else {
                                LazyColumn(
                                    state = listState,
                                    modifier = Modifier.fillMaxSize(),
                                    contentPadding = PaddingValues(vertical = 28.dp),
                                    verticalArrangement = Arrangement.spacedBy(14.dp),
                                ) {
                                    itemsIndexed(state.lyrics) { idx, line ->
                                        val isNow = idx == activeLineIdx
                                        Text(
                                            text = line.text,
                                            color = if (isNow) palette.ink else palette.ink3.copy(alpha = 0.72f),
                                            fontSize = if (isNow) 22.sp else 17.sp,
                                            fontWeight = if (isNow) FontWeight.Bold else FontWeight.Medium,
                                            lineHeight = if (isNow) 28.sp else 23.sp,
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .clip(vShape(10.dp))
                                                .clickable(enabled = line.timeMs >= 0L) {
                                                    controller.seekTo(line.timeMs)
                                                }
                                                .padding(vertical = 4.dp, horizontal = 6.dp),
                                        )
                                    }
                                }
                            }
                        }

                        2 -> {
                            // Native Android DSP Equalizer + Speed/Pitch + Sleep Timer!
                            val cfg = state.settings
                            val bandLabels = listOf("60 Hz", "230 Hz", "910 Hz", "3.6 kHz", "14 kHz")
                            Column(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .verticalScroll(rememberScrollState()),
                                verticalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(vShape(16.dp))
                                        .background(palette.card(0.72f))
                                        .padding(14.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Icon(Icons.Rounded.Equalizer, null, tint = palette.accentText)
                                        Spacer(Modifier.width(10.dp))
                                        Column {
                                            val presetDisp = MOBILE_EQ_PRESETS.find { it.name == cfg.eqPreset }?.label(cfg.language)
                                                ?: if (cfg.eqPreset == "Personalizado") tr("Personalizado", "Custom") else cfg.eqPreset
                                            Text(tr("Ecualizador nativo", "Native equalizer"), color = palette.ink, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                                            Text("${tr("Preajuste", "Preset")}: $presetDisp", color = palette.ink3, fontSize = 12.sp)
                                        }
                                    }
                                    Switch(
                                        checked = cfg.eqEnabled,
                                        onCheckedChange = { controller.toggleEq() },
                                        colors = SwitchDefaults.colors(checkedTrackColor = palette.accent),
                                    )
                                }

                                FlowRow(
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    verticalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    MOBILE_EQ_PRESETS.forEach { preset ->
                                        val active = cfg.eqPreset == preset.name
                                        Box(
                                            modifier = Modifier
                                                .clip(vShape(12.dp))
                                                .background(if (active) palette.accent else palette.card(0.72f))
                                                .clickable { controller.applyEqPreset(preset.name) }
                                                .padding(horizontal = 12.dp, vertical = 7.dp),
                                        ) {
                                            Text(
                                                text = preset.label(cfg.language),
                                                color = if (active) Color(0xFF0E0818) else palette.ink2,
                                                fontSize = 12.sp,
                                                fontWeight = FontWeight.SemiBold,
                                            )
                                        }
                                    }
                                }

                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(vShape(16.dp))
                                        .background(palette.card(0.65f))
                                        .padding(12.dp),
                                ) {
                                    for (i in 0 until 5) {
                                        val db = cfg.eqBands.getOrElse(i) { 0f }
                                        Row(verticalAlignment = Alignment.CenterVertically) {
                                            Text(bandLabels[i], color = palette.ink3, fontSize = 11.sp, modifier = Modifier.width(50.dp))
                                            Slider(
                                                value = db,
                                                onValueChange = { controller.setEqBand(i, it) },
                                                valueRange = -12f..12f,
                                                modifier = Modifier.weight(1f),
                                                colors = SliderDefaults.colors(
                                                    thumbColor = palette.accent,
                                                    activeTrackColor = palette.accent,
                                                ),
                                            )
                                            Text(
                                                text = "%+.0f dB".format(db),
                                                color = palette.ink2,
                                                fontSize = 11.sp,
                                                modifier = Modifier.width(42.dp),
                                                textAlign = TextAlign.End,
                                            )
                                        }
                                    }
                                }

                                // Speed & Pitch
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(vShape(16.dp))
                                        .background(palette.card(0.65f))
                                        .padding(14.dp),
                                ) {
                                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                        Text(tr("Velocidad", "Speed"), color = palette.ink, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                                        Text("%.2f×".format(cfg.speed), color = palette.accentText, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                                    }
                                    Slider(
                                        value = cfg.speed,
                                        onValueChange = { controller.setSpeed(it) },
                                        valueRange = 0.5f..2.0f,
                                        colors = SliderDefaults.colors(thumbColor = palette.accent, activeTrackColor = palette.accent),
                                    )
                                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                        Text(tr("Tono (Pitch)", "Pitch"), color = palette.ink, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                                        Text("%.2f×".format(cfg.pitch), color = palette.accentText, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                                    }
                                    Slider(
                                        value = cfg.pitch,
                                        onValueChange = { controller.setPitch(it) },
                                        valueRange = 0.5f..1.5f,
                                        colors = SliderDefaults.colors(thumbColor = palette.accent, activeTrackColor = palette.accent),
                                    )
                                }

                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(vShape(16.dp))
                                        .background(palette.card(0.65f))
                                        .padding(horizontal = 14.dp, vertical = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Text(
                                        tr("Parar al terminar la canción", "Stop after this song"),
                                        color = palette.ink,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Switch(
                                        checked = state.stopAfterCurrent,
                                        onCheckedChange = { controller.toggleStopAfterCurrent() },
                                        colors = SwitchDefaults.colors(checkedTrackColor = palette.accent),
                                    )
                                }
                                Spacer(Modifier.height(10.dp))

                                // Sleep timer
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(vShape(16.dp))
                                        .background(palette.card(0.65f))
                                        .padding(14.dp),
                                ) {
                                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                        Text(tr("Temporizador", "Sleep timer"), color = palette.ink, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                                        Text(
                                            text = state.sleepRemainingSec?.let { formatMs(it * 1000L) } ?: tr("Apagado", "Off"),
                                            color = palette.accentText,
                                            fontSize = 12.sp,
                                        )
                                    }
                                    Spacer(Modifier.height(8.dp))
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        listOf(null to tr("No", "Off"), 15 to "15m", 30 to "30m", 45 to "45m", 60 to "60m").forEach { (mins, lbl) ->
                                            Box(
                                                modifier = Modifier
                                                    .clip(vShape(10.dp))
                                                    .background(palette.deep.copy(alpha = 0.7f))
                                                    .clickable { controller.setSleepTimerMinutes(mins) }
                                                    .padding(horizontal = 12.dp, vertical = 6.dp),
                                            ) {
                                                Text(lbl, color = palette.ink2, fontSize = 12.sp)
                                            }
                                        }
                                    }
                                }
                                Spacer(Modifier.height(10.dp))
                            }
                        }

                        else -> {
                            // Queue tab
                            LazyColumn(
                                modifier = Modifier.fillMaxSize(),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                itemsIndexed(state.queue) { idx, item ->
                                    val isCur = idx == state.queueIndex
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(vShape(12.dp))
                                            .background(if (isCur) palette.accent.copy(alpha = 0.18f) else Color.Transparent)
                                            .clickable { controller.playQueueIndex(idx) }
                                            .padding(horizontal = 8.dp, vertical = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        CoverArt(url = item.bestCoverUrl(), palette = palette, size = 42.dp, radius = 8.dp)
                                        Spacer(Modifier.width(10.dp))
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                item.title,
                                                color = if (isCur) palette.accentText else palette.ink,
                                                fontSize = 13.5.sp,
                                                fontWeight = if (isCur) FontWeight.SemiBold else FontWeight.Normal,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Text(
                                                item.artist,
                                                color = palette.ink3,
                                                fontSize = 11.5.sp,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                        IconButton(
                                            onClick = { controller.moveInQueue(idx, idx - 1) },
                                            enabled = idx > 0,
                                            modifier = Modifier.size(32.dp),
                                        ) {
                                            Icon(Icons.Rounded.KeyboardArrowUp, tr("Subir", "Move up"), tint = palette.ink3, modifier = Modifier.size(20.dp))
                                        }
                                        IconButton(
                                            onClick = { controller.moveInQueue(idx, idx + 1) },
                                            enabled = idx < state.queue.lastIndex,
                                            modifier = Modifier.size(32.dp),
                                        ) {
                                            Icon(Icons.Rounded.KeyboardArrowDown, tr("Bajar", "Move down"), tint = palette.ink3, modifier = Modifier.size(20.dp))
                                        }
                                        if (!isCur) {
                                            IconButton(onClick = { controller.removeFromQueue(idx) }) {
                                                Icon(Icons.Rounded.Close, null, tint = palette.ink3, modifier = Modifier.size(18.dp))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Bottom scrubber + transport controls (always visible!)
            val dur = state.durationMs.coerceAtLeast(1L)
            var draggingPos by remember { mutableStateOf<Float?>(null) }
            val sliderVal = draggingPos ?: (state.positionMs.toFloat() / dur.toFloat()).coerceIn(0f, 1f)

            Slider(
                value = sliderVal,
                onValueChange = { draggingPos = it },
                onValueChangeFinished = {
                    draggingPos?.let { controller.seekTo((it * dur).toLong()) }
                    draggingPos = null
                },
                colors = SliderDefaults.colors(
                    thumbColor = palette.ink,
                    activeTrackColor = palette.accent,
                    inactiveTrackColor = palette.ink.copy(alpha = 0.18f),
                ),
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(formatMs((sliderVal * dur).toLong()), color = palette.ink3, fontSize = 11.5.sp)
                Text(formatMs(state.durationMs), color = palette.ink3, fontSize = 11.5.sp)
            }

            Spacer(Modifier.height(6.dp))

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 16.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = { controller.toggleShuffle() }) {
                    Icon(
                        imageVector = Icons.Rounded.Shuffle,
                        contentDescription = "Aleatorio",
                        tint = if (state.settings.shuffle) palette.accentText else palette.ink3,
                        modifier = Modifier.size(22.dp),
                    )
                }
                IconButton(onClick = { controller.prevTrack() }, modifier = Modifier.size(48.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.SkipPrevious,
                        contentDescription = "Anterior",
                        tint = palette.ink,
                        modifier = Modifier.size(34.dp),
                    )
                }
                Box(contentAlignment = Alignment.Center) {
                    if (state.isPlaying && LocalAnimationsEnabled.current) {
                        val wave = rememberInfiniteTransition(label = "wave")
                        val w by wave.animateFloat(
                            initialValue = 0f,
                            targetValue = 1f,
                            animationSpec = infiniteRepeatable(tween(1600, easing = LinearEasing)),
                            label = "wave_progress",
                        )
                        Box(
                            modifier = Modifier
                                .size(66.dp)
                                .graphicsLayer {
                                    scaleX = 1f + 0.35f * w
                                    scaleY = 1f + 0.35f * w
                                    alpha = 1f - w
                                }
                                .border(2.dp, palette.accent, CircleShape),
                        )
                    }
                    Box(
                        modifier = Modifier
                            .size(66.dp)
                            .clip(CircleShape)
                            .background(palette.ink)
                            .clickable { controller.togglePlayPause() },
                        contentAlignment = Alignment.Center,
                    ) {
                        if (state.isLoadingTrack) {
                            CircularProgressIndicator(
                                color = palette.deep,
                                strokeWidth = 2.5.dp,
                                modifier = Modifier.size(26.dp),
                            )
                        } else {
                            Icon(
                                imageVector = if (state.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                contentDescription = "Play/Pausa",
                                tint = palette.deep,
                                modifier = Modifier.size(36.dp),
                            )
                        }
                    }
                }
                IconButton(onClick = { controller.nextTrack() }, modifier = Modifier.size(48.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.SkipNext,
                        contentDescription = "Siguiente",
                        tint = palette.ink,
                        modifier = Modifier.size(34.dp),
                    )
                }
                IconButton(onClick = { controller.cycleRepeat() }) {
                    val repIcon = if (state.settings.repeat == RepeatMode.One) {
                        Icons.Rounded.RepeatOne
                    } else {
                        Icons.Rounded.Repeat
                    }
                    Icon(
                        imageVector = repIcon,
                        contentDescription = "Repetir",
                        tint = if (state.settings.repeat != RepeatMode.Off) palette.accentText else palette.ink3,
                        modifier = Modifier.size(22.dp),
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TrackOptionsSheet(
    track: TrackItem,
    liked: Boolean,
    palette: VortexPalette,
    onDismiss: () -> Unit,
    onPlayNext: () -> Unit,
    onEnqueue: () -> Unit,
    onToggleLike: () -> Unit,
    onAddToPlaylist: () -> Unit,
    onGoToArtist: () -> Unit,
    onShare: () -> Unit,
    onRemoveFromPlaylist: (() -> Unit)? = null,
    downloaded: Boolean = false,
    downloading: Boolean = false,
    onToggleDownload: (() -> Unit)? = null,
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = palette.popover,
        contentColor = palette.ink,
    ) {
        Column(modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                CoverArt(url = track.bestCoverUrl(), palette = palette, size = 48.dp, radius = 10.dp)
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(track.title, color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(track.artist, color = palette.ink3, fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            Spacer(Modifier.height(14.dp))

            SheetActionRow(Icons.Rounded.PlayArrow, VortexI18n.t("Reproducir a continuación", "Play next"), palette) { onPlayNext(); onDismiss() }
            SheetActionRow(Icons.AutoMirrored.Rounded.QueueMusic, VortexI18n.t("Añadir a la cola", "Add to queue"), palette) { onEnqueue(); onDismiss() }
            SheetActionRow(
                if (liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                if (liked) VortexI18n.t("Quitar de Me gusta", "Remove from Liked") else VortexI18n.t("Guardar en Me gusta", "Save to Liked"),
                palette,
            ) { onToggleLike(); onDismiss() }
            SheetActionRow(Icons.AutoMirrored.Rounded.PlaylistAdd, VortexI18n.t("Añadir a una playlist…", "Add to playlist…"), palette) { onDismiss(); onAddToPlaylist() }
            if (onToggleDownload != null) {
                SheetActionRow(
                    if (downloaded) Icons.Rounded.DownloadDone else Icons.Rounded.Download,
                    when {
                        downloaded -> VortexI18n.t("Quitar descarga", "Remove download")
                        downloading -> VortexI18n.t("Descargando… (tocar para cancelar)", "Downloading… (tap to cancel)")
                        else -> VortexI18n.t("Descargar para sin conexión", "Download for offline")
                    },
                    palette,
                ) { onToggleDownload(); onDismiss() }
            }
            SheetActionRow(Icons.Rounded.Person, VortexI18n.t("Ir al artista (${track.artist})", "Go to artist (${track.artist})"), palette) { onDismiss(); onGoToArtist() }
            SheetActionRow(Icons.Rounded.Share, VortexI18n.t("Compartir enlace Vortex", "Share Vortex link"), palette) { onShare(); onDismiss() }
            if (onRemoveFromPlaylist != null) {
                SheetActionRow(Icons.Rounded.DeleteOutline, VortexI18n.t("Quitar de esta playlist", "Remove from this playlist"), palette) {
                    onRemoveFromPlaylist()
                    onDismiss()
                }
            }
            Spacer(Modifier.height(20.dp))
        }
    }
}

@Composable
private fun SheetActionRow(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    palette: VortexPalette,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(vShape(12.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 12.dp, horizontal = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon, null, tint = palette.accentText, modifier = Modifier.size(22.dp))
        Spacer(Modifier.width(14.dp))
        Text(label, color = palette.ink, fontSize = 14.5.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
fun AddToPlaylistDialog(
    track: TrackItem,
    playlists: List<Playlist>,
    palette: VortexPalette,
    onDismiss: () -> Unit,
    onPick: (String) -> Unit,
    onCreateNew: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = palette.popover,
        titleContentColor = palette.ink,
        textContentColor = palette.ink2,
        title = { Text(VortexI18n.t("Añadir a playlist", "Add to playlist"), fontWeight = FontWeight.Bold) },
        text = {
            if (playlists.isEmpty()) {
                Text(VortexI18n.t("Aún no tienes playlists. Crea una nueva desde Biblioteca.", "You don't have any playlists yet. Create one in Library."))
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    playlists.forEach { pl ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(vShape(10.dp))
                                .background(palette.raised)
                                .clickable {
                                    onPick(pl.id)
                                    onDismiss()
                                }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(pl.title, color = palette.ink, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                            Text(VortexI18n.t("${pl.tracks.size} pistas", "${pl.tracks.size} tracks"), color = palette.ink3, fontSize = 12.sp)
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = { onDismiss(); onCreateNew() }) {
                Text(VortexI18n.t("Nueva playlist", "New playlist"), color = palette.accentText)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(VortexI18n.t("Cerrar", "Close"), color = palette.ink3)
            }
        },
    )
}
