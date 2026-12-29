package com.leos.wallet.ui.components

import android.content.res.Configuration
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import com.leos.wallet.ui.theme.LeosSpace
import com.leos.wallet.ui.theme.LeosTheme
import java.math.BigDecimal

@Preview(name = "Light", widthDp = 390, showBackground = true)
@Preview(name = "Dark", widthDp = 390, showBackground = true, uiMode = Configuration.UI_MODE_NIGHT_YES)
@Preview(name = "Compact, large text", widthDp = 320, fontScale = 1.5f, showBackground = true)
@Composable
private fun WalletComponentsPreview() {
    LeosTheme {
        Surface(color = MaterialTheme.colorScheme.background) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(LeosSpace.screen),
                verticalArrangement = Arrangement.spacedBy(LeosSpace.lg),
            ) {
                WalletBalanceCard(BigDecimal("1234.56"))
                PinField(value = "000", onValueChange = {})
                MessageBanner(message = "The PIN didn’t match. Try again.", isError = true, onDismiss = {})
                LeosButton(text = "Continue", onClick = {})
            }
        }
    }
}
