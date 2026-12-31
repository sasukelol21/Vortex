package com.vortex.music.ui.screens

import com.vortex.music.ui.theme.vShape
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.scaleIn
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import com.vortex.music.model.AppLanguage
import com.vortex.music.model.SearchEntity
import com.vortex.music.model.UserProfile
import com.vortex.music.ui.theme.AuroraBackdrop
import com.vortex.music.ui.theme.VortexPalette
import kotlinx.coroutines.launch

val PROFILE_COLORS = listOf(
    0xFFA77BFFL,
    0xFF818CF8L,
    0xFFE879F9L,
    0xFF34D399L,
    0xFF38BDF8L,
    0xFFFB7185L,
    0xFFFBBF24L,
    0xFFC084FCL,
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ProfilePickerScreen(
    profiles: List<UserProfile>,
    activeProfileId: String?,
    language: AppLanguage,
    previewCovers: List<String>,
    palette: VortexPalette,
    auroraEnabled: Boolean,
    wallpaperPath: String? = null,
    wallpaperDim: Float = 0.55f,
    wallpaperBlur: Float = 0f,
    onSelectLanguage: (AppLanguage) -> Unit,
    onSelectProfile: (String) -> Unit,
    onCreateProfile: (name: String, colorHex: Long, avatarUrl: String?, avatarArtist: String?) -> Unit,
    onUpdateProfile: (id: String, name: String, colorHex: Long, avatarUrl: String?, avatarArtist: String?) -> Unit,
    onSearchArtists: suspend (String) -> List<SearchEntity>,
    onDeleteProfile: (String) -> Unit,
) {
    val isEn = language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es
    var manageMode by remember { mutableStateOf(false) }
    var showCreate by remember { mutableStateOf(false) }
    var editingProfile by remember { mutableStateOf<UserProfile?>(null) }
    var deletingProfile by remember { mutableStateOf<UserProfile?>(null) }
    var visible by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { visible = true }

    deletingProfile?.let { target ->
        AlertDialog(
            onDismissRequest = { deletingProfile = null },
            containerColor = palette.popover,
            titleContentColor = palette.ink,
            textContentColor = palette.ink,
            title = { Text(tr("¿Eliminar «${target.name}»?", "Delete \"${target.name}\"?")) },
            text = {
                Text(
                    tr(
                        "Se borrarán sus listas, favoritos e historial. No se puede deshacer.",
                        "Its playlists, favorites and history will be erased. This cannot be undone.",
                    )
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    deletingProfile = null
                    onDeleteProfile(target.id)
                }) { Text(tr("Eliminar", "Delete"), color = Color(0xFFE11D48)) }
            },
            dismissButton = {
                TextButton(onClick = { deletingProfile = null }) {
                    Text(tr("Cancelar", "Cancel"), color = palette.ink)
                }
            },
        )
    }

    val modalOpen = showCreate || editingProfile != null
    if (modalOpen) {
        val editTarget = editingProfile
        val scope = rememberCoroutineScope()
        var nameDraft by remember(editTarget?.id) { mutableStateOf(editTarget?.name ?: "") }
        var pickedColor by remember(editTarget?.id) {
            mutableLongStateOf(editTarget?.colorHex ?: PROFILE_COLORS[profiles.size % PROFILE_COLORS.size])
        }
        var avatarUrl by remember(editTarget?.id) { mutableStateOf(editTarget?.avatarUrl) }
        var avatarArtist by remember(editTarget?.id) { mutableStateOf(editTarget?.avatarArtist) }
        var artistQuery by remember(editTarget?.id) { mutableStateOf("") }
        var artistHits by remember(editTarget?.id) { mutableStateOf<List<SearchEntity>>(emptyList()) }
        var searchingArtists by remember(editTarget?.id) { mutableStateOf(false) }

        fun runArtistSearch() {
            val q = artistQuery.trim()
            if (q.length < 2) return
            scope.launch {
                searchingArtists = true
                artistHits = onSearchArtists(q)
                searchingArtists = false
            }
        }

        AlertDialog(
            onDismissRequest = {
                showCreate = false
                editingProfile = null
            },
            containerColor = palette.popover,
            titleContentColor = palette.ink,
            textContentColor = palette.ink2,
            title = {
                Text(
                    if (editTarget != null) tr("Editar perfil", "Edit profile") else tr("Nuevo perfil", "New profile"),
                    fontWeight = FontWeight.Bold,
                )
            },
            text = {
                Column(
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                    modifier = Modifier.verticalScroll(rememberScrollState()),
                ) {
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        val c = Color(pickedColor)
                        Box(
                            modifier = Modifier
                                .size(82.dp)
                                .clip(vShape(24.dp))
                                .background(Brush.linearGradient(listOf(c, c.copy(alpha = 0.55f)))),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (!avatarUrl.isNullOrBlank()) {
                                AsyncImage(
                                    model = avatarUrl,
                                    contentDescription = avatarArtist,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier.fillMaxSize(),
                                )
                            } else {
                                Text(
                                    text = nameDraft.trim().firstOrNull()?.uppercase() ?: "V",
                                    color = Color(0xFF0E0818),
                                    fontSize = 32.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                )
                            }
                        }
                        if (!avatarUrl.isNullOrBlank()) {
                            Spacer(Modifier.height(6.dp))
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                avatarArtist?.let {
                                    Text(it, color = palette.accentText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                                }
                                Text(
                                    text = tr("Quitar foto", "Remove photo"),
                                    color = palette.ink3,
                                    fontSize = 11.5.sp,
                                    modifier = Modifier
                                        .clip(vShape(8.dp))
                                        .background(palette.raised)
                                        .clickable {
                                            avatarUrl = null
                                            avatarArtist = null
                                        }
                                        .padding(horizontal = 8.dp, vertical = 3.dp),
                                )
                            }
                        }
                    }

                    OutlinedTextField(
                        value = nameDraft,
                        onValueChange = { if (it.length <= 24) nameDraft = it },
                        placeholder = { Text(tr("Nombre del perfil…", "Profile name…")) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )

                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        PROFILE_COLORS.forEach { hex ->
                            val sel = pickedColor == hex && avatarUrl.isNullOrBlank()
                            Box(
                                modifier = Modifier
                                    .size(28.dp)
                                    .clip(CircleShape)
                                    .background(Color(hex))
                                    .border(
                                        width = if (sel) 2.5.dp else 0.dp,
                                        color = if (sel) Color.White else Color.Transparent,
                                        shape = CircleShape,
                                    )
                                    .clickable { pickedColor = hex }
                            )
                        }
                    }

                    Text(
                        text = tr("Foto de cantante (opcional)", "Artist photo (optional)"),
                        color = palette.ink3,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        OutlinedTextField(
                            value = artistQuery,
                            onValueChange = { if (it.length <= 40) artistQuery = it },
                            placeholder = { Text(tr("Ej. Ado, The Weeknd…", "e.g. Ado, The Weeknd…"), fontSize = 13.sp) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                            keyboardActions = KeyboardActions(onSearch = { runArtistSearch() }),
                            modifier = Modifier.weight(1f),
                        )
                        IconButton(
                            onClick = { runArtistSearch() },
                            modifier = Modifier
                                .size(44.dp)
                                .clip(vShape(12.dp))
                                .background(palette.accent.copy(alpha = 0.22f)),
                        ) {
                            if (searchingArtists) {
                                CircularProgressIndicator(
                                    color = palette.accentText,
                                    strokeWidth = 2.dp,
                                    modifier = Modifier.size(18.dp),
                                )
                            } else {
                                Icon(Icons.Rounded.Search, contentDescription = null, tint = palette.accentText)
                            }
                        }
                    }

                    if (artistHits.isNotEmpty()) {
                        LazyRow(
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            contentPadding = PaddingValues(vertical = 2.dp),
                        ) {
                            items(artistHits) { hit ->
                                val picked = avatarUrl == hit.coverUrl
                                Column(
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    modifier = Modifier
                                        .width(62.dp)
                                        .clip(vShape(12.dp))
                                        .background(if (picked) palette.accent.copy(alpha = 0.22f) else Color.Transparent)
                                        .clickable {
                                            avatarUrl = hit.coverUrl
                                            avatarArtist = hit.title
                                        }
                                        .padding(4.dp),
                                ) {
                                    AsyncImage(
                                        model = hit.coverUrl,
                                        contentDescription = hit.title,
                                        contentScale = ContentScale.Crop,
                                        modifier = Modifier
                                            .size(48.dp)
                                            .clip(CircleShape)
                                            .border(
                                                width = if (picked) 2.dp else 0.dp,
                                                color = if (picked) palette.accentText else Color.Transparent,
                                                shape = CircleShape,
                                            ),
                                    )
                                    Spacer(Modifier.height(3.dp))
                                    Text(
                                        text = hit.title,
                                        color = if (picked) palette.accentText else palette.ink2,
                                        fontSize = 10.5.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(
                    enabled = nameDraft.trim().isNotEmpty(),
                    onClick = {
                        if (editTarget != null) {
                            onUpdateProfile(editTarget.id, nameDraft.trim(), pickedColor, avatarUrl, avatarArtist)
                        } else {
                            onCreateProfile(nameDraft.trim(), pickedColor, avatarUrl, avatarArtist)
                        }
                        showCreate = false
                        editingProfile = null
                    },
                ) {
                    Text(
                        if (editTarget != null) tr("Guardar", "Save") else tr("Crear y entrar", "Create & enter"),
                        color = palette.accentText,
                        fontWeight = FontWeight.Bold,
                    )
                }
            },
            dismissButton = {
                TextButton(onClick = {
                    showCreate = false
                    editingProfile = null
                }) {
                    Text(tr("Cancelar", "Cancel"), color = palette.ink3)
                }
            },
        )
    }

    Box(modifier = Modifier.fillMaxSize()) {
        AuroraBackdrop(palette, auroraEnabled, wallpaperPath = wallpaperPath, wallpaperDim = wallpaperDim, wallpaperBlur = wallpaperBlur)

        // Top-right ES | EN language switcher pill
        Row(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .statusBarsPadding()
                .padding(top = 12.dp, end = 16.dp)
                .clip(vShape(14.dp))
                .background(palette.card(0.78f))
                .border(1.dp, palette.rim, vShape(14.dp))
                .padding(3.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            listOf(AppLanguage.Es to "ES", AppLanguage.En to "EN").forEach { (l, code) ->
                val sel = language == l
                Box(
                    modifier = Modifier
                        .clip(vShape(10.dp))
                        .background(if (sel) palette.accent else Color.Transparent)
                        .clickable { onSelectLanguage(l) }
                        .padding(horizontal = 11.dp, vertical = 5.dp),
                ) {
                    Text(
                        text = code,
                        color = if (sel) Color(0xFF0E0818) else palette.ink2,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
        }

        AnimatedVisibility(
            visible = visible,
            enter = fadeIn(tween(340)) + scaleIn(tween(340), initialScale = 0.94f),
            modifier = Modifier.fillMaxSize(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 24.dp, vertical = 28.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Text(
                    text = tr("¿Quién está escuchando?", "Who's listening?"),
                    color = palette.ink,
                    fontSize = 27.sp,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    text = if (profiles.isEmpty()) {
                        tr("Crea tu primer perfil para empezar a escuchar", "Create your first profile to start listening")
                    } else if (manageMode) {
                        tr("Toca un perfil para editar su nombre o foto de cantante", "Tap a profile to edit its name or artist photo")
                    } else {
                        tr("Elige un perfil para escuchar música", "Choose a profile to listen to music")
                    },
                    color = palette.ink3,
                    fontSize = 13.5.sp,
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.height(34.dp))

                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(22.dp, Alignment.CenterHorizontally),
                    verticalArrangement = Arrangement.spacedBy(24.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    profiles.forEach { profile ->
                        val isActive = profile.id == activeProfileId
                        val tint = Color(profile.colorHex)
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            modifier = Modifier
                                .width(132.dp)
                                .clip(vShape(22.dp))
                                .clickable {
                                    if (manageMode) {
                                        editingProfile = profile
                                    } else {
                                        onSelectProfile(profile.id)
                                    }
                                }
                                .padding(vertical = 4.dp),
                        ) {
                            Box(modifier = Modifier.size(124.dp)) {
                                ProfileQuadAvatar(
                                    tint = tint,
                                    initial = profile.name.trim().firstOrNull()?.uppercase() ?: "V",
                                    avatarUrl = profile.avatarUrl,
                                    covers = if (isActive && profile.avatarUrl.isNullOrBlank()) previewCovers else emptyList(),
                                    palette = palette,
                                    isActive = isActive,
                                )
                                if (manageMode) {
                                    Box(
                                        modifier = Modifier
                                            .align(Alignment.TopStart)
                                            .padding(6.dp)
                                            .size(28.dp)
                                            .clip(CircleShape)
                                            .background(palette.accent)
                                            .clickable { editingProfile = profile },
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(Icons.Rounded.Edit, tr("Editar", "Edit"), tint = Color(0xFF0E0818), modifier = Modifier.size(15.dp))
                                    }
                                    Box(
                                        modifier = Modifier
                                            .align(Alignment.TopEnd)
                                            .padding(6.dp)
                                            .size(28.dp)
                                            .clip(CircleShape)
                                            .background(Color(0xFFE11D48))
                                            .clickable { deletingProfile = profile },
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(Icons.Rounded.Close, tr("Eliminar", "Delete"), tint = Color.White, modifier = Modifier.size(16.dp))
                                    }
                                }
                            }
                            Spacer(Modifier.height(10.dp))
                            Text(
                                text = profile.name,
                                color = palette.ink,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                textAlign = TextAlign.Center,
                            )
                            Text(
                                text = if (isActive) tr("Escuchando ahora", "Listening now") else tr("Listo para escuchar", "Ready to listen"),
                                color = palette.ink3,
                                fontSize = 11.5.sp,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }

                    // "+ Nuevo perfil" frosted glass tile
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier = Modifier
                            .width(132.dp)
                            .clip(vShape(22.dp))
                            .clickable { showCreate = true }
                            .padding(vertical = 4.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(124.dp)
                                .clip(vShape(24.dp))
                                .background(palette.ink.copy(alpha = 0.14f))
                                .border(1.dp, palette.ink.copy(alpha = 0.14f), vShape(24.dp)),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Add,
                                contentDescription = tr("Nuevo perfil", "New profile"),
                                tint = palette.ink.copy(alpha = 0.85f),
                                modifier = Modifier.size(32.dp),
                            )
                        }
                        Spacer(Modifier.height(10.dp))
                        Text(
                            text = tr("Nuevo perfil", "New profile"),
                            color = palette.ink,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.SemiBold,
                            textAlign = TextAlign.Center,
                        )
                        Text(
                            text = tr("Empieza con algunas favoritas", "Start with a few favorites"),
                            color = palette.ink3,
                            fontSize = 11.5.sp,
                            textAlign = TextAlign.Center,
                        )
                    }
                }

                if (profiles.isNotEmpty()) {
                    Spacer(Modifier.height(34.dp))
                    Box(
                        modifier = Modifier
                            .clip(vShape(14.dp))
                            .background(palette.card(0.78f))
                            .border(1.dp, palette.rim, vShape(14.dp))
                            .clickable { manageMode = !manageMode }
                            .padding(horizontal = 18.dp, vertical = 9.dp),
                    ) {
                        Text(
                            text = if (manageMode) tr("Listo", "Done") else tr("Gestionar perfiles", "Manage profiles"),
                            color = palette.ink2,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ProfileQuadAvatar(
    tint: Color,
    initial: String,
    avatarUrl: String?,
    covers: List<String>,
    palette: VortexPalette,
    isActive: Boolean,
) {
    Box(
        modifier = Modifier
            .size(124.dp)
            .clip(vShape(24.dp))
            .background(palette.card(0.5f))
            .border(1.dp, Color.White.copy(alpha = if (isActive) 0.24f else 0.14f), vShape(24.dp)),
        contentAlignment = Alignment.Center,
    ) {
        if (!avatarUrl.isNullOrBlank()) {
            AsyncImage(
                model = avatarUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Column(Modifier.fillMaxSize()) {
                Row(Modifier.weight(1f).fillMaxWidth()) {
                    QuadCell(covers.getOrNull(0), tint.copy(alpha = 0.30f), Modifier.weight(1f).fillMaxHeight())
                    Box(Modifier.width(1.dp).fillMaxHeight().background(Color.Black.copy(alpha = 0.22f)))
                    QuadCell(covers.getOrNull(1), tint.copy(alpha = 0.22f), Modifier.weight(1f).fillMaxHeight())
                }
                Box(Modifier.height(1.dp).fillMaxWidth().background(Color.Black.copy(alpha = 0.22f)))
                Row(Modifier.weight(1f).fillMaxWidth()) {
                    QuadCell(covers.getOrNull(2), tint.copy(alpha = 0.22f), Modifier.weight(1f).fillMaxHeight())
                    Box(Modifier.width(1.dp).fillMaxHeight().background(Color.Black.copy(alpha = 0.22f)))
                    QuadCell(covers.getOrNull(3), tint.copy(alpha = 0.30f), Modifier.weight(1f).fillMaxHeight())
                }
            }
            if (covers.isEmpty()) {
                Text(
                    text = initial,
                    color = palette.ink.copy(alpha = 0.9f),
                    fontSize = 36.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
        }
    }
}

@Composable
private fun QuadCell(url: String?, fallback: Color, modifier: Modifier) {
    Box(modifier = modifier.background(fallback)) {
        if (!url.isNullOrBlank()) {
            AsyncImage(
                model = url,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}
