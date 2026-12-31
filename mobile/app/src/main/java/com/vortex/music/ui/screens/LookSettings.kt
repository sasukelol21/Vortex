package com.vortex.music.ui.screens

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.vortex.music.model.AppLanguage
import com.vortex.music.model.AppStyle
import com.vortex.music.model.CardStyle
import com.vortex.music.model.CustomStyle
import com.vortex.music.player.VortexPlayerController
import com.vortex.music.player.VortexUiState
import com.vortex.music.ui.theme.VortexPalette
import com.vortex.music.ui.theme.vShape

private const val DISCORD_URL = "https://discord.gg/WrN2kkUgRm"

private val CUSTOM_ACCENTS = listOf(
    0xFF2FD18B, 0xFF3B9BFF, 0xFFA77BFF, 0xFFFF5FA2, 0xFFFF4D5E, 0xFFFF8A2A, 0xFFFFD400,
)
private val CUSTOM_BACKGROUNDS = listOf(
    0xFF0B1512, 0xFF0A1022, 0xFF0D0818, 0xFF1C0509, 0xFF000000, 0xFFFFF6DC, 0xFFF4F4F8,
)

@Composable
private fun LookCard(palette: VortexPalette, content: @Composable () -> Unit) {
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
private fun LookTitle(text: String, palette: VortexPalette) {
    Text(text, color = palette.ink, fontSize = 16.sp, fontWeight = FontWeight.Bold)
}

@Composable
private fun LookLabel(text: String, palette: VortexPalette) {
    Spacer(Modifier.height(12.dp))
    Text(text, color = palette.ink2, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
    Spacer(Modifier.height(6.dp))
}

@Composable
private fun LookButton(
    label: String,
    palette: VortexPalette,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    onClick: () -> Unit,
) {
    Box(
        modifier = modifier
            .clip(vShape(14.dp))
            .background(if (selected) palette.accent else palette.accent.copy(alpha = 0.18f))
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = if (selected) Color(0xFF0E0818) else palette.accentText,
            fontSize = 12.5.sp,
            fontWeight = FontWeight.Bold,
        )
    }
}

@Composable
private fun LookSlider(
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    palette: VortexPalette,
    onChange: (Float) -> Unit,
    onFinished: () -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(label, color = palette.ink, fontSize = 12.5.sp, modifier = Modifier.width(96.dp))
        Slider(
            value = value.coerceIn(range.start, range.endInclusive),
            onValueChange = onChange,
            onValueChangeFinished = onFinished,
            valueRange = range,
            modifier = Modifier.weight(1f),
            colors = SliderDefaults.colors(thumbColor = palette.accent, activeTrackColor = palette.accent),
        )
    }
}

@Composable
private fun ColorDots(colors: List<Long>, selected: Long, palette: VortexPalette, onPick: (Long) -> Unit) {
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        colors.forEach { c ->
            Box(
                modifier = Modifier
                    .size(36.dp)
                    .clip(CircleShape)
                    .background(Color(c))
                    .border(if (c == selected) 3.dp else 1.dp, if (c == selected) palette.ink else palette.ink3, CircleShape)
                    .clickable { onPick(c) },
            )
        }
    }
}

/** Style picker, custom style editor, background picture and animations. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun StyleSettingsCard(state: VortexUiState, controller: VortexPlayerController, palette: VortexPalette) {
    val cfg = state.settings
    val isEn = cfg.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es
    val pickImage = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) controller.setWallpaper(uri)
    }

    LookCard(palette) {
        LookTitle(tr("Estilo de la app", "App style"), palette)
        Spacer(Modifier.height(10.dp))
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            listOf(
                AppStyle.Classic to tr("Clásico", "Classic"),
                AppStyle.YellowGlass to tr("Amarillo cristal", "Yellow glass"),
                AppStyle.DarkRed to tr("Rojo oscuro", "Dark red"),
                AppStyle.Custom to tr("Personalizado", "Custom"),
            ).forEach { (style, label) ->
                LookButton(label, palette, selected = cfg.style == style) { controller.setStyle(style) }
            }
        }

        if (cfg.style == AppStyle.Custom) {
            val custom = cfg.custom
            LookLabel(tr("Color principal", "Accent colour"), palette)
            ColorDots(CUSTOM_ACCENTS, custom.accent, palette) { controller.setCustomStyle(custom.copy(accent = it)) }
            LookLabel(tr("Color de fondo", "Background colour"), palette)
            ColorDots(CUSTOM_BACKGROUNDS, custom.background, palette) { controller.setCustomStyle(custom.copy(background = it)) }
            LookLabel(tr("Tarjetas", "Cards"), palette)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(
                    CardStyle.Glass to tr("Cristal", "Glass"),
                    CardStyle.Solid to tr("Sólido", "Solid"),
                    CardStyle.Minimal to tr("Minimalista", "Minimal"),
                ).forEach { (cards, label) ->
                    LookButton(label, palette, selected = custom.cards == cards) {
                        controller.setCustomStyle(custom.copy(cards = cards))
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
            if (custom.cards == CardStyle.Glass) {
                LookSlider(tr("Opacidad", "Opacity"), custom.cardOpacity, 0.1f..1f, palette,
                    { controller.setCustomStyle(custom.copy(cardOpacity = it), persist = false) },
                    { controller.saveSettingsNow() })
            }
            LookSlider(tr("Esquinas", "Corners"), custom.corners, 0f..1.6f, palette,
                { controller.setCustomStyle(custom.copy(corners = it), persist = false) },
                { controller.saveSettingsNow() })
            LookSlider(tr("Texto", "Text size"), custom.textScale, 0.9f..1.15f, palette,
                { controller.setCustomStyle(custom.copy(textScale = it), persist = false) },
                { controller.saveSettingsNow() })
            LookButton(tr("Restablecer", "Reset"), palette) { controller.setCustomStyle(CustomStyle()) }
        }

        LookLabel(tr("Imagen de fondo (opcional)", "Background picture (optional)"), palette)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            LookButton(tr("Elegir imagen", "Choose picture"), palette) {
                pickImage.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
            }
            if (cfg.wallpaperPath != null) {
                LookButton(tr("Quitar", "Remove"), palette) { controller.clearWallpaper() }
            }
        }
        if (cfg.wallpaperPath != null) {
            Spacer(Modifier.height(8.dp))
            LookSlider(tr("Oscurecer", "Dim"), cfg.wallpaperDim, 0f..0.9f, palette,
                { controller.setWallpaperLook(it, cfg.wallpaperBlur, persist = false) },
                { controller.saveSettingsNow() })
            LookSlider(tr("Desenfoque", "Blur"), cfg.wallpaperBlur, 0f..30f, palette,
                { controller.setWallpaperLook(cfg.wallpaperDim, it, persist = false) },
                { controller.saveSettingsNow() })
            Text(
                tr("El desenfoque necesita Android 12 o superior.", "Blur needs Android 12 or newer."),
                color = palette.ink3,
                fontSize = 11.5.sp,
            )
        }

        Spacer(Modifier.height(10.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(tr("Animaciones e intro", "Animations and intro"), color = palette.ink, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                Text(tr("Disco giratorio, barras, latido y entrada", "Spinning disc, bars, heart and intro"), color = palette.ink3, fontSize = 12.sp)
            }
            Switch(
                checked = cfg.animationsEnabled,
                onCheckedChange = { controller.toggleAnimations() },
                colors = SwitchDefaults.colors(checkedTrackColor = palette.accent),
            )
        }
    }
}

@Composable
fun BackupSettingsCard(state: VortexUiState, controller: VortexPlayerController, palette: VortexPalette) {
    val isEn = state.settings.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri != null) controller.exportBackup(uri)
    }
    val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) controller.importBackup(uri)
    }
    LookCard(palette) {
        LookTitle(tr("Copia de seguridad", "Backup"), palette)
        Spacer(Modifier.height(4.dp))
        Text(
            tr(
                "Guarda tus perfiles, listas y favoritos en un archivo. Al recuperar se añaden como perfiles nuevos.",
                "Save your profiles, playlists and likes to a file. Restoring adds them as new profiles.",
            ),
            color = palette.ink3,
            fontSize = 12.sp,
        )
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            LookButton(tr("Guardar copia", "Save backup"), palette) { save.launch("vortex-copia.json") }
            LookButton(tr("Recuperar", "Restore"), palette) { open.launch(arrayOf("application/json", "application/octet-stream")) }
        }
    }
}

@Composable
fun SupportSettingsCard(state: VortexUiState, controller: VortexPlayerController, palette: VortexPalette) {
    val isEn = state.settings.language == AppLanguage.En
    fun tr(es: String, en: String) = if (isEn) en else es
    val context = LocalContext.current
    LookCard(palette) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                LookTitle(tr("Soporte", "Support"), palette)
                Text(tr("Ayuda y novedades en Discord", "Help and news on Discord"), color = palette.ink3, fontSize = 12.sp)
            }
            LookButton(tr("Unirme", "Join"), palette) {
                try {
                    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(DISCORD_URL)))
                } catch (_: ActivityNotFoundException) {
                    controller.showToast(DISCORD_URL)
                }
            }
        }
    }
}
