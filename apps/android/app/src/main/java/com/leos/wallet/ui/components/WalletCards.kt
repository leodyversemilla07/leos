package com.leos.wallet.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.leos.wallet.ui.theme.LeosSpace
import java.math.BigDecimal

@Composable
internal fun WalletBalanceCard(balance: BigDecimal, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    val type = MaterialTheme.typography

    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.extraLarge,
        color = colors.primaryContainer,
        contentColor = colors.onPrimaryContainer,
    ) {
        Column(Modifier.padding(LeosSpace.xl), verticalArrangement = Arrangement.spacedBy(LeosSpace.xs)) {
            Text("Available balance", style = type.labelLarge)
            Text(formatPeso(balance), style = type.displaySmall)
            Text("$CURRENCY_NAME ($CURRENCY_CODE)", style = type.bodyMedium)
            Surface(
                modifier = Modifier.padding(top = LeosSpace.sm),
                shape = MaterialTheme.shapes.small,
                color = colors.surfaceContainerLowest,
                contentColor = colors.onSurface,
            ) {
                Text(
                    SIMULATION_BADGE,
                    modifier = Modifier.padding(horizontal = LeosSpace.sm, vertical = LeosSpace.xs),
                    style = type.labelMedium,
                )
            }
        }
    }
}

@Composable
internal fun WalletActionTile(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    primary: Boolean = false,
) {
    val colors = MaterialTheme.colorScheme

    Surface(
        onClick = onClick,
        modifier = modifier.semantics { role = Role.Button },
        shape = MaterialTheme.shapes.large,
        color = if (primary) colors.primary else colors.surface,
        contentColor = if (primary) colors.onPrimary else colors.onSurface,
        border = if (primary) null else BorderStroke(1.dp, colors.outlineVariant),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = LeosSpace.sm, vertical = LeosSpace.md),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(LeosSpace.sm),
        ) {
            Surface(
                shape = CircleShape,
                color = if (primary) colors.primaryContainer else colors.secondaryContainer,
                contentColor = if (primary) colors.onPrimaryContainer else colors.onSecondaryContainer,
            ) {
                Box(Modifier.size(36.dp), contentAlignment = Alignment.Center) {
                    Icon(icon, contentDescription = null, modifier = Modifier.size(20.dp))
                }
            }
            Text(label, style = MaterialTheme.typography.labelLarge, textAlign = TextAlign.Center)
        }
    }
}
