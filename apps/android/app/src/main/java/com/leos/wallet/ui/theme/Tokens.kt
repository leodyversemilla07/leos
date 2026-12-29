package com.leos.wallet.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

internal object LeosSpace {
    val xs = 4.dp
    val sm = 8.dp
    val md = 12.dp
    val lg = 16.dp
    val screen = 20.dp
    val xl = 24.dp
    val xxl = 32.dp
}

internal object LeosSize {
    val touchTarget = 48.dp
    val primaryControl = 56.dp
}

internal val LeosShapes = Shapes(
    extraSmall = RoundedCornerShape(8.dp),
    small = RoundedCornerShape(12.dp),
    medium = RoundedCornerShape(16.dp),
    large = RoundedCornerShape(20.dp),
    extraLarge = RoundedCornerShape(24.dp),
)

private val MaterialType = Typography()

internal val LeosTypography = MaterialType.copy(
    displaySmall = MaterialType.displaySmall.copy(
        fontWeight = FontWeight.Bold,
        fontFeatureSettings = "tnum",
    ),
    headlineSmall = MaterialType.headlineSmall.copy(fontWeight = FontWeight.SemiBold),
    titleLarge = MaterialType.titleLarge.copy(fontWeight = FontWeight.SemiBold),
    titleMedium = MaterialType.titleMedium.copy(fontWeight = FontWeight.SemiBold),
    labelLarge = MaterialType.labelLarge.copy(fontWeight = FontWeight.SemiBold),
)
