package com.vortex.music.ui.theme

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
)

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
    }
    val auroraB = when (id) {
        VortexThemeId.Orchid, VortexThemeId.Plum, VortexThemeId.Rose -> Color(0xFFF472B6)
        VortexThemeId.Nebula, VortexThemeId.Cobalt -> Color(0xFF38BDF8)
        VortexThemeId.Emerald, VortexThemeId.Teal, VortexThemeId.Sage -> Color(0xFF2DD4BF)
        VortexThemeId.Crimson, VortexThemeId.Coral, VortexThemeId.Sunset -> Color(0xFFF97316)
        VortexThemeId.Gold -> Color(0xFFF59E0B)
        VortexThemeId.Cyan -> Color(0xFF0EA5E9)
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
) {
    if (!enabled) {
        Box(modifier = modifier.fillMaxSize().background(palette.deep))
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

    Canvas(modifier = modifier.fillMaxSize().background(palette.deep)) {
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
