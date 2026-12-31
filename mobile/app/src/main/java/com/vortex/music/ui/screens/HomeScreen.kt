package com.vortex.music.ui.screens

import com.vortex.music.ui.theme.vShape
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import com.vortex.music.R
import com.vortex.music.model.AppLanguage
import com.vortex.music.model.TrackItem
import com.vortex.music.player.VortexPlayerController
import com.vortex.music.player.VortexUiState
import com.vortex.music.ui.components.CoverArt
import com.vortex.music.ui.components.TrackRowItem
import com.vortex.music.ui.theme.VortexPalette

@Composable
fun HomeScreen(
    state: VortexUiState,
    controller: VortexPlayerController,
    palette: VortexPalette,
    onTrackMenu: (TrackItem) -> Unit,
    onOpenSearch: () -> Unit,
    bottomInsetPadding: androidx.compose.ui.unit.Dp,
) {
    val isEn = state.settings.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es
    val featuredPool = (state.history + state.likedTracks + state.discoverTracks + state.localTracks)
        .distinctBy { it.id }
    val recommended = state.discoverTracks.ifEmpty { featuredPool }
    val lastPlayed = state.history.firstOrNull()

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(top = 12.dp, bottom = bottomInsetPadding),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        // Vortex Header
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Image(
                        painter = painterResource(id = R.drawable.vortex_logo_round),
                        contentDescription = "Vortex",
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape),
                    )
                    Spacer(Modifier.width(10.dp))
                    Column {
                        Text(
                            text = "Vortex",
                            color = palette.ink,
                            fontSize = 22.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        Text(
                            text = tr("Algo nuevo para escuchar", "Something new to listen to"),
                            color = palette.ink3,
                            fontSize = 12.sp,
                        )
                    }
                }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    IconButton(onClick = { controller.loadDiscoverIfNeeded(force = true) }) {
                        Icon(Icons.Rounded.Refresh, contentDescription = tr("Actualizar", "Refresh"), tint = palette.ink2)
                    }
                    val activeProf = state.activeProfile
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .background(Color(activeProf?.colorHex ?: 0xFFA77BFFL))
                            .clickable { controller.openProfileGate() },
                        contentAlignment = Alignment.Center,
                    ) {
                        if (!activeProf?.avatarUrl.isNullOrBlank()) {
                            AsyncImage(
                                model = activeProf?.avatarUrl,
                                contentDescription = activeProf?.name,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize(),
                            )
                        } else {
                            Text(
                                text = activeProf?.name?.trim()?.firstOrNull()?.uppercase() ?: "V",
                                color = Color(0xFF0E0818),
                                fontSize = 14.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                        }
                    }
                }
            }
        }

        // Continue listening
        if (lastPlayed != null && state.currentTrack == null) {
            item {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp)
                        .clip(vShape(18.dp))
                        .background(palette.card(0.72f))
                        .border(1.dp, palette.rim, vShape(18.dp))
                        .clickable { controller.playFromList(state.history, 0) }
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    CoverArt(url = lastPlayed.bestCoverUrl(), palette = palette, size = 60.dp, radius = 12.dp)
                    Spacer(Modifier.width(12.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(tr("SEGUIR ESCUCHANDO", "KEEP LISTENING"), color = palette.accentText, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                        Text(lastPlayed.title, color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(lastPlayed.artist, color = palette.ink3, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    Icon(Icons.Rounded.PlayArrow, contentDescription = tr("Reproducir", "Play"), tint = palette.accentText, modifier = Modifier.size(30.dp))
                }
            }
        }

        if (recommended.isNotEmpty()) {
            item {
                Text(
                    if (state.history.isEmpty()) tr("Para empezar", "To get started") else tr("Recomendado para ti", "Recommended for you"),
                    color = palette.ink,
                    fontSize = 17.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 18.dp),
                )
            }
        }

        // Featured Cover Carousel ("Algo nuevo")
        item {
            if (recommended.isEmpty() && state.discoverLoading) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(190.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator(color = palette.accentText)
                }
            } else if (recommended.isNotEmpty()) {
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 18.dp),
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    itemsIndexed(recommended.take(12)) { idx, track ->
                        Column(
                            modifier = Modifier
                                .width(156.dp)
                                .clip(vShape(18.dp))
                                .background(palette.card(0.65f))
                                .border(1.dp, palette.rim, vShape(18.dp))
                                .clickable { controller.playFromList(recommended, idx) }
                                .padding(10.dp),
                        ) {
                            Box {
                                CoverArt(
                                    url = track.bestCoverUrl(),
                                    palette = palette,
                                    size = 136.dp,
                                    radius = 14.dp,
                                )
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.BottomEnd)
                                        .padding(6.dp)
                                        .size(34.dp)
                                        .clip(CircleShape)
                                        .background(palette.accent),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        Icons.Rounded.PlayArrow,
                                        contentDescription = "Reproducir",
                                        tint = Color(0xFF0E0818),
                                        modifier = Modifier.size(20.dp),
                                    )
                                }
                            }
                            Spacer(Modifier.height(8.dp))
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
                                color = palette.ink3,
                                fontSize = 11.5.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }

        // Daily Mix Cards ("Para ti" & Mix aleatorio)
        if (featuredPool.size >= 3) {
            item {
                Column(modifier = Modifier.padding(horizontal = 18.dp)) {
                    Text(tr("Mixes para ti", "Mixes for you"), color = palette.ink, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                    Spacer(Modifier.height(10.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        MixCard(
                            title = tr("Para ti", "For you"),
                            subtitle = tr("Parecido a lo que escuchas", "Like what you listen to"),
                            badge = "MIX 1",
                            palette = palette,
                            modifier = Modifier.weight(1f),
                            onClick = { controller.playShuffled(recommended) },
                        )
                        val topArtist = state.stats.playsByArtist.maxByOrNull { it.value }?.key
                            ?: featuredPool.first().artist
                        val artistTracks = featuredPool.filter { it.artist.equals(topArtist, true) }
                            .ifEmpty { featuredPool.reversed() }
                        MixCard(
                            title = if (isEn) "$topArtist Mix" else "Mix de $topArtist",
                            subtitle = if (isEn) "${artistTracks.size} songs" else "${artistTracks.size} canciones",
                            badge = "MIX 2",
                            palette = palette,
                            modifier = Modifier.weight(1f),
                            onClick = { controller.playShuffled(artistTracks) },
                        )
                    }
                }
            }
        }

        // Quick Picks ("Canciones para ti")
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(tr("Canciones para ti", "Songs for you"), color = palette.ink, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                if (recommended.isNotEmpty()) {
                    Row(
                        modifier = Modifier
                            .clip(vShape(14.dp))
                            .background(palette.accent.copy(alpha = 0.2f))
                            .clickable { controller.playShuffled(recommended) }
                            .padding(horizontal = 12.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Rounded.Shuffle, null, tint = palette.accentText, modifier = Modifier.size(15.dp))
                        Spacer(Modifier.width(5.dp))
                        Text(tr("Mezclar", "Shuffle"), color = palette.accentText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }

        if (recommended.isEmpty() && !state.discoverLoading) {
            item {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp)
                        .clip(vShape(18.dp))
                        .background(palette.card(0.65f))
                        .clickable(onClick = onOpenSearch)
                        .padding(20.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        tr(
                            "Toca aquí para buscar tus canciones y artistas favoritos",
                            "Tap here to search your favorite songs and artists",
                        ),
                        color = palette.ink2,
                        fontSize = 14.sp,
                    )
                }
            }
        } else {
            itemsIndexed(recommended.take(20)) { idx, track ->
                TrackRowItem(
                    track = track,
                    palette = palette,
                    isCurrent = state.currentTrack?.id == track.id,
                    onClick = { controller.playFromList(recommended, idx) },
                    onMoreClick = { onTrackMenu(track) },
                    modifier = Modifier.padding(horizontal = 10.dp),
                )
            }
        }
    }
}

@Composable
private fun MixCard(
    title: String,
    subtitle: String,
    badge: String,
    palette: VortexPalette,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Box(
        modifier = modifier
            .height(104.dp)
            .clip(vShape(18.dp))
            .background(
                Brush.linearGradient(
                    listOf(
                        palette.accent.copy(alpha = 0.36f),
                        palette.card(0.92f),
                    )
                )
            )
            .border(1.dp, palette.rim, vShape(18.dp))
            .clickable(onClick = onClick)
            .padding(14.dp),
    ) {
        Column(
            modifier = Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = badge,
                color = palette.accentText,
                fontSize = 10.5.sp,
                fontWeight = FontWeight.ExtraBold,
            )
            Column {
                Text(
                    text = title,
                    color = palette.ink,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = subtitle,
                    color = palette.ink2,
                    fontSize = 11.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
