//! Demo data: partner agents, merchants and the float they need to operate.

use crate::wallet::error::ServerError;
use laravel::db::{self, Transaction, seeder};

use crate::support::wallet::ids::new_id;
use crate::support::wallet::ledger::{Direction, Posting, TransactionStatus, TransactionType};
use crate::support::wallet::money::Money;
use crate::support::wallet::pin::derive_secret;
use crate::support::wallet::qr::MerchantQr;

use crate::wallet::auth::hash_secret;
use crate::wallet::ledger::{self, PostJournal};

use crate::wallet::demo;

/// A demo wallet.
pub struct DemoWallet {
    /// The mobile number.
    pub phone: &'static str,
    /// The display name.
    pub name: &'static str,
}

/// The demo wallets created by the seeder.
pub const DEMO_WALLETS: &[DemoWallet] = &[
    DemoWallet {
        phone: demo::ANA_PHONE,
        name: "Ana Reyes",
    },
    DemoWallet {
        phone: demo::BELLO_PHONE,
        name: "Bello Santos",
    },
];

/// Creates the demo agents, merchants and wallets if they are missing.
///
/// Seeding is idempotent: running it against a populated database does
/// nothing.
#[seeder]
pub async fn wallet() -> laravel::Result<()> {
    db::transaction(async |tx| {
        seed(tx).await?;
        Ok(())
    })
    .await
}

async fn seed(tx: &mut Transaction<'_>) -> Result<(), ServerError> {
    seed_agents(tx).await?;
    seed_merchants(tx).await?;
    seed_float(tx).await?;
    seed_wallets(tx).await?;
    Ok(())
}

/// Creates the partner agents.
async fn seed_agents(tx: &mut Transaction<'_>) -> Result<(), ServerError> {
    let agents = [
        (
            demo::AGENT_CODE,
            "Sampaguita Cash Point",
            "77 Katipunan Ave, Quezon City",
            15_000_000,
        ),
        ("MBH-014", "Mabuhay Cash Center", "250 Recto Ave, Manila", 10_000_000),
        ("BYN-007", "Bayan Bank Deposit", "Ayala Ave, Makati", 10_000_000),
    ];

    for (code, name, address, balance) in agents {
        let id = new_id("agt");
        db::query!(
            tx,
            "INSERT INTO agents (id, code, name, address, cash_balance)
             VALUES ({id}, {code}, {name}, {address}, {balance})
             ON CONFLICT (code) DO NOTHING",
        )
        .insert()
        .await?;
    }

    Ok(())
}

/// Creates the merchants that accept QR payments.
async fn seed_merchants(tx: &mut Transaction<'_>) -> Result<(), ServerError> {
    let merchants = [
        ("MERCHANT-000123", "Kasambahay Kitchen", "Mandaluyong"),
        ("MERCHANT-000456", "Brew and Bean", "Makati"),
        ("MERCHANT-000789", "ShopSphere", "Pasig"),
    ];

    for (id, name, city) in merchants {
        let qr = MerchantQr::leos_merchant(id, name, city, None);
        let qr_payload = qr.to_payload();
        db::query!(
            tx,
            "INSERT INTO merchants (id, name, city, qr_payload)
             VALUES ({id}, {name}, {city}, {qr_payload})
             ON CONFLICT (id) DO NOTHING",
        )
        .insert()
        .await?;
    }

    Ok(())
}

/// Gives the system accounts the float they need to operate.
///
/// Agents need cash on hand to pay customers out, and the bank account needs
/// a balance to draw top-ups from. Both come from the platform's capital:
/// the platform raises capital into its bank account, then moves part of it
/// out to the agents who hold cash for customers.
async fn seed_float(tx: &mut Transaction<'_>) -> Result<(), ServerError> {
    let already = db::query!(
        tx,
        "SELECT COUNT(*) FROM account_balances WHERE account_id = 'cash:agents'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    if already > 0 {
        return Ok(());
    }

    // The platform raises capital into its own bank account.
    ledger::post_journal(
        tx,
        &PostJournal {
            id: new_id("txn"),
            tx_type: TransactionType::TopUp,
            status: TransactionStatus::Completed,
            reference: format!("SEED-{}", new_id("ref")),
            memo: Some("Opening capital".to_string()),
            metadata: serde_json::json!({ "seed": true }),
            postings: vec![
                Posting {
                    account: "cash:bank".to_string(),
                    direction: Direction::Debit,
                    amount: Money::from_centavos(100_000_000),
                },
                Posting {
                    account: "platform:capital".to_string(),
                    direction: Direction::Credit,
                    amount: Money::from_centavos(100_000_000),
                },
            ],
        },
    )
    .await?;

    // Part of that capital is held as float by the partner agents.
    ledger::post_journal(
        tx,
        &PostJournal {
            id: new_id("txn"),
            tx_type: TransactionType::TopUp,
            status: TransactionStatus::Completed,
            reference: format!("SEED-{}", new_id("ref")),
            memo: Some("Opening float for agents".to_string()),
            metadata: serde_json::json!({ "seed": true }),
            postings: vec![
                Posting {
                    account: "platform:capital".to_string(),
                    direction: Direction::Debit,
                    amount: Money::from_centavos(35_000_000),
                },
                Posting {
                    account: "cash:agents".to_string(),
                    direction: Direction::Credit,
                    amount: Money::from_centavos(35_000_000),
                },
            ],
        },
    )
    .await?;

    Ok(())
}

/// Creates the demo wallets with a known PIN.
async fn seed_wallets(tx: &mut Transaction<'_>) -> Result<(), ServerError> {
    let secret = derive_secret(demo::PIN, demo::DEVICE_SECRET, demo::SALT)?;
    let (verifier, salt) = hash_secret(&secret)?;

    for wallet in DEMO_WALLETS {
        let exists = db::query!(tx, "SELECT id FROM wallet_users WHERE phone = {wallet.phone}")
            .select_one()
            .await?;
        if exists.is_some() {
            continue;
        }

        let user_id = new_id("usr");

        db::query!(
            tx,
            "INSERT INTO wallet_users (id, phone, display_name, status, pin_verifier, pin_salt)
             VALUES ({user_id}, {wallet.phone}, {wallet.name}, 'active', {verifier}, {salt})",
        )
        .insert()
        .await?;

        ledger::ensure_user_account(tx, &user_id).await?;
    }

    Ok(())
}
