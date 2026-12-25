//! The wallet: profile, balance and transaction history.

use crate::wallet::error::ServerError;
use laravel::db;
use laravel::prelude::*;

use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::auth::UserDto;
use crate::wallet::Wallet;
use crate::wallet::auth::AuthUser;
use crate::wallet::ledger;

/// The currency every Leos wallet holds.
///
/// Leos Credits, which exist only inside this project.
pub const CURRENCY: &str = crate::support::wallet::currency::LEOS_CREDITS.code;

/// The profile and balance of the signed in user.
#[derive(Debug, Serialize)]
pub struct MeResponse {
    /// The signed in user.
    pub user: UserDto,
    /// The available balance, as a decimal string.
    pub balance: String,
    /// The balance currency.
    pub currency: &'static str,
}

/// The available balance.
#[derive(Debug, Serialize)]
pub struct BalanceResponse {
    /// The available balance, as a decimal string.
    pub balance: String,
    /// The balance currency.
    pub currency: &'static str,
}

/// A transaction as shown in the app.
#[derive(Debug, Serialize, Deserialize)]
pub struct TransactionDto {
    /// The transaction identifier.
    pub id: String,
    /// The kind of transaction.
    pub transaction_type: String,
    /// Where the transaction stands.
    pub status: String,
    /// The amount moved, as a decimal string.
    pub amount: String,
    /// The fee charged, as a decimal string.
    pub fee: String,
    /// The reference shown to both parties.
    pub reference: String,
    /// `in` when money arrived, `out` when it left.
    pub direction: String,
    /// The counterparty's phone number.
    pub counterparty_phone: Option<String>,
    /// The counterparty's display name.
    pub counterparty_name: Option<String>,
    /// The note attached to the transaction.
    pub note: Option<String>,
    /// When the transaction happened.
    pub created_at: Timestamp,
}

/// The transaction history.
#[derive(Debug, Serialize)]
pub struct HistoryResponse {
    /// The transactions, newest first.
    pub transactions: Vec<TransactionDto>,
}

/// Query parameters for the history.
#[laravel::query]
#[derive(Debug)]
pub struct HistoryQuery {
    /// How many transactions to return, at most 100.
    pub limit: Option<i64>,
}

/// `GET /v1/me`
pub async fn me(state: Inject<Wallet>, user: AuthUser) -> Result<Json<MeResponse>, ServerError> {
    let profile = super::auth::load_user(&state, &user.user_id).await?;
    let account_id = ledger::user_account(&user.user_id);
    let row = db::query!(
        state.db,
        "SELECT balance FROM account_balances WHERE account_id = {account_id}"
    )
    .select_one()
    .await?;
    let balance = crate::support::wallet::money::Money::from_centavos(match row {
        Some(row) => row.try_get("balance")?,
        None => 0,
    });

    Ok(Json(MeResponse {
        user: profile,
        balance: balance.to_string(),
        currency: CURRENCY,
    }))
}

/// `GET /v1/wallet/balance`
pub async fn balance(state: Inject<Wallet>, user: AuthUser) -> Result<Json<BalanceResponse>, ServerError> {
    let account_id = ledger::user_account(&user.user_id);
    let row = db::query!(
        state.db,
        "SELECT balance FROM account_balances WHERE account_id = {account_id}"
    )
    .select_one()
    .await?;
    let balance = crate::support::wallet::money::Money::from_centavos(match row {
        Some(row) => row.try_get("balance")?,
        None => 0,
    });
    Ok(Json(BalanceResponse {
        balance: balance.to_string(),
        currency: CURRENCY,
    }))
}

/// `GET /v1/transactions`
pub async fn history(
    state: Inject<Wallet>,
    Query(query): Query<HistoryQuery>,
    user: AuthUser,
) -> Result<Json<HistoryResponse>, ServerError> {
    let limit = query.limit.unwrap_or(50).clamp(1, 100);

    let account_id = ledger::user_account(&user.user_id);
    let rows = db::query!(
        state.db,
        "SELECT j.id, j.tx_type, j.status, j.reference, j.memo, j.created_at,
                p.amount, p.direction
         FROM postings p
         JOIN journals j ON j.id = p.journal_id
         WHERE p.account_id = {account_id}
         ORDER BY j.created_at DESC, p.id DESC
         LIMIT {limit}"
    )
    .select()
    .await?;

    let mut transactions = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get("id")?;
        let tx_type: String = row.try_get("tx_type")?;
        let status: String = row.try_get("status")?;
        let reference: String = row.try_get("reference")?;
        let memo: Option<String> = row.try_get("memo")?;
        let created_at: Timestamp = row.try_get("created_at")?;
        let amount: i64 = row.try_get("amount")?;
        let direction: String = row.try_get("direction")?;

        let postings = db::query!(
            state.db,
            "SELECT account_id, amount FROM postings WHERE journal_id = {id}"
        )
        .select()
        .await?;
        let mut fee = 0_i64;
        let mut counterparty_account = None;
        for posting in postings {
            let posting_account: String = posting.try_get("account_id")?;
            let posting_amount: i64 = posting.try_get("amount")?;
            if posting_account.starts_with("fee:") {
                fee += posting_amount;
            } else if posting_account != account_id && counterparty_account.is_none() {
                counterparty_account = Some(posting_account);
            }
        }

        let (counterparty_phone, counterparty_name) = match counterparty_account.as_deref() {
            Some(account) if account.starts_with("user:") => {
                let counterparty_id = account.strip_prefix("user:").unwrap_or_default();
                let row = db::query!(
                    state.db,
                    "SELECT phone, display_name FROM wallet_users WHERE id = {counterparty_id}"
                )
                .select_one()
                .await?;
                match row {
                    Some(row) => (Some(row.try_get("phone")?), row.try_get("display_name")?),
                    None => (None, None),
                }
            }
            Some(account) if account.starts_with("merchant:") => {
                let merchant_id = account.strip_prefix("merchant:").unwrap_or_default();
                let row = db::query!(state.db, "SELECT name FROM merchants WHERE id = {merchant_id}")
                    .select_one()
                    .await?;
                (None, row.map(|row| row.try_get("name")).transpose()?)
            }
            Some(account) if account.starts_with("suspense:cash_out") || account.starts_with("cash:agents") => {
                let row = db::query!(state.db, "SELECT name FROM agents WHERE active = TRUE LIMIT 1")
                    .select_one()
                    .await?;
                (
                    None,
                    Some(
                        row.map(|row| row.try_get("name"))
                            .transpose()?
                            .unwrap_or_else(|| "Cash agent".to_string()),
                    ),
                )
            }
            Some(account) if account.starts_with("cash:bank") => (None, Some("Bank transfer".to_string())),
            _ => (None, None),
        };

        transactions.push(TransactionDto {
            id,
            transaction_type: ledger::tx_type_label(ledger::parse_tx_type(&tx_type)?).to_string(),
            status: ledger::tx_status_label(ledger::parse_tx_status(&status)?).to_string(),
            amount: crate::support::wallet::money::Money::from_centavos(amount).to_string(),
            fee: crate::support::wallet::money::Money::from_centavos(fee).to_string(),
            reference,
            direction: if direction == "credit" { "in" } else { "out" }.to_string(),
            counterparty_phone,
            counterparty_name,
            note: memo,
            created_at,
        });
    }

    Ok(Json(HistoryResponse { transactions }))
}
