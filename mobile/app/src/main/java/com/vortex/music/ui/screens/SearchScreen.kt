package com.vortex.music.ui.screens

import com.vortex.music.ui.theme.vShape
import com.vortex.music.ui.components.SwipeToQueue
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
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.vortex.music.model.AppLanguage
import com.vortex.music.model.SearchEntity
import com.vortex.music.model.SearchEntityKind
import com.vortex.music.model.TrackItem
import com.vortex.music.player.VortexPlayerController
import com.vortex.music.player.VortexUiState
import com.vortex.music.ui.components.CoverArt
import com.vortex.music.ui.components.TrackRowItem
import com.vortex.music.ui.theme.VortexPalette

@Composable
fun SearchScreen(
    state: VortexUiState,
    controller: VortexPlayerController,
    palette: VortexPalette,
    onTrackMenu: (TrackItem) -> Unit,
    onOpenArtist: (String?, String, String?) -> Unit,
    onOpenAlbum: (String, String, String?) -> Unit,
    bottomInsetPadding: Dp,
) {
    var filterTab by remember { mutableIntStateOf(0) } // 0=Todo, 1=Canciones, 2=SoundCloud, 3=Artistas, 4=Álbumes
    // Local text state keeps Android keyboard typing at 0 ms lag (never interrupted by 400ms playback ticks!)
    var localQuery by remember { mutableStateOf(state.searchQuery) }
    LaunchedEffect(state.searchQuery) {
        if (state.searchQuery.isEmpty() && localQuery.isNotEmpty()) {
            localQuery = ""
        } else if (state.searchQuery.trim() != localQuery.trim()) {
            localQuery = state.searchQuery
        }
    }
    val isEn = state.settings.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es

    Column(modifier = Modifier.fillMaxSize()) {
        // Floating Search Input Pill
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp)
                .clip(vShape(20.dp))
                .background(palette.card(0.85f))
                .border(1.dp, palette.rim, vShape(20.dp))
                .padding(horizontal = 14.dp, vertical = 11.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Icons.Rounded.Search, contentDescription = null, tint = palette.accentText, modifier = Modifier.size(20.dp))
            Spacer(Modifier.width(10.dp))
            Box(modifier = Modifier.weight(1f)) {
                if (localQuery.isEmpty()) {
                    Text(
                        tr("Busca canciones, artistas o pega enlace…", "Search songs, artists, or paste a link…"),
                        color = palette.ink3,
                        fontSize = 14.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                BasicTextField(
                    value = localQuery,
                    onValueChange = {
                        localQuery = it
                        controller.onSearchQueryChanged(it)
                    },
                    singleLine = true,
                    textStyle = TextStyle(color = palette.ink, fontSize = 14.5.sp),
                    cursorBrush = SolidColor(palette.accent),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(onSearch = {
                        val q = localQuery.trim()
                        val top = state.searchBundle.topEntity
                        if (!state.searching && top != null && top.kind == SearchEntityKind.Artist &&
                            top.title.equals(q, ignoreCase = true)
                        ) {
                            onOpenArtist(top.id, top.title, top.coverUrl)
                        } else {
                            controller.submitSearch(localQuery)
                        }
                    }),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            if (state.searching) {
                CircularProgressIndicator(
                    color = palette.accentText,
                    strokeWidth = 2.dp,
                    modifier = Modifier.size(16.dp),
                )
                Spacer(Modifier.width(8.dp))
            }
            if (localQuery.isNotEmpty()) {
                IconButton(
                    onClick = {
                        localQuery = ""
                        controller.onSearchQueryChanged("")
                    },
                    modifier = Modifier.size(24.dp),
                ) {
                    Icon(Icons.Rounded.Close, contentDescription = "Limpiar", tint = palette.ink3, modifier = Modifier.size(18.dp))
                }
            }
        }

        // Filter chips when query active (scrollable so SoundCloud fits cleanly!)
        if (localQuery.trim().length >= 2) {
            LazyRow(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 2.dp),
                contentPadding = PaddingValues(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                val tabs = listOf(
                    tr("Todo", "All"),
                    tr("Canciones", "Songs"),
                    "SoundCloud",
                    tr("Artistas", "Artists"),
                    tr("Álbumes", "Albums"),
                )
                itemsIndexed(tabs) { idx, label ->
                    val sel = filterTab == idx
                    Box(
                        modifier = Modifier
                            .clip(vShape(14.dp))
                            .background(if (sel) palette.accent else palette.card(0.7f))
                            .clickable { filterTab = idx }
                            .padding(horizontal = 13.dp, vertical = 6.dp),
                    ) {
                        Text(
                            label,
                            color = if (sel) Color(0xFF0E0818) else palette.ink2,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
        }

        // Sleek 2dp progress bar that NEVER jumps the results list down!
        if (state.searching) {
            LinearProgressIndicator(
                color = palette.accentText,
                trackColor = Color.Transparent,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp, vertical = 2.dp)
                    .height(2.dp)
                    .clip(vShape(2.dp)),
            )
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 8.dp, bottom = bottomInsetPadding),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (localQuery.trim().length < 2) {
                if (state.recentSearches.isNotEmpty()) {
                    item {
                        Text(
                            tr("Búsquedas recientes", "Recent searches"),
                            color = palette.ink2,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(horizontal = 18.dp, vertical = 4.dp),
                        )
                    }
                    items(state.recentSearches) { recent ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { controller.submitSearch(recent) }
                                .padding(horizontal = 18.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Icons.Rounded.History, null, tint = palette.ink3, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(12.dp))
                            Text(recent, color = palette.ink, fontSize = 14.sp)
                        }
                    }
                } else {
                    item {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(36.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                tr(
                                    "Busca en YouTube Music, SoundCloud o pega un enlace de Spotify / vortex://share",
                                    "Search YouTube Music, SoundCloud, or paste a Spotify / vortex://share link",
                                ),
                                color = palette.ink3,
                                fontSize = 13.5.sp,
                            )
                        }
                    }
                }
            } else {
                val bundle = state.searchBundle

                // Top Entity card
                if (filterTab == 0 && bundle.topEntity != null) {
                    val top = bundle.topEntity
                    item {
                        EntityHeroCard(
                            entity = top,
                            topLabel = tr("Mejor resultado", "Top result"),
                            palette = palette,
                            onClick = {
                                if (top.kind == SearchEntityKind.Artist) {
                                    onOpenArtist(top.id, top.title, top.coverUrl)
                                } else {
                                    onOpenAlbum(top.id, top.title, top.coverUrl)
                                }
                            },
                        )
                    }
                }

                // SoundCloud dedicated filter tab
                if (filterTab == 2) {
                    if (bundle.soundCloudSongs.isEmpty() && !state.searching) {
                        item {
                            Box(Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                                Text(
                                    tr("No se encontraron pistas en SoundCloud", "No SoundCloud tracks found"),
                                    color = palette.ink3,
                                    fontSize = 13.5.sp,
                                )
                            }
                        }
                    } else if (bundle.soundCloudSongs.isNotEmpty()) {
                        item {
                            Text(
                                "SoundCloud",
                                color = palette.ink,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.padding(horizontal = 18.dp, vertical = 4.dp),
                            )
                        }
                        itemsIndexed(bundle.soundCloudSongs, key = { idx, s -> "sc_${idx}_${s.id}" }) { idx, song ->
                            TrackRowItem(
                                track = song,
                                palette = palette,
                                isCurrent = state.currentTrack?.id == song.id,
                                isLiked = state.isLiked(song.id),
                                onToggleLike = { controller.toggleLike(song) },
                                onClick = { controller.playFromList(bundle.soundCloudSongs, idx) },
                                onMoreClick = { onTrackMenu(song) },
                                modifier = Modifier.padding(horizontal = 10.dp),
                            )
                        }
                    }
                }

                // Artists horizontal shelf
                if ((filterTab == 0 || filterTab == 3) && bundle.artists.isNotEmpty()) {
                    item {
                        Text(
                            tr("Artistas", "Artists"),
                            color = palette.ink,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 18.dp, vertical = 4.dp),
                        )
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 18.dp),
                            horizontalArrangement = Arrangement.spacedBy(14.dp),
                        ) {
                            items(bundle.artists) { artist ->
                                Column(
                                    modifier = Modifier
                                        .width(96.dp)
                                        .clickable { onOpenArtist(artist.id, artist.title, artist.coverUrl) },
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                ) {
                                    CoverArt(
                                        url = artist.coverUrl,
                                        palette = palette,
                                        size = 86.dp,
                                        radius = 43.dp,
                                    )
                                    Spacer(Modifier.height(6.dp))
                                    Text(
                                        artist.title,
                                        color = palette.ink,
                                        fontSize = 12.5.sp,
                                        fontWeight = FontWeight.Medium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }
                    }
                }

                // Albums horizontal shelf
                if ((filterTab == 0 || filterTab == 4) && bundle.albums.isNotEmpty()) {
                    item {
                        Text(
                            tr("Álbumes", "Albums"),
                            color = palette.ink,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 18.dp, vertical = 4.dp),
                        )
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 18.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            items(bundle.albums) { album ->
                                Column(
                                    modifier = Modifier
                                        .width(124.dp)
                                        .clickable { onOpenAlbum(album.id, album.title, album.coverUrl) },
                                ) {
                                    CoverArt(url = album.coverUrl, palette = palette, size = 124.dp, radius = 14.dp)
                                    Spacer(Modifier.height(6.dp))
                                    Text(
                                        album.title,
                                        color = palette.ink,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        album.subtitle,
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

                // Songs list
                if ((filterTab == 0 || filterTab == 1) && bundle.songs.isNotEmpty()) {
                    item {
                        Text(
                            tr("Canciones", "Songs"),
                            color = palette.ink,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 18.dp, vertical = 4.dp),
                        )
                    }
                    itemsIndexed(bundle.songs, key = { idx, s -> "sr_${idx}_${s.id}" }) { idx, song ->
                        SwipeToQueue(palette = palette, label = tr("A la cola", "Queue"), onQueue = { controller.enqueue(song) }) {
                        TrackRowItem(
                            track = song,
                            palette = palette,
                            isCurrent = state.currentTrack?.id == song.id,
                            isLiked = state.isLiked(song.id),
                            onToggleLike = { controller.toggleLike(song) },
                            onClick = { controller.playFromList(bundle.songs, idx) },
                            onMoreClick = { onTrackMenu(song) },
                            modifier = Modifier.padding(horizontal = 10.dp),
                        )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun EntityHeroCard(
    entity: SearchEntity,
    topLabel: String,
    palette: VortexPalette,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp)
            .clip(vShape(18.dp))
            .background(palette.card(0.75f))
            .border(1.dp, palette.rim, vShape(18.dp))
            .clickable(onClick = onClick)
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val radius = if (entity.kind == SearchEntityKind.Artist) 32.dp else 12.dp
        CoverArt(url = entity.coverUrl, palette = palette, size = 64.dp, radius = radius)
        Spacer(Modifier.width(14.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(topLabel, color = palette.accentText, fontSize = 11.sp, fontWeight = FontWeight.Bold)
            Text(
                entity.title,
                color = palette.ink,
                fontSize = 17.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                entity.subtitle,
                color = palette.ink3,
                fontSize = 12.5.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
