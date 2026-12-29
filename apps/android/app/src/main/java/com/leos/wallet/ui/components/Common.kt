package com.leos.wallet.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.leos.wallet.ui.theme.LeosSize
import com.leos.wallet.ui.theme.LeosSpace
import java.math.BigDecimal
import java.text.NumberFormat
import java.util.Locale

/** The primary action of a screen. */
@Composable
fun LeosButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    busy: Boolean = false,
) {
    Button(
        onClick = onClick,
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = LeosSize.primaryControl),
        enabled = enabled && !busy,
        shape = MaterialTheme.shapes.medium,
        colors = ButtonDefaults.buttonColors(
            containerColor = MaterialTheme.colorScheme.primary,
            contentColor = MaterialTheme.colorScheme.onPrimary,
        ),
    ) {
        if (busy) {
            CircularProgressIndicator(
                modifier = Modifier.size(22.dp),
                strokeWidth = 2.dp,
                color = MaterialTheme.colorScheme.onPrimary,
            )
        } else {
            Text(text, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
        }
    }
}

/** A labelled text field. */
@Composable
fun LeosField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    placeholder: String? = null,
    keyboardType: KeyboardType = KeyboardType.Text,
    singleLine: Boolean = true,
    isError: Boolean = false,
    supportingText: String? = null,
    trailing: @Composable (() -> Unit)? = null,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        label = { Text(label) },
        placeholder = placeholder?.let { { Text(it) } },
        modifier = modifier.fillMaxWidth(),
        singleLine = singleLine,
        isError = isError,
        supportingText = supportingText?.let { { Text(it) } },
        trailingIcon = trailing,
        shape = MaterialTheme.shapes.medium,
        keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
    )
}

/** A field for an amount in Leos Credits. */
@Composable
fun AmountField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    label: String = "Amount",
    isError: Boolean = false,
    supportingText: String? = null,
) {
    LeosField(
        value = value,
        onValueChange = { raw ->
            // Only digits and a single decimal point are allowed through.
            val filtered = raw.filter { it.isDigit() || it == '.' }
            val parts = filtered.split(".")
            val cleaned = when (parts.size) {
                0 -> ""
                1 -> parts[0]
                else -> "${parts[0]}.${parts[1].take(2)}"
            }
            onValueChange(cleaned)
        },
        label = label,
        modifier = modifier,
        placeholder = "0.00",
        keyboardType = KeyboardType.Decimal,
        isError = isError,
        supportingText = supportingText,
        trailing = {
            Text(
                CURRENCY_SYMBOL,
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        },
    )
}

/** A field for a mobile number. */
@Composable
fun PhoneField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    label: String = "Mobile number",
    isError: Boolean = false,
    supportingText: String? = null,
) {
    LeosField(
        value = value,
        onValueChange = { raw -> onValueChange(raw.filter { it.isDigit() || it == '+' }) },
        label = label,
        modifier = modifier,
        placeholder = "917 123 4567",
        keyboardType = KeyboardType.Phone,
        isError = isError,
        supportingText = supportingText,
    )
}

const val PIN_DIGITS = 6

/** One password field with a box for each PIN digit. */
@Composable
fun PinField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    label: String = "PIN",
    isError: Boolean = false,
    supportingText: String? = null,
) {
    var focused by remember { mutableStateOf(false) }
    val colors = MaterialTheme.colorScheme
    val shape = MaterialTheme.shapes.small
    val activeIndex = value.length.coerceAtMost(PIN_DIGITS - 1)

    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(LeosSpace.sm)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(label, style = MaterialTheme.typography.labelLarge, color = colors.onSurface)
            Text("$PIN_DIGITS digits", style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant)
        }
        BasicTextField(
            value = TextFieldValue(value, selection = TextRange(value.length)),
            onValueChange = { input ->
                val digits = input.text.filter { it in '0'..'9' }.take(PIN_DIGITS)
                if (digits != value) onValueChange(digits)
            },
            modifier = Modifier
                .fillMaxWidth()
                .onFocusChanged { focused = it.isFocused }
                .semantics {
                    contentDescription = label
                    supportingText?.let { error(it) }
                },
            singleLine = true,
            textStyle = MaterialTheme.typography.bodyLarge.copy(color = Color.Transparent),
            visualTransformation = PasswordVisualTransformation(),
            cursorBrush = SolidColor(Color.Transparent),
            keyboardOptions = KeyboardOptions(
                keyboardType = KeyboardType.NumberPassword,
                imeAction = ImeAction.Done,
            ),
            decorationBox = { innerTextField ->
                Box {
                    Row(horizontalArrangement = Arrangement.spacedBy(LeosSpace.sm)) {
                        repeat(PIN_DIGITS) { index ->
                            val outline = when {
                                isError || supportingText != null -> colors.error
                                focused && index == activeIndex -> colors.primary
                                else -> colors.outline
                            }
                            Box(
                                modifier = Modifier
                                    .weight(1f)
                                    .height(LeosSize.touchTarget)
                                    .background(colors.surface, shape)
                                    .border(1.dp, outline, shape),
                                contentAlignment = Alignment.Center,
                            ) {
                                if (index < value.length) {
                                    Box(Modifier.size(9.dp).background(colors.onSurface, CircleShape))
                                }
                            }
                        }
                    }
                    Box(Modifier.matchParentSize(), contentAlignment = Alignment.CenterStart) {
                        innerTextField()
                    }
                }
            },
        )
        supportingText?.let {
            Text(it, style = MaterialTheme.typography.bodySmall, color = colors.error)
        }
    }
}

/** A banner showing feedback or information. */
@Composable
fun MessageBanner(
    message: String,
    isError: Boolean,
    modifier: Modifier = Modifier,
    onDismiss: (() -> Unit)? = null,
) {
    val colors = MaterialTheme.colorScheme
    val background = if (isError) colors.errorContainer else colors.secondaryContainer
    val foreground = if (isError) colors.onErrorContainer else colors.onSecondaryContainer

    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(MaterialTheme.shapes.medium)
            .background(background)
            .padding(
                start = LeosSpace.lg,
                end = if (onDismiss == null) LeosSpace.lg else LeosSpace.sm,
                top = LeosSpace.sm,
                bottom = LeosSpace.sm,
            ),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            message,
            modifier = Modifier.weight(1f),
            color = foreground,
            style = MaterialTheme.typography.bodyMedium,
        )
        if (onDismiss != null) {
            IconButton(onClick = onDismiss) {
                Icon(Icons.Default.Close, contentDescription = "Dismiss message", tint = foreground)
            }
        }
    }
}

/** A titled card used to group content. */
@Composable
fun SectionCard(
    title: String,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(MaterialTheme.shapes.large)
            .background(MaterialTheme.colorScheme.surface)
            .border(
                width = 1.dp,
                color = MaterialTheme.colorScheme.outlineVariant,
                shape = MaterialTheme.shapes.large,
            )
            .padding(LeosSpace.lg),
    ) {
        Text(
            title,
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Spacer(Modifier.height(LeosSpace.md))
        content()
    }
}

/**
 * The currency of the wallet.
 *
 * Leos holds Leos Credits, a currency that exists only inside this
 * project, so the amounts on screen can never be mistaken for real money.
 * Keep this in step with `src/support/wallet/currency.rs`.
 */
const val CURRENCY_SYMBOL = "LC"
const val CURRENCY_NAME = "Leos Credits"
const val CURRENCY_CODE = "LCO"

/**
 * The notice that says what this is.
 *
 * Keep this in step with `src/support/wallet/currency.rs`.
 */
const val SIMULATION_NOTICE =
    "Leos is a simulation. It holds no real money, makes no real payments, and is not a " +
        "registered financial service."
const val SIMULATION_BADGE = "Simulation — no real money"

/** The locale the amounts are formatted in. */
private val PHILIPPINE_LOCALE = Locale("en", "PH")

/** The empty state of a list. */
@Composable
fun EmptyState(
    title: String,
    subtitle: String,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(LeosSpace.xxl),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            title,
            style = MaterialTheme.typography.titleMedium,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Spacer(Modifier.height(LeosSpace.sm))
        Text(
            subtitle,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
    }
}

/** Formats an amount for display, e.g. `LC 1,234.56`. */
fun formatPeso(amount: BigDecimal): String {
    val formatter = NumberFormat.getNumberInstance(PHILIPPINE_LOCALE).apply {
        minimumFractionDigits = 2
        maximumFractionDigits = 2
    }
    return "$CURRENCY_SYMBOL " + formatter.format(amount)
}

/** Formats a peso amount without the symbol. */
fun formatAmount(amount: BigDecimal): String {
    return NumberFormat.getNumberInstance(PHILIPPINE_LOCALE).apply {
        minimumFractionDigits = 2
        maximumFractionDigits = 2
    }.format(amount)
}
