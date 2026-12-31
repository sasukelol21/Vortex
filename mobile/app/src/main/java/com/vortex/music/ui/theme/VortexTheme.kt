package com.vortex.music.ui.theme

import java.io.File
import coil.compose.AsyncImage
import androidx.compose.ui.unit.dp
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.draw.blur
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.SolidColor
import com.vortex.music.model.CustomStyle
import com.vortex.music.model.CardStyle
import com.vortex.music.model.AppStyle
import com.vortex.music.model.AppSettings
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import com.vortex.music.model.ThemeMode
import com.vortex.music.model.VortexThemeId
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

data class VortexPalette(
    val deep: Color,
    val field: Color,
    val raised: Color,
    val popover: Color,
    val ink: Color,
    val ink2: Color,
    val ink3: Color,
    val accent: Color,
    val auroraA: Color,
    val auroraB: Color,
    val rim: Color,
    /** Accent for text and icons; darker than [accent] on light looks so it stays readable. */
    val accentText: Color = accent,
    val isLight: Boolean = false,
    val gradient: List<Color> = emptyList(),
    val cardOpacity: Float = 1f,
) {
    /** Card background at the given strength, adjusted by the look's card opacity. */
    fun card(strength: Float): Color = raised.copy(alpha = (strength * cardOpacity).coerceIn(0f, 1f))
}

fun paletteFor(settings: AppSettings): VortexPalette = when (settings.style) {
    AppStyle.Classic -> paletteFor(settings.themeId, settings.themeMode)
    AppStyle.YellowGlass -> VortexPalette(
        deep = Color(0xFFFFF4BF),
        field = Color(0xFFFFF4BF),
        raised = Color(0xFFFFFFFF),
        popover = Color(0xEBFFFDF0),
        ink = Color(0xFF1D1A08),
        ink2 = Color(0xFF474222),
        ink3 = Color(0xFF635D38),
        accent = Color(0xFFFFD400),
        auroraA = Color(0x66FFFFFF),
        auroraB = Color(0x4DFFC400),
        rim = Color(0xF2FFFFFF),
        accentText = Color(0xFF7A5A00),
        isLight = true,
        gradient = listOf(Color(0xFFFFE766), Color(0xFFFFF8CF), Color(0xFFFFFDF0), Color(0xFFFFDD33)),
    )
    AppStyle.DarkRed -> VortexPalette(
        deep = Color(0xFF1A0408),
        field = Color(0xFF1A0408),
        raised = Color(0xFF4A0C15),
        popover = Color(0xF5300810),
        ink = Color(0xFFFFF1F1),
        ink2 = Color(0xFFE3BCC0),
        ink3 = Color(0xFFC79298),
        accent = Color(0xFFFF3B4E),
        auroraA = Color(0x52C3101F),
        auroraB = Color(0x3D8A1F3D),
        rim = Color(0x47FF6E78),
        accentText = Color(0xFFFF6B7A),
        gradient = listOf(Color(0xFF3A070E), Color(0xFF24060B), Color(0xFF120306)),
    )
    AppStyle.Custom -> customPalette(settings.custom)
}

private fun customPalette(c: CustomStyle): VortexPalette {
    val bg = Color(c.background).copy(alpha = 1f)
    val accent = Color(c.accent).copy(alpha = 1f)
    val light = bg.luminance() > 0.4f
    val raised = lerp(bg, Color.White, if (light) 0.85f else 0.16f)
    val opacity = when (c.cards) {
        CardStyle.Glass -> c.cardOpacity.coerceIn(0.1f, 1f)
        CardStyle.Solid -> 2f
        CardStyle.Minimal -> 0f
    }
    return VortexPalette(
        deep = bg,
        field = bg,
        raised = raised,
        popover = raised.copy(alpha = 0.96f),
        ink = if (light) Color(0xFF16141F) else Color(0xFFF5F2FF),
        ink2 = if (light) Color(0xFF3F3B4F) else Color(0xFFC9C4D9),
        ink3 = if (light) Color(0xFF66617A) else Color(0xFF9590A8),
        accent = accent,
        auroraA = accent.copy(alpha = 0.24f),
        auroraB = accent.copy(alpha = 0.14f),
        rim = if (c.cards == CardStyle.Minimal) Color.Transparent else if (light) Color(0x1F000000) else Color(0x22FFFFFF),
        accentText = if (light) lerp(accent, Color.Black, 0.45f) else accent,
        isLight = light,
        cardOpacity = opacity,
    )
}

fun paletteFor(id: VortexThemeId, mode: ThemeMode): VortexPalette {
    val isLight = mode == ThemeMode.Light
    val accent = when (id) {
        VortexThemeId.Violet -> Color(0xFFA77BFF)
        VortexThemeId.Velvet -> Color(0xFFB388FF)
        VortexThemeId.Lavender -> Color(0xFFC4B5FD)
        VortexThemeId.Orchid -> Color(0xFFE879F9)
        VortexThemeId.Plum -> Color(0xFFD946EF)
        VortexThemeId.Nebula -> Color(0xFF818CF8)
        VortexThemeId.Lilac -> Color(0xFFD8B4FE)
        VortexThemeId.Amethyst -> Color(0xFF9333EA)
        VortexThemeId.Obsidian -> Color(0xFFC084FC)
        VortexThemeId.Slate -> Color(0xFF94A3B8)
        VortexThemeId.Emerald -> Color(0xFF2EE59D)
        VortexThemeId.Crimson -> Color(0xFFFF4D67)
        VortexThemeId.Rose -> Color(0xFFFF5CA8)
        VortexThemeId.Coral -> Color(0xFFFF7B6B)
        VortexThemeId.Sunset -> Color(0xFFFF8C42)
        VortexThemeId.Gold -> Color(0xFFFFD24C)
        VortexThemeId.Sage -> Color(0xFF84D6CF)
        VortexThemeId.Teal -> Color(0xFF2DD4BF)
        VortexThemeId.Cyan -> Color(0xFF38E8FF)
        VortexThemeId.Cobalt -> Color(0xFF5C9EFF)
        VortexThemeId.Boreal -> Color(0xFF5EEAD4)
        VortexThemeId.Midnight -> Color(0xFF7AA2FF)
        VortexThemeId.Cherry -> Color(0xFFFF6B8B)
        VortexThemeId.Mint -> Color(0xFF86EFAC)
        VortexThemeId.Sand -> Color(0xFFE9C28A)
        VortexThemeId.PureBlack -> if (isLight) Color(0xFF6B7280) else Color(0xFFE5E7EB)
    }
    val auroraB = when (id) {
        VortexThemeId.Orchid, VortexThemeId.Plum, VortexThemeId.Rose -> Color(0xFFF472B6)
        VortexThemeId.Nebula, VortexThemeId.Cobalt -> Color(0xFF38BDF8)
        VortexThemeId.Emerald, VortexThemeId.Teal, VortexThemeId.Sage -> Color(0xFF2DD4BF)
        VortexThemeId.Crimson, VortexThemeId.Coral, VortexThemeId.Sunset -> Color(0xFFF97316)
        VortexThemeId.Gold -> Color(0xFFF59E0B)
        VortexThemeId.Cyan -> Color(0xFF0EA5E9)
        VortexThemeId.PureBlack -> Color(0xFF6B7280)
        else -> Color(0xFF6366F1)
    }

    if (isLight) {
        return VortexPalette(
            deep = Color(0xFFF5F3FA),
            field = Color(0xFFEEEAF7),
            raised = Color(0xFFFFFFFF),
            popover = Color(0xFFFAF8FF),
            ink = Color(0xFF140E24),
            ink2 = Color(0xFF4B4166),
            ink3 = Color(0xFF7B7096),
            accent = accent,
            auroraA = accent.copy(alpha = 0.22f),
            auroraB = auroraB.copy(alpha = 0.16f),
            rim = Color(0x1F140E24),
            accentText = lerp(accent, Color.Black, 0.4f),
            isLight = true,
        )
    }

    val deep = when (id) {
        VortexThemeId.Obsidian -> Color(0xFF07050C)
        VortexThemeId.Velvet -> Color(0xFF11091F)
        VortexThemeId.Plum -> Color(0xFF140818)
        VortexThemeId.Nebula -> Color(0xFF0A0D1E)
        VortexThemeId.Slate -> Color(0xFF0B0E14)
        VortexThemeId.Emerald -> Color(0xFF071411)
        VortexThemeId.Crimson -> Color(0xFF16080D)
        VortexThemeId.Rose -> Color(0xFF1B0612)
        VortexThemeId.Coral -> Color(0xFF1D0A08)
        VortexThemeId.Sunset -> Color(0xFF1C0B04)
        VortexThemeId.Gold -> Color(0xFF151002)
        VortexThemeId.Sage -> Color(0xFF0F1717)
        VortexThemeId.Teal -> Color(0xFF02161A)
        VortexThemeId.Cyan -> Color(0xFF02101C)
        VortexThemeId.Cobalt -> Color(0xFF040D21)
        VortexThemeId.Boreal -> Color(0xFF05161A)
        VortexThemeId.Midnight -> Color(0xFF070B18)
        VortexThemeId.Cherry -> Color(0xFF18070E)
        VortexThemeId.Mint -> Color(0xFF07150E)
        VortexThemeId.Sand -> Color(0xFF17120B)
        VortexThemeId.PureBlack -> Color(0xFF000000)
        else -> Color(0xFF0D0818)
    }
    val raised = when (id) {
        VortexThemeId.Obsidian -> Color(0xFF141020)
        VortexThemeId.Slate -> Color(0xFF161B26)
        VortexThemeId.Emerald -> Color(0xFF10241E)
        VortexThemeId.Crimson -> Color(0xFF241017)
        VortexThemeId.Rose -> Color(0xFF321124)
        VortexThemeId.Coral -> Color(0xFF341613)
        VortexThemeId.Sunset -> Color(0xFF34180C)
        VortexThemeId.Gold -> Color(0xFF2A2108)
        VortexThemeId.Sage -> Color(0xFF1E2B2B)
        VortexThemeId.Teal -> Color(0xFF0A2B31)
        VortexThemeId.Cyan -> Color(0xFF0B2336)
        VortexThemeId.Cobalt -> Color(0xFF102042)
        VortexThemeId.Boreal -> Color(0xFF0E2A2E)
        VortexThemeId.Midnight -> Color(0xFF111A33)
        VortexThemeId.Cherry -> Color(0xFF2D0F1B)
        VortexThemeId.Mint -> Color(0xFF10281B)
        VortexThemeId.Sand -> Color(0xFF2A2115)
        VortexThemeId.PureBlack -> Color(0xFF111113)
        else -> Color(0xFF19112B)
    }

    return VortexPalette(
        deep = deep,
        field = deep,
        raised = raised,
        popover = Color(
            red = (raised.red * 0.92f).coerceIn(0f, 1f),
            green = (raised.green * 0.92f).coerceIn(0f, 1f),
            blue = (raised.blue * 0.92f).coerceIn(0f, 1f),
            alpha = 0.96f,
        ),
        ink = Color(0xFFF5F2FF),
        ink2 = Color(0xFFC2B8D9),
        ink3 = Color(0xFF887CA6),
        accent = accent,
        auroraA = accent.copy(alpha = 0.28f),
        auroraB = auroraB.copy(alpha = 0.20f),
        rim = Color(0x22FFFFFF),
    )
}

@Composable
fun AuroraBackdrop(
    palette: VortexPalette,
    enabled: Boolean,
    modifier: Modifier = Modifier,
    wallpaperPath: String? = null,
    wallpaperDim: Float = 0.55f,
    wallpaperBlur: Float = 0f,
) {
    val base: Brush = if (palette.gradient.isEmpty()) SolidColor(palette.deep) else Brush.verticalGradient(palette.gradient)
    if (wallpaperPath != null) {
        Box(modifier = modifier.fillMaxSize().background(base)) {
            AsyncImage(
                model = File(wallpaperPath),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                // Blur needs Android 12; older phones show the picture sharp.
                modifier = Modifier.fillMaxSize().blur(wallpaperBlur.dp),
            )
            Box(Modifier.fillMaxSize().background(palette.deep.copy(alpha = wallpaperDim)))
        }
        return
    }
    if (!enabled) {
        Box(modifier = modifier.fillMaxSize().background(base))
        return
    }
    val transition = rememberInfiniteTransition(label = "vortex_aurora")
    val phase by transition.animateFloat(
        initialValue = 0f,
        targetValue = (2.0 * PI).toFloat(),
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 18_000, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "aurora_phase",
    )

    Canvas(modifier = modifier.fillMaxSize().background(base)) {
        val w = size.width
        val h = size.height
        val c1 = Offset(
            x = w * (0.25f + 0.16f * cos(phase)),
            y = h * (0.18f + 0.10f * sin(phase * 0.7f)),
        )
        val c2 = Offset(
            x = w * (0.78f + 0.14f * sin(phase)),
            y = h * (0.48f + 0.12f * cos(phase * 0.8f)),
        )
        val c3 = Offset(
            x = w * (0.45f + 0.15f * cos(phase + 1.8f)),
            y = h * (0.82f + 0.08f * sin(phase + 0.9f)),
        )
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(palette.auroraA, Color.Transparent),
                center = c1,
                radius = w * 0.95f,
            ),
            radius = w * 0.95f,
            center = c1,
        )
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(palette.auroraB, Color.Transparent),
                center = c2,
                radius = w * 0.85f,
            ),
            radius = w * 0.85f,
            center = c2,
        )
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(palette.auroraA.copy(alpha = palette.auroraA.alpha * 0.65f), Color.Transparent),
                center = c3,
                radius = w * 0.75f,
            ),
            radius = w * 0.75f,
            center = c3,
        )
    }
}
