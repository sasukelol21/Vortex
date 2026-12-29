package com.vortex.music.ui.screens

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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.PlaylistAdd
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import com.vortex.music.model.AppLanguage
import com.vortex.music.model.TrackItem
import com.vortex.music.player.VortexPlayerController
import com.vortex.music.player.VortexUiState
import com.vortex.music.ui.components.CoverArt
import com.vortex.music.ui.components.TrackRowItem
import com.vortex.music.ui.theme.VortexPalette

@Composable
fun ArtistDetailScreen(
    state: VortexUiState,
    controller: VortexPlayerController,
    palette: VortexPalette,
    onBack: () -> Unit,
    onTrackMenu: (TrackItem) -> Unit,
    onOpenAlbum: (String, String, String?) -> Unit,
    onOpenArtist: (String?, String, String?) -> Unit,
    bottomInsetPadding: Dp,
) {
    val artist = state.activeArtist ?: return
    val isEn = state.settings.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es

    var showAllPopular by remember(artist.id, artist.name) { mutableStateOf(false) }
    var filterQuery by remember(artist.id, artist.name) { mutableStateOf("") }

    val fullDiscography = if (artist.allTracks.isNotEmpty()) artist.allTracks else artist.tracks
    val filteredAll = remember(fullDiscography, filterQuery) {
        val q = filterQuery.trim()
        if (q.isEmpty()) fullDiscography
        else fullDiscography.filter {
            it.title.contains(q, ignoreCase = true) || it.album.contains(q, ignoreCase = true)
        }
    }
    val popularShown = if (showAllPopular) artist.tracks else artist.tracks.take(5)

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomInsetPadding),
    ) {
        item {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(280.dp),
            ) {
                val heroUrl = artist.bannerUrl ?: artist.coverUrl
                if (!heroUrl.isNullOrBlank()) {
                    AsyncImage(
                        model = heroUrl,
                        contentDescription = artist.name,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize(),
                    )
                }
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(
                            Brush.verticalGradient(
                                listOf(
                                    Color.Black.copy(alpha = 0.25f),
                                    palette.deep.copy(alpha = 0.58f),
                                    palette.deep,
                                )
                            )
                        )
                )
                IconButton(
                    onClick = onBack,
                    modifier = Modifier
                        .padding(12.dp)
                        .clip(CircleShape)
                        .background(Color.Black.copy(alpha = 0.45f)),
                ) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Volver", tint = Color.White)
                }

                Column(
                    modifier = Modifier
                        .align(Alignment.BottomStart)
                        .padding(horizontal = 18.dp, vertical = 14.dp),
                ) {
                    Text(
                        text = artist.name,
                        color = palette.ink,
                        fontSize = 28.sp,
                        fontWeight = FontWeight.ExtraBold,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val subMeta = buildString {
                        if (artist.monthlyListeners.isNotBlank()) append(artist.monthlyListeners)
                        if (fullDiscography.isNotEmpty()) {
                            if (isNotEmpty()) append(" · ")
                            append("${fullDiscography.size} ${tr("canciones", "songs")}")
                        }
                    }
                    if (subMeta.isNotBlank()) {
                        Text(subMeta, color = palette.ink2, fontSize = 13.sp)
                    }
                    Spacer(Modifier.height(12.dp))
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        item {
                            Row(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(22.dp))
                                    .background(palette.accent)
                                    .clickable(enabled = fullDiscography.isNotEmpty()) {
                                        controller.playFromList(fullDiscography, 0)
                                    }
                                    .padding(horizontal = 16.dp, vertical = 9.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(Icons.Rounded.PlayArrow, null, tint = Color(0xFF0E0818), modifier = Modifier.size(18.dp))
                                Spacer(Modifier.width(4.dp))
                                Text(tr("Reproducir", "Play"), color = Color(0xFF0E0818), fontSize = 13.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                        item {
                            Row(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(22.dp))
                                    .background(palette.raised.copy(alpha = 0.92f))
                                    .clickable(enabled = fullDiscography.isNotEmpty()) {
                                        controller.playShuffled(fullDiscography)
                                    }
                                    .padding(horizontal = 14.dp, vertical = 9.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(Icons.Rounded.Shuffle, null, tint = palette.ink, modifier = Modifier.size(17.dp))
                                Spacer(Modifier.width(5.dp))
                                Text(tr("Aleatorio", "Shuffle"), color = palette.ink, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                            }
                        }
                        item {
                            Row(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(22.dp))
                                    .background(palette.raised.copy(alpha = 0.92f))
                                    .clickable(enabled = fullDiscography.isNotEmpty()) {
                                        controller.enqueueAll(fullDiscography)
                                    }
                                    .padding(horizontal = 13.dp, vertical = 9.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(Icons.AutoMirrored.Rounded.QueueMusic, null, tint = palette.ink, modifier = Modifier.size(17.dp))
                                Spacer(Modifier.width(5.dp))
                                Text(tr("A la cola", "Queue"), color = palette.ink, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                            }
                        }
                        item {
                            Row(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(22.dp))
                                    .background(palette.raised.copy(alpha = 0.92f))
                                    .clickable(enabled = fullDiscography.isNotEmpty()) {
                                        controller.saveTracksAsPlaylist(artist.name, fullDiscography)
                                    }
                                    .padding(horizontal = 13.dp, vertical = 9.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(Icons.AutoMirrored.Rounded.PlaylistAdd, null, tint = palette.ink, modifier = Modifier.size(17.dp))
                                Spacer(Modifier.width(5.dp))
                                Text(tr("Guardar lista", "Save list"), color = palette.ink, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                            }
                        }
                    }
                }
            }
        }

        if (state.artistLoading) {
            item {
                Box(Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = palette.accent)
                }
            }
        }

        // Popular Songs (only when not filtering)
        if (filterQuery.isBlank() && artist.tracks.isNotEmpty()) {
            item {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        tr("Canciones populares", "Popular songs"),
                        color = palette.ink,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    if (artist.tracks.size > 5) {
                        Text(
                            if (showAllPopular) tr("Ver menos", "Show less") else tr("Ver más", "See more"),
                            color = palette.accent,
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier
                                .clip(RoundedCornerShape(10.dp))
                                .clickable { showAllPopular = !showAllPopular }
                                .padding(horizontal = 8.dp, vertical = 4.dp),
                        )
                    }
                }
            }
            itemsIndexed(popularShown, key = { idx, t -> "pop_${idx}_${t.id}" }) { idx, tr ->
                TrackRowItem(
                    track = tr,
                    palette = palette,
                    isCurrent = state.currentTrack?.id == tr.id,
                    isLiked = state.isLiked(tr.id),
                    onToggleLike = { controller.toggleLike(tr) },
                    onClick = { controller.playFromList(artist.tracks, idx) },
                    onMoreClick = { onTrackMenu(tr) },
                    modifier = Modifier.padding(horizontal = 10.dp),
                )
            }
        }

        // Albums & Singles
        if (filterQuery.isBlank() && artist.albums.isNotEmpty()) {
            item {
                Spacer(Modifier.height(14.dp))
                Text(
                    tr("Álbumes y sencillos", "Albums & singles"),
                    color = palette.ink,
                    fontSize = 17.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 18.dp, vertical = 8.dp),
                )
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 18.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    items(artist.albums, key = { it.id }) { rel ->
                        Column(
                            modifier = Modifier
                                .width(130.dp)
                                .clickable { onOpenAlbum(rel.id, rel.title, rel.coverUrl) },
                        ) {
                            CoverArt(url = rel.coverUrl, palette = palette, size = 130.dp, radius = 14.dp)
                            Spacer(Modifier.height(6.dp))
                            Text(
                                rel.title,
                                color = palette.ink,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                rel.subtitle,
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

        // Similar Artists
        if (filterQuery.isBlank() && artist.similarArtists.isNotEmpty()) {
            item {
                Spacer(Modifier.height(14.dp))
                Text(
                    tr("Artistas similares", "Similar artists"),
                    color = palette.ink,
                    fontSize = 17.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 18.dp, vertical = 8.dp),
                )
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 18.dp),
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    items(artist.similarArtists, key = { it.id }) { sim ->
                        Column(
                            modifier = Modifier
                                .width(98.dp)
                                .clickable { onOpenArtist(sim.id, sim.title, sim.coverUrl) },
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            CoverArt(url = sim.coverUrl, palette = palette, size = 90.dp, radius = 45.dp)
                            Spacer(Modifier.height(6.dp))
                            Text(
                                sim.title,
                                color = palette.ink,
                                fontSize = 12.5.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                }
            }
        }

        // ALL SONGS section (no 100-song cap! Full discography + filter bar)
        if (fullDiscography.isNotEmpty() || artist.allTracksLoading) {
            item {
                Spacer(Modifier.height(16.dp))
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            "${tr("Todas las canciones", "All songs")} (${filteredAll.size})",
                            color = palette.ink,
                            fontSize = 17.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        if (artist.allTracksLoading) {
                            Spacer(Modifier.width(10.dp))
                            CircularProgressIndicator(
                                color = palette.accent,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
                // Inline filter box inside the artist page
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 6.dp)
                        .clip(RoundedCornerShape(16.dp))
                        .background(palette.raised.copy(alpha = 0.8f))
                        .border(1.dp, palette.rim, RoundedCornerShape(16.dp))
                        .padding(horizontal = 12.dp, vertical = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.Rounded.Search, null, tint = palette.ink3, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(8.dp))
                    Box(modifier = Modifier.weight(1f)) {
                        if (filterQuery.isEmpty()) {
                            Text(
                                tr("Filtrar canciones de ${artist.name}…", "Filter ${artist.name} songs…"),
                                color = palette.ink3,
                                fontSize = 13.5.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        BasicTextField(
                            value = filterQuery,
                            onValueChange = { filterQuery = it },
                            singleLine = true,
                            textStyle = TextStyle(color = palette.ink, fontSize = 13.5.sp),
                            cursorBrush = SolidColor(palette.accent),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    if (filterQuery.isNotEmpty()) {
                        IconButton(onClick = { filterQuery = "" }, modifier = Modifier.size(22.dp)) {
                            Icon(Icons.Rounded.Close, null, tint = palette.ink3, modifier = Modifier.size(16.dp))
                        }
                    }
                }
            }

            itemsIndexed(filteredAll, key = { idx, t -> "all_${idx}_${t.id}" }) { idx, tr ->
                TrackRowItem(
                    track = tr,
                    palette = palette,
                    isCurrent = state.currentTrack?.id == tr.id,
                    isLiked = state.isLiked(tr.id),
                    onToggleLike = { controller.toggleLike(tr) },
                    onClick = { controller.playFromList(filteredAll, idx) },
                    onMoreClick = { onTrackMenu(tr) },
                    modifier = Modifier.padding(horizontal = 10.dp),
                )
            }
        }
    }
}

@Composable
fun AlbumDetailScreen(
    state: VortexUiState,
    controller: VortexPlayerController,
    palette: VortexPalette,
    onBack: () -> Unit,
    onTrackMenu: (TrackItem) -> Unit,
    bottomInsetPadding: Dp,
) {
    val album = state.activeAlbum ?: return
    val isEn = state.settings.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomInsetPadding),
    ) {
        item {
            IconButton(onClick = onBack, modifier = Modifier.padding(10.dp)) {
                Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Volver", tint = palette.ink)
            }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 22.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                CoverArt(url = album.coverUrl, palette = palette, size = 180.dp, radius = 20.dp)
                Spacer(Modifier.height(14.dp))
                Text(
                    album.title,
                    color = palette.ink,
                    fontSize = 21.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.Center,
                )
                if (album.subtitle.isNotBlank()) {
                    Text(album.subtitle, color = palette.ink3, fontSize = 13.sp)
                }
                Spacer(Modifier.height(14.dp))
                LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    item {
                        Row(
                            modifier = Modifier
                                .clip(RoundedCornerShape(22.dp))
                                .background(palette.accent)
                                .clickable(enabled = album.tracks.isNotEmpty()) {
                                    controller.playFromList(album.tracks, 0)
                                }
                                .padding(horizontal = 18.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Icons.Rounded.PlayArrow, null, tint = Color(0xFF0E0818))
                            Spacer(Modifier.width(4.dp))
                            Text(tr("Reproducir", "Play"), color = Color(0xFF0E0818), fontWeight = FontWeight.Bold, fontSize = 13.5.sp)
                        }
                    }
                    item {
                        Row(
                            modifier = Modifier
                                .clip(RoundedCornerShape(22.dp))
                                .background(palette.raised)
                                .clickable(enabled = album.tracks.isNotEmpty()) {
                                    controller.playShuffled(album.tracks)
                                }
                                .padding(horizontal = 15.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Icons.Rounded.Shuffle, null, tint = palette.ink, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(5.dp))
                            Text(tr("Aleatorio", "Shuffle"), color = palette.ink, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                        }
                    }
                    item {
                        Row(
                            modifier = Modifier
                                .clip(RoundedCornerShape(22.dp))
                                .background(palette.raised)
                                .clickable(enabled = album.tracks.isNotEmpty()) {
                                    controller.saveTracksAsPlaylist(album.title, album.tracks)
                                }
                                .padding(horizontal = 14.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Icons.AutoMirrored.Rounded.PlaylistAdd, null, tint = palette.ink, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(5.dp))
                            Text(tr("Guardar", "Save"), color = palette.ink, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                        }
                    }
                }
                Spacer(Modifier.height(16.dp))
            }
        }

        if (state.albumLoading) {
            item {
                Box(Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = palette.accent)
                }
            }
        }

        itemsIndexed(album.tracks, key = { idx, t -> "alb_${idx}_${t.id}" }) { idx, tr ->
            TrackRowItem(
                track = tr,
                palette = palette,
                isCurrent = state.currentTrack?.id == tr.id,
                isLiked = state.isLiked(tr.id),
                onToggleLike = { controller.toggleLike(tr) },
                onClick = { controller.playFromList(album.tracks, idx) },
                onMoreClick = { onTrackMenu(tr) },
                modifier = Modifier.padding(horizontal = 10.dp),
            )
        }
    }
}
