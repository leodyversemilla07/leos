package com.leos.wallet.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.AccountCircle
import androidx.compose.material.icons.filled.AccountBalance
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowDownward
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Payments
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.leos.wallet.Transaction
import com.leos.wallet.WalletUiState
import com.leos.wallet.ui.components.EmptyState
import com.leos.wallet.ui.components.WalletActionTile
import com.leos.wallet.ui.components.WalletBalanceCard
import com.leos.wallet.ui.components.formatPeso
import com.leos.wallet.ui.theme.LeosSize
import com.leos.wallet.ui.theme.LeosSpace
import java.math.BigDecimal

/** The main wallet screen. */
@Composable
fun HomeScreen(
    state: WalletUiState,
    onSend: () -> Unit,
    onScan: () -> Unit,
    onCashIn: () -> Unit,
    onCashOut: () -> Unit,
    onTopUp: () -> Unit,
    onSeeAll: () -> Unit,
    onProfile: () -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    val type = MaterialTheme.typography

    LazyColumn(
        modifier = Modifier.fillMaxWidth(),
        contentPadding = PaddingValues(
            start = LeosSpace.screen,
            end = LeosSpace.screen,
            top = LeosSpace.lg,
            bottom = LeosSpace.xl,
        ),
        verticalArrangement = Arrangement.spacedBy(LeosSpace.lg),
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(LeosSpace.sm),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Text(greeting(), style = type.bodyMedium, color = colors.onSurfaceVariant)
                    Text(state.user?.displayName ?: "Your wallet", style = type.headlineSmall)
                }
                IconButton(
                    onClick = onProfile,
                    modifier = Modifier
                        .size(LeosSize.touchTarget)
                        .background(colors.secondaryContainer, CircleShape),
                ) {
                    Icon(
                        Icons.Default.AccountCircle,
                        contentDescription = "Account",
                        tint = colors.onSecondaryContainer,
                    )
                }
            }
        }

        item { WalletBalanceCard(state.balance) }

        item {
            Column(verticalArrangement = Arrangement.spacedBy(LeosSpace.sm)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(LeosSpace.sm),
                ) {
                    WalletActionTile(
                        icon = Icons.AutoMirrored.Filled.Send,
                        label = "Send money",
                        modifier = Modifier.weight(1f),
                        onClick = onSend,
                        primary = true,
                    )
                    WalletActionTile(
                        icon = Icons.Default.QrCodeScanner,
                        label = "Scan to pay",
                        modifier = Modifier.weight(1f),
                        onClick = onScan,
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(LeosSpace.sm),
                ) {
                    WalletActionTile(
                        icon = Icons.Default.ArrowDownward,
                        label = "Cash in",
                        modifier = Modifier.weight(1f),
                        onClick = onCashIn,
                    )
                    WalletActionTile(
                        icon = Icons.Default.ArrowUpward,
                        label = "Cash out",
                        modifier = Modifier.weight(1f),
                        onClick = onCashOut,
                    )
                    WalletActionTile(
                        icon = Icons.Default.Add,
                        label = "Top up",
                        modifier = Modifier.weight(1f),
                        onClick = onTopUp,
                    )
                }
            }
        }

        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Recent activity", style = type.titleMedium, modifier = Modifier.weight(1f))
                TextButton(onClick = onSeeAll) { Text("See all") }
            }
        }

        if (state.transactions.isEmpty()) {
            item {
                EmptyState(
                    title = "No activity yet",
                    subtitle = "Money you send and receive will show up here.",
                )
            }
        } else {
            items(state.transactions.take(6), key = { it.id }) { transaction ->
                TransactionRow(transaction)
            }
        }
    }
}

/** One row of the transaction history. */
@Composable
fun TransactionRow(transaction: Transaction) {
    val incoming = transaction.incoming
    val icon = when (transaction.type) {
        "transfer" -> Icons.AutoMirrored.Filled.Send
        "cash_in" -> Icons.Default.ArrowDownward
        "cash_out" -> Icons.Default.AccountBalance
        "merchant_pay" -> Icons.Default.QrCodeScanner
        "top_up" -> Icons.Default.Payments
        else -> Icons.Default.History
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(MaterialTheme.shapes.medium)
            .background(MaterialTheme.colorScheme.surface)
            .padding(LeosSpace.md),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(40.dp)
                .clip(CircleShape)
                .background(
                    if (incoming) {
                        MaterialTheme.colorScheme.primaryContainer
                    } else {
                        MaterialTheme.colorScheme.surfaceVariant
                    },
                ),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                icon,
                contentDescription = null,
                modifier = Modifier.size(20.dp),
                tint = if (incoming) {
                    MaterialTheme.colorScheme.onPrimaryContainer
                } else {
                    MaterialTheme.colorScheme.onSurfaceVariant
                },
            )
        }

        Spacer(Modifier.width(LeosSpace.md))

        Column(Modifier.weight(1f)) {
            Text(
                transaction.counterpartyName
                    ?: transaction.counterpartyPhone
                    ?: titleFor(transaction),
                style = MaterialTheme.typography.bodyLarge,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                transaction.note ?: transaction.reference,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }

        Spacer(Modifier.width(LeosSpace.sm))

        Column(horizontalAlignment = Alignment.End) {
            Text(
                (if (incoming) "+" else "−") + formatPeso(transaction.amount),
                style = MaterialTheme.typography.bodyLarge,
                fontWeight = FontWeight.SemiBold,
                color = if (incoming) {
                    MaterialTheme.colorScheme.primary
                } else {
                    MaterialTheme.colorScheme.onSurface
                },
            )
            if (transaction.fee > BigDecimal.ZERO) {
                Text(
                    "fee " + formatPeso(transaction.fee),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

/** The name of a transaction when there is no counterparty. */
private fun titleFor(transaction: Transaction): String {
    return when (transaction.type) {
        "transfer" -> "Transfer"
        "cash_in" -> "Cash in"
        "cash_out" -> "Cash out"
        "merchant_pay" -> "Merchant payment"
        "top_up" -> "Top up"
        else -> "Transaction"
    }
}

/** A greeting for the current time of day. */
private fun greeting(): String {
    val hour = java.util.Calendar.getInstance().get(java.util.Calendar.HOUR_OF_DAY)
    return when {
        hour < 12 -> "Good morning"
        hour < 18 -> "Good afternoon"
        else -> "Good evening"
    }
}
