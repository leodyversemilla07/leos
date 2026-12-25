use crate::support::wallet::currency::SIMULATION_NOTICE;
use crate::support::wallet::{money::Money, phone::PhoneNumber};
use laravel::config::Section;
use laravel::console::{Console, command};

use crate::config::wallet::WalletConfig;
use crate::services::wallet_api::WalletApi;
use crate::wallet::demo;

type Result<T> = laravel::Result<T>;

/// List the wallet's registered partner agents.
#[command("wallet:agents")]
async fn agents(console: &mut Console, config: Section<WalletConfig>) -> Result<()> {
    let agents = WalletApi::new(&config).agents().await?;
    console.table(
        ["Code", "Name", "Address"],
        agents.into_iter().map(|agent| [agent.code, agent.name, agent.address]),
    );
    Ok(())
}

/// Issue a cash-in voucher for a customer who paid cash.
#[command("wallet:cash-in")]
async fn cash_in(
    /// Customer's mobile number.
    #[arg(long)]
    phone: String,
    /// Cash received, as a decimal amount.
    #[arg(long)]
    amount: String,
    /// Partner agent code.
    #[arg(long, default_value = demo::AGENT_CODE)]
    code: String,
    console: &mut Console,
    config: Section<WalletConfig>,
) -> Result<()> {
    let phone = parse_phone(&phone)?;
    let amount = parse_amount(&amount)?;
    let voucher = WalletApi::new(&config).cash_in(&phone, amount, &code).await?;
    console.line(format!(
        "Cash in accepted: {} for {}.",
        amount.to_display_string(),
        phone.masked()
    ));
    console.line(format!("Voucher code: {}", voucher.voucher_code));
    Ok(())
}

/// List payouts waiting to be collected.
#[command("wallet:payouts")]
async fn payouts(console: &mut Console, config: Section<WalletConfig>) -> Result<()> {
    let payouts = WalletApi::new(&config).payouts().await?;
    if payouts.is_empty() {
        console.line("No payouts are waiting to be collected.");
        return Ok(());
    }

    let rows = payouts
        .into_iter()
        .map(|payout| {
            Ok([
                payout.reference,
                parse_amount(&payout.amount)?.to_display_string(),
                payout.customer_phone,
            ])
        })
        .collect::<Result<Vec<_>>>()?;
    console.table(["Reference", "Amount", "Customer"], rows);
    Ok(())
}

/// Confirm that a customer collected a cash payout.
#[command("wallet:pay-out")]
async fn pay_out(
    /// Reference presented by the customer.
    #[arg(long)]
    reference: String,
    /// Partner agent code.
    #[arg(long, default_value = demo::AGENT_CODE)]
    code: String,
    console: &mut Console,
    config: Section<WalletConfig>,
) -> Result<()> {
    let payout = WalletApi::new(&config).pay_out(&reference, &code).await?;
    console.line(format!(
        "Paid {} to the customer.",
        parse_amount(&payout.amount)?.to_display_string()
    ));
    Ok(())
}

/// Confirm a settled bank top-up by its wallet reference.
#[command("wallet:confirm-topup")]
async fn confirm_topup(
    /// Reference quoted by the customer.
    #[arg(long)]
    reference: String,
    console: &mut Console,
    config: Section<WalletConfig>,
) -> Result<()> {
    let topup = WalletApi::new(&config).confirm_topup(&reference).await?;
    console.line(format!(
        "Credited {} for {reference}.",
        parse_amount(&topup.amount)?.to_display_string()
    ));
    Ok(())
}

/// Sign in to a seeded demo wallet and show its balance.
#[command("wallet:balance")]
async fn balance(
    /// Demo wallet's mobile number.
    #[arg(long, default_value = demo::ANA_PHONE)]
    phone: String,
    /// Demo wallet's PIN.
    #[arg(long, default_value = demo::PIN)]
    pin: String,
    console: &mut Console,
    config: Section<WalletConfig>,
) -> Result<()> {
    let api = WalletApi::new(&config);
    let wallet = api.login(&parse_phone(&phone)?, &pin).await?;
    let balance = wallet.balance().await?;
    console.line(format!(
        "Balance: {}",
        parse_amount(&balance.balance)?.to_display_string()
    ));
    Ok(())
}

/// Send a transfer from a seeded demo wallet.
#[command("wallet:transfer")]
async fn transfer(
    /// Sender's demo wallet mobile number.
    #[arg(long, default_value = demo::ANA_PHONE)]
    phone: String,
    /// Recipient's mobile number.
    #[arg(long)]
    to: String,
    /// Amount to send.
    #[arg(long)]
    amount: String,
    /// Sender's demo wallet PIN.
    #[arg(long, default_value = demo::PIN)]
    pin: String,
    console: &mut Console,
    config: Section<WalletConfig>,
) -> Result<()> {
    let api = WalletApi::new(&config);
    let to = parse_phone(&to)?;
    let amount = parse_amount(&amount)?;
    let wallet = api.login(&parse_phone(&phone)?, &pin).await?;
    let transfer = wallet.transfer(&to, amount).await?;
    console.line(format!(
        "Sent {} to {}.",
        parse_amount(&transfer.amount)?.to_display_string(),
        to.masked()
    ));
    console.line(format!("Reference: {}", transfer.reference));
    Ok(())
}

/// Run the payment flows against a seeded simulation server.
#[command("wallet:demo")]
async fn run_demo(console: &mut Console, config: Section<WalletConfig>) -> Result<()> {
    if config.partner_key.is_none() {
        return Err(laravel::Error::msg("Set LEOS_PARTNER_KEY before running the demo."));
    }

    console.line(SIMULATION_NOTICE);
    let api = WalletApi::new(&config);
    let ana = parse_phone(demo::ANA_PHONE)?;
    let bello = parse_phone(demo::BELLO_PHONE)?;
    let wallet = api.login(&ana, demo::PIN).await?;
    console.line("1. Signed in as Ana Reyes.");

    let topup = wallet.topup(Money::from_centavos(200_000)).await?;
    console.line(format!("2. Requested a bank top-up: {}.", topup.reference));
    let funded = api.confirm_topup(&topup.reference).await?;
    console.line(format!(
        "3. Bank credited {}.",
        parse_amount(&funded.amount)?.to_display_string()
    ));

    let merchant = api.merchant().await?;
    wallet.pay_merchant(&merchant, Money::from_centavos(25_000)).await?;
    console.line(format!("4. Paid {} by QR.", merchant.name));

    let voucher = api
        .cash_in(&ana, Money::from_centavos(50_000), demo::AGENT_CODE)
        .await?;
    console.line(format!("5. Agent issued voucher {}.", voucher.voucher_code));
    wallet.redeem(&voucher).await?;
    console.line("6. Redeemed the voucher.");

    let transfer = wallet.transfer(&bello, Money::from_centavos(15_000)).await?;
    console.line(format!("7. Transferred to Bello Santos: {}.", transfer.reference));

    let payout = wallet.cash_out(Money::from_centavos(50_000)).await?;
    console.line(format!("8. Requested a cash payout: {}.", payout.reference));
    let paid = api.pay_out(&payout.reference, demo::AGENT_CODE).await?;
    console.line(format!(
        "9. Collected {} at the agent.",
        parse_amount(&paid.amount)?.to_display_string()
    ));

    let balance = wallet.balance().await?;
    console.line(format!(
        "Final balance: {}",
        parse_amount(&balance.balance)?.to_display_string()
    ));
    Ok(())
}

fn parse_phone(value: &str) -> Result<PhoneNumber> {
    PhoneNumber::parse(value).map_err(|error| laravel::Error::msg(error.to_string()))
}

fn parse_amount(value: &str) -> Result<Money> {
    Money::parse(value).map_err(|error| laravel::Error::msg(error.to_string()))
}
