package com.vortex.music.ui.screens

import com.vortex.music.ui.theme.vShape
import com.vortex.music.model.AppStyle
import androidx.compose.foundation.Image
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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import com.vortex.music.BuildConfig
import com.vortex.music.R
import com.vortex.music.model.AppLanguage
import com.vortex.music.model.ThemeMode
import com.vortex.music.model.VortexThemeId
import com.vortex.music.player.VortexPlayerController
import com.vortex.music.player.VortexUiState
import com.vortex.music.ui.theme.VortexPalette
import com.vortex.music.ui.theme.paletteFor

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(
    state: VortexUiState,
    controller: VortexPlayerController,
    palette: VortexPalette,
    bottomInsetPadding: Dp,
) {
    val cfg = state.settings
    val isEn = cfg.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es
    val minutesListened = state.stats.totalListenedMs / 60_000L
    val topArtists = state.stats.playsByArtist.entries.sortedByDescending { it.value }.take(4)

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 14.dp, bottom = bottomInsetPadding),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item {
            Text(tr("Ajustes", "Settings"), color = palette.ink, fontSize = 24.sp, fontWeight = FontWeight.Bold)
            Text(tr("Idioma, perfiles, estilos y estadísticas", "Language, profiles, styles, and stats"), color = palette.ink3, fontSize = 13.sp)
        }

        // Language card (ES / EN)
        item {
            SettingsCard(palette) {
                Text(tr("Idioma", "Language"), color = palette.ink, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(10.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    ModePill(
                        label = "Español",
                        active = cfg.language == AppLanguage.Es,
                        palette = palette,
                        modifier = Modifier.weight(1f),
                        onClick = { controller.setLanguage(AppLanguage.Es) },
                    )
                    ModePill(
                        label = "English",
                        active = cfg.language == AppLanguage.En,
                        palette = palette,
                        modifier = Modifier.weight(1f),
                        onClick = { controller.setLanguage(AppLanguage.En) },
                    )
                }
            }
        }

        // Active Profile card
        item {
            SettingsCard(palette) {
                val active = state.activeProfile
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                        Box(
                            modifier = Modifier
                                .size(42.dp)
                                .clip(CircleShape)
                                .background(Color(active?.colorHex ?: 0xFFA77BFFL)),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (!active?.avatarUrl.isNullOrBlank()) {
                                AsyncImage(
                                    model = active?.avatarUrl,
                                    contentDescription = active?.name,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier.fillMaxSize(),
                                )
                            } else {
                                Text(
                                    text = active?.name?.trim()?.firstOrNull()?.uppercase() ?: "V",
                                    color = Color(0xFF0E0818),
                                    fontSize = 18.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                )
                            }
                        }
                        Spacer(Modifier.width(12.dp))
                        Column {
                            Text(active?.name ?: tr("Perfil", "Profile"), color = palette.ink, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                            Text(
                                if (isEn) {
                                    "${state.profiles.size} saved profile${if (state.profiles.size == 1) "" else "s"}"
                                } else {
                                    "${state.profiles.size} perfil${if (state.profiles.size == 1) "" else "es"} guardado${if (state.profiles.size == 1) "" else "s"}"
                                },
                                color = palette.ink3,
                                fontSize = 12.sp,
                            )
                        }
                    }
                    Box(
                        modifier = Modifier
                            .clip(vShape(14.dp))
                            .background(palette.accent.copy(alpha = 0.22f))
                            .clickable { controller.openProfileGate() }
                            .padding(horizontal = 13.dp, vertical = 8.dp),
                    ) {
                        Text(tr("Cambiar", "Switch"), color = palette.accentText, fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
                    }
                }
                Spacer(Modifier.height(10.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(tr("Elegir perfil al abrir", "Choose profile on launch"), color = palette.ink, fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold)
                        Text(tr("Muestra el selector de perfiles al iniciar Vortex", "Shows the profile picker when opening Vortex"), color = palette.ink3, fontSize = 11.5.sp)
                    }
                    Switch(
                        checked = state.askProfileOnLaunch,
                        onCheckedChange = { controller.toggleAskProfileOnLaunch() },
                        colors = SwitchDefaults.colors(checkedTrackColor = palette.accent),
                    )
                }
            }
        }

        item { StyleSettingsCard(state, controller, palette) }

        // Theme & Dark/Light Mode card (classic style only)
        if (cfg.style == AppStyle.Classic) item {
            SettingsCard(palette) {
                Text(tr("Apariencia", "Appearance"), color = palette.ink, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(10.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    ModePill(
                        label = tr("Oscuro", "Dark"),
                        active = cfg.themeMode == ThemeMode.Dark,
                        palette = palette,
                        modifier = Modifier.weight(1f),
                        onClick = { controller.setThemeMode(ThemeMode.Dark) },
                    )
                    ModePill(
                        label = tr("Claro", "Light"),
                        active = cfg.themeMode == ThemeMode.Light,
                        palette = palette,
                        modifier = Modifier.weight(1f),
                        onClick = { controller.setThemeMode(ThemeMode.Light) },
                    )
                }

                Spacer(Modifier.height(14.dp))
                Text(tr("Colección morada (9 tonos)", "Purple collection (9 shades)"), color = palette.ink2, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.height(8.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    VortexThemeId.entries.filter { it.isPurple }.forEach { tid ->
                        ThemeChip(
                            themeId = tid,
                            language = cfg.language,
                            selected = cfg.themeId == tid,
                            mode = cfg.themeMode,
                            palette = palette,
                            onClick = { controller.setTheme(tid) },
                        )
                    }
                }

                Spacer(Modifier.height(12.dp))
                Text(tr("Otros colores", "Other colours"), color = palette.ink2, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.height(8.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    VortexThemeId.entries.filterNot { it.isPurple }.forEach { tid ->
                        ThemeChip(
                            themeId = tid,
                            language = cfg.language,
                            selected = cfg.themeId == tid,
                            mode = cfg.themeMode,
                            palette = palette,
                            onClick = { controller.setTheme(tid) },
                        )
                    }
                }

                Spacer(Modifier.height(12.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(tr("Aurora animada", "Animated aurora"), color = palette.ink, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                        Text(tr("Fondo ambiental con brillo dinámico", "Ambient glowing background"), color = palette.ink3, fontSize = 12.sp)
                    }
                    Switch(
                        checked = cfg.auroraEnabled,
                        onCheckedChange = { controller.toggleAurora() },
                        colors = SwitchDefaults.colors(checkedTrackColor = palette.accent),
                    )
                }
            }
        }

        // Listening Stats card
        item {
            SettingsCard(palette) {
                Text(tr("Tus estadísticas", "Your stats"), color = palette.ink, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(10.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    StatBox(tr("Tiempo escuchado", "Time listened"), "$minutesListened min", palette, Modifier.weight(1f))
                    StatBox(tr("Reproducciones", "Plays"), "${state.stats.totalPlays}", palette, Modifier.weight(1f))
                }
                if (topArtists.isNotEmpty()) {
                    Spacer(Modifier.height(12.dp))
                    Text(tr("Artistas más escuchados", "Top artists"), color = palette.ink2, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(6.dp))
                    topArtists.forEach { (artist, count) ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 3.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(artist, color = palette.ink, fontSize = 13.sp)
                            Text(if (isEn) "$count plays" else "$count repr.", color = palette.accentText, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                }
            }
        }

        // Storage & Cache card
        item {
            SettingsCard(palette) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(tr("Caché temporal", "Temporary cache"), color = palette.ink, fontSize = 14.5.sp, fontWeight = FontWeight.SemiBold)
                        Text(tr("Limpia enlaces de audio y letras en memoria", "Clears cached audio links and lyrics"), color = palette.ink3, fontSize = 12.sp)
                    }
                    Box(
                        modifier = Modifier
                            .clip(vShape(14.dp))
                            .background(palette.accent.copy(alpha = 0.22f))
                            .clickable { controller.clearCache() }
                            .padding(horizontal = 14.dp, vertical = 8.dp),
                    ) {
                        Text(tr("Limpiar", "Clear"), color = palette.accentText, fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }

        // Updates card (1-click auto-updater from GitHub Releases)
        item {
            SettingsCard(palette) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(tr("Actualizaciones", "Updates"), color = palette.ink, fontSize = 15.5.sp, fontWeight = FontWeight.Bold)
                        Text(
                            "Vortex Mobile v${BuildConfig.VERSION_NAME}",
                            color = palette.ink3,
                            fontSize = 12.sp,
                        )
                    }
                    Box(
                        modifier = Modifier
                            .clip(vShape(14.dp))
                            .background(palette.accent.copy(alpha = 0.22f))
                            .clickable(enabled = !state.updateChecking && !state.updateDownloading) {
                                controller.checkForUpdates(silent = false)
                            }
                            .padding(horizontal = 13.dp, vertical = 8.dp),
                    ) {
                        Text(
                            if (state.updateChecking) tr("Comprobando…", "Checking…") else tr("Buscar", "Check"),
                            color = palette.accentText,
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                }

                val avail = state.updateAvailable
                if (avail != null) {
                    Spacer(Modifier.height(10.dp))
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(vShape(14.dp))
                            .background(palette.deep.copy(alpha = 0.6f))
                            .border(1.dp, palette.accent.copy(alpha = 0.45f), vShape(14.dp))
                            .padding(12.dp),
                    ) {
                        Text(
                            tr("Nueva versión v${avail.version} disponible", "New version v${avail.version} available"),
                            color = palette.accentText,
                            fontSize = 13.5.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        if (avail.notes.isNotBlank()) {
                            Spacer(Modifier.height(4.dp))
                            Text(avail.notes, color = palette.ink2, fontSize = 11.5.sp, lineHeight = 15.sp)
                        }
                        Spacer(Modifier.height(10.dp))
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(vShape(12.dp))
                                .background(palette.accent)
                                .clickable(enabled = !state.updateDownloading) {
                                    controller.downloadAndInstallUpdate()
                                }
                                .padding(vertical = 10.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                if (state.updateDownloading) {
                                    tr("Descargando… ${state.updateProgressPct}%", "Downloading… ${state.updateProgressPct}%")
                                } else {
                                    tr("Actualizar ahora a v${avail.version}", "Update now to v${avail.version}")
                                },
                                color = Color(0xFF0E0818),
                                fontSize = 13.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                        }
                    }
                } else if (!state.updateStatusText.isNullOrBlank()) {
                    Spacer(Modifier.height(8.dp))
                    Text(state.updateStatusText, color = palette.ink2, fontSize = 12.sp)
                }
            }
        }

        item { BackupSettingsCard(state, controller, palette) }

        item { SupportSettingsCard(state, controller, palette) }

        // About card
        item {
            SettingsCard(palette) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Image(
                        painter = painterResource(id = R.drawable.vortex_logo_round),
                        contentDescription = "Vortex",
                        modifier = Modifier
                            .size(40.dp)
                            .clip(CircleShape),
                    )
                    Spacer(Modifier.width(12.dp))
                    Column {
                        Text("Vortex Mobile ${BuildConfig.VERSION_NAME}", color = palette.ink, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                        Text(tr("Creado por sasukelol21", "Created by sasukelol21"), color = palette.accentText, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    tr(
                        "Reproductor de música nativo para Android escrito en Kotlin, Jetpack Compose y Media3.",
                        "Native Android music player built with Kotlin, Jetpack Compose, and Media3."
                    ),
                    color = palette.ink3,
                    fontSize = 12.sp,
                    lineHeight = 16.sp,
                )
            }
        }
    }
}

@Composable
private fun SettingsCard(
    palette: VortexPalette,
    content: @Composable () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(vShape(20.dp))
            .background(palette.card(0.72f))
            .border(1.dp, palette.rim, vShape(20.dp))
            .padding(16.dp),
    ) {
        content()
    }
}

@Composable
private fun ModePill(
    label: String,
    active: Boolean,
    palette: VortexPalette,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Box(
        modifier = modifier
            .clip(vShape(14.dp))
            .background(if (active) palette.accent else palette.deep.copy(alpha = 0.6f))
            .clickable(onClick = onClick)
            .padding(vertical = 9.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = if (active) Color(0xFF0E0818) else palette.ink2,
            fontSize = 13.sp,
            fontWeight = FontWeight.Bold,
        )
    }
}

@Composable
private fun ThemeChip(
    themeId: VortexThemeId,
    language: AppLanguage,
    selected: Boolean,
    mode: ThemeMode,
    palette: VortexPalette,
    onClick: () -> Unit,
) {
    val preview = paletteFor(themeId, mode)
    Row(
        modifier = Modifier
            .clip(vShape(14.dp))
            .background(if (selected) palette.accent.copy(alpha = 0.25f) else palette.deep.copy(alpha = 0.55f))
            .border(
                width = if (selected) 1.5.dp else 1.dp,
                color = if (selected) palette.accentText else palette.rim,
                shape = vShape(14.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(14.dp)
                .clip(CircleShape)
                .background(preview.accent)
        )
        Spacer(Modifier.width(7.dp))
        Text(
            themeId.label(language),
            color = if (selected) palette.ink else palette.ink2,
            fontSize = 12.sp,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
        )
    }
}

@Composable
private fun StatBox(
    label: String,
    value: String,
    palette: VortexPalette,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .clip(vShape(14.dp))
            .background(palette.deep.copy(alpha = 0.55f))
            .padding(12.dp),
    ) {
        Text(label, color = palette.ink3, fontSize = 11.5.sp)
        Spacer(Modifier.height(4.dp))
        Text(value, color = palette.accentText, fontSize = 20.sp, fontWeight = FontWeight.ExtraBold)
    }
}
