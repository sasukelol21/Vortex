package com.vortex.music.ui.screens

import androidx.compose.foundation.background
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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.PlayArrow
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
import androidx.compose.ui.text.font.FontWeight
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
    bottomInsetPadding: Dp,
) {
    val artist = state.activeArtist ?: return
    val isEn = state.settings.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomInsetPadding),
    ) {
        item {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(270.dp),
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
                                    palette.deep.copy(alpha = 0.55f),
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
                        .padding(horizontal = 20.dp, vertical = 14.dp),
                ) {
                    Text(
                        text = artist.name,
                        color = palette.ink,
                        fontSize = 28.sp,
                        fontWeight = FontWeight.ExtraBold,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (artist.monthlyListeners.isNotBlank()) {
                        Text(artist.monthlyListeners, color = palette.ink2, fontSize = 13.sp)
                    }
                    Spacer(Modifier.height(12.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Row(
                            modifier = Modifier
                                .clip(RoundedCornerShape(22.dp))
                                .background(palette.accent)
                                .clickable(enabled = artist.tracks.isNotEmpty()) {
                                    controller.playFromList(artist.tracks, 0)
                                }
                                .padding(horizontal = 18.dp, vertical = 9.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Icons.Rounded.PlayArrow, null, tint = Color(0xFF0E0818), modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(tr("Reproducir", "Play"), color = Color(0xFF0E0818), fontSize = 13.sp, fontWeight = FontWeight.Bold)
                        }
                        Row(
                            modifier = Modifier
                                .clip(RoundedCornerShape(22.dp))
                                .background(palette.raised.copy(alpha = 0.9f))
                                .clickable(enabled = artist.tracks.isNotEmpty()) {
                                    controller.playShuffled(artist.tracks)
                                }
                                .padding(horizontal = 16.dp, vertical = 9.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Icons.Rounded.Shuffle, null, tint = palette.ink, modifier = Modifier.size(17.dp))
                            Spacer(Modifier.width(6.dp))
                            Text(tr("Aleatorio", "Shuffle"), color = palette.ink, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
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

        if (artist.tracks.isNotEmpty()) {
            item {
                Text(
                    tr("Canciones populares", "Popular songs"),
                    color = palette.ink,
                    fontSize = 17.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 18.dp, vertical = 10.dp),
                )
            }
            itemsIndexed(artist.tracks) { idx, tr ->
                TrackRowItem(
                    track = tr,
                    palette = palette,
                    isCurrent = state.currentTrack?.id == tr.id,
                    onClick = { controller.playFromList(artist.tracks, idx) },
                    onMoreClick = { onTrackMenu(tr) },
                    modifier = Modifier.padding(horizontal = 10.dp),
                )
            }
        }

        if (artist.albums.isNotEmpty()) {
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
                    items(artist.albums) { rel ->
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
                )
                if (album.subtitle.isNotBlank()) {
                    Text(album.subtitle, color = palette.ink3, fontSize = 13.sp)
                }
                Spacer(Modifier.height(14.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(22.dp))
                            .background(palette.accent)
                            .clickable(enabled = album.tracks.isNotEmpty()) {
                                controller.playFromList(album.tracks, 0)
                            }
                            .padding(horizontal = 20.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Rounded.PlayArrow, null, tint = Color(0xFF0E0818))
                        Spacer(Modifier.width(4.dp))
                        Text(tr("Reproducir", "Play"), color = Color(0xFF0E0818), fontWeight = FontWeight.Bold, fontSize = 13.5.sp)
                    }
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(22.dp))
                            .background(palette.raised)
                            .clickable(enabled = album.tracks.isNotEmpty()) {
                                controller.playShuffled(album.tracks)
                            }
                            .padding(horizontal = 18.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Rounded.Shuffle, null, tint = palette.ink)
                        Spacer(Modifier.width(6.dp))
                        Text(tr("Aleatorio", "Shuffle"), color = palette.ink, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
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

        itemsIndexed(album.tracks) { idx, tr ->
            TrackRowItem(
                track = tr,
                palette = palette,
                isCurrent = state.currentTrack?.id == tr.id,
                onClick = { controller.playFromList(album.tracks, idx) },
                onMoreClick = { onTrackMenu(tr) },
                modifier = Modifier.padding(horizontal = 10.dp),
            )
        }
    }
}
