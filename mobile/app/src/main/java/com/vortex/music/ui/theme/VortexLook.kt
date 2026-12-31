package com.vortex.music.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Typography
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import com.vortex.music.R

/** Corner roundness of the whole app; 1 is the normal look. */
object VortexCorners {
    var scale by mutableFloatStateOf(1f)
}

fun vShape(radius: Dp): RoundedCornerShape = RoundedCornerShape(radius * VortexCorners.scale)

/** Outfit (SIL Open Font License). Characters it lacks, such as Japanese, use the system font. */
val OutfitFamily = FontFamily(
    Font(R.font.outfit_regular, FontWeight.Normal),
    Font(R.font.outfit_medium, FontWeight.Medium),
    Font(R.font.outfit_semibold, FontWeight.SemiBold),
    Font(R.font.outfit_bold, FontWeight.Bold),
    Font(R.font.outfit_extrabold, FontWeight.ExtraBold),
)

val VortexTypography: Typography = Typography().let {
    it.copy(
        displayLarge = it.displayLarge.copy(fontFamily = OutfitFamily),
        displayMedium = it.displayMedium.copy(fontFamily = OutfitFamily),
        displaySmall = it.displaySmall.copy(fontFamily = OutfitFamily),
        headlineLarge = it.headlineLarge.copy(fontFamily = OutfitFamily),
        headlineMedium = it.headlineMedium.copy(fontFamily = OutfitFamily),
        headlineSmall = it.headlineSmall.copy(fontFamily = OutfitFamily),
        titleLarge = it.titleLarge.copy(fontFamily = OutfitFamily),
        titleMedium = it.titleMedium.copy(fontFamily = OutfitFamily),
        titleSmall = it.titleSmall.copy(fontFamily = OutfitFamily),
        bodyLarge = it.bodyLarge.copy(fontFamily = OutfitFamily),
        bodyMedium = it.bodyMedium.copy(fontFamily = OutfitFamily),
        bodySmall = it.bodySmall.copy(fontFamily = OutfitFamily),
        labelLarge = it.labelLarge.copy(fontFamily = OutfitFamily),
        labelMedium = it.labelMedium.copy(fontFamily = OutfitFamily),
        labelSmall = it.labelSmall.copy(fontFamily = OutfitFamily),
    )
}
