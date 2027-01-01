package com.vortex.music.ui.screens

import com.vortex.music.ui.theme.vShape
import com.vortex.music.ui.theme.OutfitFamily
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.vortex.music.model.AppLanguage
import com.vortex.music.model.Playlist
import com.vortex.music.model.TrackItem
import com.vortex.music.player.VortexPlayerController
import com.vortex.music.player.VortexUiState
import com.vortex.music.ui.components.CoverArt
import com.vortex.music.ui.components.TrackRowItem
import com.vortex.music.ui.theme.VortexPalette

@Composable
fun LibraryScreen(
    state: VortexUiState,
    controller: VortexPlayerController,
    palette: VortexPalette,
    onTrackMenu: (TrackItem, String?) -> Unit,
    onRequestAudioPermission: () -> Unit,
    showCreateDialogExternal: Boolean,
    onDismissCreateDialogExternal: () -> Unit,
    bottomInsetPadding: Dp,
) {
    var tab by remember { mutableIntStateOf(0) } // 0=Me gusta, 1=Playlists, 2=Local, 3=Descargas
    val isEn = state.settings.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es
    var selectedPlaylistId by remember { mutableStateOf<String?>(null) }
    var showCreateLocal by remember { mutableStateOf(false) }
    var showImportDialog by remember { mutableStateOf(false) }
    var libraryQuery by remember { mutableStateOf("") }
    var librarySort by remember { mutableIntStateOf(0) } // 0=recientes, 1=título, 2=artista
    fun visible(list: List<TrackItem>): List<TrackItem> {
        val q = libraryQuery.trim()
        val found = if (q.isEmpty()) list else list.filter {
            it.title.contains(q, ignoreCase = true) || it.artist.contains(q, ignoreCase = true)
        }
        return when (librarySort) {
            1 -> found.sortedBy { it.title.lowercase() }
            2 -> found.sortedBy { it.artist.lowercase() }
            else -> found
        }
    }
    val likedShown = visible(state.likedTracks)
    val localShown = visible(state.localTracks)
    val downloadedShown = visible(state.downloadedTracks)
    val playlistsShown = state.playlists.filter { it.title.contains(libraryQuery.trim(), ignoreCase = true) }

    val selectedPlaylist = state.playlists.find { it.id == selectedPlaylistId }

    if (showImportDialog) {
        var urlDraft by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { if (!state.importing) showImportDialog = false },
            containerColor = palette.popover,
            titleContentColor = palette.ink,
            textContentColor = palette.ink2,
            title = { Text(tr("Importar desde Spotify / YouTube", "Import from Spotify / YouTube"), fontWeight = FontWeight.Bold) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(
                        tr(
                            "Pega el enlace público de una playlist, álbum o canción de Spotify (o una playlist de YouTube).",
                            "Paste a public Spotify playlist, album, or track link (or a YouTube playlist)."
                        ),
                        fontSize = 12.5.sp,
                        color = palette.ink3,
                    )
                    OutlinedTextField(
                        value = urlDraft,
                        onValueChange = { urlDraft = it },
                        placeholder = { Text("https://open.spotify.com/playlist/…") },
                        singleLine = true,
                        enabled = !state.importing,
                    )
                    if (state.importing) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            CircularProgressIndicator(
                                color = palette.accentText,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(18.dp),
                            )
                            Text(
                                state.importProgressText ?: tr("Importando…", "Importing…"),
                                color = palette.accentText,
                                fontSize = 12.5.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(
                    enabled = !state.importing && urlDraft.isNotBlank(),
                    onClick = {
                        controller.importFromUrl(urlDraft)
                        tab = 1 // Jump to Playlists tab to see imported playlist
                        showImportDialog = false
                    },
                ) {
                    Text(tr("Importar", "Import"), color = palette.accentText, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showImportDialog = false }) {
                    Text(tr("Cerrar", "Close"), color = palette.ink3)
                }
            },
        )
    }

    if (showCreateLocal || showCreateDialogExternal) {
        var name by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = {
                showCreateLocal = false
                onDismissCreateDialogExternal()
            },
            containerColor = palette.popover,
            titleContentColor = palette.ink,
            title = { Text(tr("Nueva playlist", "New playlist"), fontWeight = FontWeight.Bold) },
            text = {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    placeholder = { Text(tr("Nombre de la playlist…", "Playlist name…")) },
                    singleLine = true,
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    if (name.isNotBlank()) controller.createPlaylist(name)
                    showCreateLocal = false
                    onDismissCreateDialogExternal()
                }) {
                    Text(tr("Crear", "Create"), color = palette.accentText, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = {
                    showCreateLocal = false
                    onDismissCreateDialogExternal()
                }) {
                    Text(tr("Cancelar", "Cancel"), color = palette.ink3)
                }
            },
        )
    }

    if (selectedPlaylist != null) {
        PlaylistDetailView(
            playlist = selectedPlaylist,
            state = state,
            controller = controller,
            palette = palette,
            onBack = { selectedPlaylistId = null },
            onDelete = {
                controller.deletePlaylist(selectedPlaylist.id)
                selectedPlaylistId = null
            },
            onTrackMenu = { tr -> onTrackMenu(tr, selectedPlaylist.id) },
            bottomInsetPadding = bottomInsetPadding,
        )
        return
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 18.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(tr("Biblioteca", "Library"), color = palette.ink, fontSize = 22.sp, fontWeight = FontWeight.Bold)
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                IconButton(
                    onClick = {
                        onRequestAudioPermission()
                        controller.refreshLocalMusic()
                    },
                    modifier = Modifier.size(34.dp),
                ) {
                    Icon(Icons.Rounded.Refresh, contentDescription = "Escanear local", tint = palette.ink2, modifier = Modifier.size(20.dp))
                }
                Box(
                    modifier = Modifier
                        .clip(vShape(14.dp))
                        .background(palette.card(0.9f))
                        .border(1.dp, palette.rim, vShape(14.dp))
                        .clickable { showImportDialog = true }
                        .padding(horizontal = 10.dp, vertical = 7.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Rounded.Download, null, tint = palette.accentText, modifier = Modifier.size(15.dp))
                        Spacer(Modifier.width(4.dp))
                        Text(tr("Importar", "Import"), color = palette.ink, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
                Box(
                    modifier = Modifier
                        .clip(vShape(14.dp))
                        .background(palette.accent)
                        .clickable { showCreateLocal = true }
                        .padding(horizontal = 10.dp, vertical = 7.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Rounded.Add, null, tint = Color(0xFF0E0818), modifier = Modifier.size(15.dp))
                        Spacer(Modifier.width(3.dp))
                        Text("Playlist", color = Color(0xFF0E0818), fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }

        // Live Spotify / YouTube import progress banner
        if (state.importing) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 6.dp)
                    .clip(vShape(14.dp))
                    .background(palette.accent.copy(alpha = 0.20f))
                    .border(1.dp, palette.accent.copy(alpha = 0.45f), vShape(14.dp))
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                CircularProgressIndicator(
                    color = palette.accentText,
                    strokeWidth = 2.dp,
                    modifier = Modifier.size(16.dp),
                )
                Text(
                    text = state.importProgressText ?: tr("Importando playlist…", "Importing playlist…"),
                    color = palette.ink,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        }

        // Tabs
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 2.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            listOf(
                "${tr("Me gusta", "Liked")} (${state.likedTracks.size})",
                "Playlists (${state.playlists.size})",
                "Local (${state.localTracks.size})",
                "${tr("Descargas", "Downloads")} (${state.downloadedTracks.size})",
            ).forEachIndexed { idx, lbl ->
                val sel = tab == idx
                Box(
                    modifier = Modifier
                        .clip(vShape(14.dp))
                        .background(if (sel) palette.accent else palette.card(0.72f))
                        .clickable { tab = idx }
                        .padding(horizontal = 13.dp, vertical = 7.dp),
                ) {
                    Text(
                        lbl,
                        color = if (sel) Color(0xFF0E0818) else palette.ink2,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }

        Spacer(Modifier.height(8.dp))

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .clip(vShape(14.dp))
                    .background(palette.card(0.72f))
                    .padding(horizontal = 12.dp, vertical = 10.dp),
            ) {
                if (libraryQuery.isEmpty()) {
                    Text(tr("Buscar en tu biblioteca", "Search your library"), color = palette.ink3, fontSize = 13.sp)
                }
                BasicTextField(
                    value = libraryQuery,
                    onValueChange = { libraryQuery = it },
                    singleLine = true,
                    textStyle = TextStyle(color = palette.ink, fontSize = 13.sp, fontFamily = OutfitFamily),
                    cursorBrush = SolidColor(palette.accent),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            if (tab != 1) {
                Box(
                    modifier = Modifier
                        .clip(vShape(14.dp))
                        .background(palette.accent.copy(alpha = 0.18f))
                        .clickable { librarySort = (librarySort + 1) % 3 }
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                ) {
                    Text(
                        when (librarySort) {
                            1 -> "A-Z"
                            2 -> tr("Artista", "Artist")
                            else -> tr("Recientes", "Recent")
                        },
                        color = palette.accentText,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
        }

        Spacer(Modifier.height(8.dp))

        if (state.downloadingIds.isNotEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp)
                    .clip(vShape(14.dp))
                    .background(palette.accent.copy(alpha = 0.20f))
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                CircularProgressIndicator(color = palette.accentText, strokeWidth = 2.dp, modifier = Modifier.size(16.dp))
                Text(
                    tr("Descargando ${state.downloadingIds.size}… deja Vortex abierta", "Downloading ${state.downloadingIds.size}… keep Vortex open"),
                    color = palette.ink,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    tr("Cancelar", "Cancel"),
                    color = palette.accentText,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.clickable { controller.cancelDownloads() },
                )
            }
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = bottomInsetPadding),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            when (tab) {
                0 -> {
                    if (state.likedTracks.isEmpty()) {
                        item {
                            EmptyLibraryCard(
                                icon = Icons.Rounded.Favorite,
                                text = tr("Tus canciones con Me gusta aparecerán aquí", "Your liked songs will appear here"),
                                palette = palette,
                            )
                        }
                    } else {
                        item {
                            DownloadAllPill(tr("Descargar todas", "Download all"), palette, Modifier.padding(horizontal = 16.dp)) {
                                controller.downloadTracks(likedShown)
                            }
                        }
                        itemsIndexed(likedShown) { idx, tr ->
                            TrackRowItem(
                                track = tr,
                                palette = palette,
                                isCurrent = state.currentTrack?.id == tr.id,
                                onClick = { controller.playFromList(likedShown, idx) },
                                onMoreClick = { onTrackMenu(tr, null) },
                                modifier = Modifier.padding(horizontal = 10.dp),
                            )
                        }
                    }
                }

                1 -> {
                    if (state.playlists.isEmpty()) {
                        item {
                            EmptyLibraryCard(
                                icon = Icons.AutoMirrored.Rounded.QueueMusic,
                                text = tr("Crea tu primera playlist tocando «+ Playlist» arriba", "Create your first playlist by tapping \"+ Playlist\" above"),
                                palette = palette,
                            )
                        }
                    } else {
                        items(playlistsShown) { pl ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 14.dp)
                                    .clip(vShape(16.dp))
                                    .background(palette.card(0.72f))
                                    .border(1.dp, palette.rim, vShape(16.dp))
                                    .clickable { selectedPlaylistId = pl.id }
                                    .padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                CoverArt(
                                    url = pl.tracks.firstOrNull()?.bestCoverUrl(),
                                    palette = palette,
                                    size = 54.dp,
                                    radius = 12.dp,
                                )
                                Spacer(Modifier.width(12.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(pl.title, color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text(if (isEn) "${pl.tracks.size} songs" else "${pl.tracks.size} canciones", color = palette.ink3, fontSize = 12.sp)
                                }
                                IconButton(onClick = {
                                    if (pl.tracks.isNotEmpty()) controller.playFromList(pl.tracks, 0)
                                }) {
                                    Icon(Icons.Rounded.PlayArrow, null, tint = palette.accentText)
                                }
                            }
                        }
                    }
                }

                2 -> {
                    if (state.localTracks.isEmpty()) {
                        item {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(18.dp)
                                    .clip(vShape(18.dp))
                                    .background(palette.card(0.7f))
                                    .clickable {
                                        onRequestAudioPermission()
                                        controller.refreshLocalMusic()
                                    }
                                    .padding(22.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                            ) {
                                Icon(Icons.Rounded.Folder, null, tint = palette.accentText, modifier = Modifier.size(34.dp))
                                Spacer(Modifier.height(10.dp))
                                Text(tr("Música del teléfono", "On-device music"), color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    tr(
                                        "Toca aquí para conceder permiso de audio y cargar tus MP3 / FLAC / M4A locales.",
                                        "Tap here to grant audio permission and scan your local MP3 / FLAC / M4A files.",
                                    ),
                                    color = palette.ink3,
                                    fontSize = 12.5.sp,
                                )
                            }
                        }
                    } else {
                        itemsIndexed(localShown) { idx, tr ->
                            TrackRowItem(
                                track = tr,
                                palette = palette,
                                isCurrent = state.currentTrack?.id == tr.id,
                                onClick = { controller.playFromList(localShown, idx) },
                                onMoreClick = { onTrackMenu(tr, null) },
                                modifier = Modifier.padding(horizontal = 10.dp),
                            )
                        }
                    }
                }

                else -> {
                    if (state.downloadedTracks.isEmpty()) {
                        item {
                            EmptyLibraryCard(
                                icon = Icons.Rounded.Download,
                                text = tr(
                                    "Descarga canciones desde su menú ⋮ y escúchalas sin conexión",
                                    "Download songs from their ⋮ menu and play them offline",
                                ),
                                palette = palette,
                            )
                        }
                    } else {
                        itemsIndexed(downloadedShown) { idx, tr ->
                            TrackRowItem(
                                track = tr,
                                palette = palette,
                                isCurrent = state.currentTrack?.id == tr.id,
                                onClick = { controller.playFromList(downloadedShown, idx) },
                                onMoreClick = { onTrackMenu(tr, null) },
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
private fun DownloadAllPill(label: String, palette: VortexPalette, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Row(
        modifier = modifier
            .clip(vShape(14.dp))
            .background(palette.card(0.72f))
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Rounded.Download, null, tint = palette.accentText, modifier = Modifier.size(16.dp))
        Spacer(Modifier.width(6.dp))
        Text(label, color = palette.ink, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun PlaylistDetailView(
    playlist: Playlist,
    state: VortexUiState,
    controller: VortexPlayerController,
    palette: VortexPalette,
    onBack: () -> Unit,
    onDelete: () -> Unit,
    onTrackMenu: (TrackItem) -> Unit,
    bottomInsetPadding: Dp,
) {
    val isEn = state.settings.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomInsetPadding),
    ) {
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = tr("Volver", "Back"), tint = palette.ink)
                }
                IconButton(onClick = onDelete) {
                    Icon(Icons.Rounded.DeleteOutline, contentDescription = tr("Eliminar", "Delete"), tint = palette.ink3)
                }
            }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                CoverArt(
                    url = playlist.tracks.firstOrNull()?.bestCoverUrl(),
                    palette = palette,
                    size = 160.dp,
                    radius = 20.dp,
                )
                Spacer(Modifier.height(14.dp))
                Text(playlist.title, color = palette.ink, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                Text(if (isEn) "${playlist.tracks.size} songs" else "${playlist.tracks.size} canciones", color = palette.ink3, fontSize = 13.sp)
                Spacer(Modifier.height(14.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Row(
                        modifier = Modifier
                            .clip(vShape(22.dp))
                            .background(palette.accent)
                            .clickable(enabled = playlist.tracks.isNotEmpty()) {
                                controller.playFromList(playlist.tracks, 0)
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
                            .clip(vShape(22.dp))
                            .background(palette.raised)
                            .clickable(enabled = playlist.tracks.isNotEmpty()) {
                                controller.playShuffled(playlist.tracks)
                            }
                            .padding(horizontal = 18.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Rounded.Shuffle, null, tint = palette.ink)
                        Spacer(Modifier.width(6.dp))
                        Text(tr("Aleatorio", "Shuffle"), color = palette.ink, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                    }
                }
                if (playlist.tracks.isNotEmpty()) {
                    Spacer(Modifier.height(10.dp))
                    DownloadAllPill(tr("Descargar playlist", "Download playlist"), palette) {
                        controller.downloadTracks(playlist.tracks)
                    }
                }
                Spacer(Modifier.height(16.dp))
            }
        }
        itemsIndexed(playlist.tracks) { idx, tr ->
            TrackRowItem(
                track = tr,
                palette = palette,
                isCurrent = state.currentTrack?.id == tr.id,
                onClick = { controller.playFromList(playlist.tracks, idx) },
                onMoreClick = { onTrackMenu(tr) },
                modifier = Modifier.padding(horizontal = 10.dp),
            )
        }
    }
}

@Composable
private fun EmptyLibraryCard(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    text: String,
    palette: VortexPalette,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(20.dp)
            .clip(vShape(18.dp))
            .background(palette.card(0.65f))
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(icon, null, tint = palette.ink3, modifier = Modifier.size(34.dp))
        Spacer(Modifier.height(10.dp))
        Text(text, color = palette.ink2, fontSize = 13.5.sp)
    }
}
