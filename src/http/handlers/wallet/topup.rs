//! Top-ups from a bank transfer.
//!
//! A customer asks their bank to transfer money to Leos and quotes the
//! reference Leos gives them. The bank confirms the transfer, and the wallet
//! is credited. Until then the money is in flight and the wallet is
//! unchanged.

use crate::wallet::error::ServerError;
use laravel::db;
use laravel::prelude::*;

use laravel::time::Timestamp;
use serde::Serialize;

use crate::support::wallet::error::LeosError;
use crate::support::wallet::ids::{new_id, new_reference};
use crate::support::wallet::ledger::{Direction, Posting, TransactionStatus, TransactionType};
use crate::support::wallet::money::Money;
use crate::support::wallet::policy::WalletPolicy;

use crate::wallet::Wallet;
use crate::wallet::auth::AuthUser;
use crate::wallet::ledger::{self, PostJournal};

/// The bank account customers are told to transfer to.
pub const BANK_CODE: &str = "LEOS-001";

/// The account number customers are told to transfer to.
pub const BANK_ACCOUNT: &str = "00001234567890";

/// A request to start a top-up.
#[laravel::input]
#[derive(Debug)]
pub struct TopupRequest {
    /// The amount to top up, as a decimal string.
    pub amount: String,
}

/// A pending top-up.
#[derive(Debug, Serialize)]
pub struct TopupDto {
    /// The top-up identifier.
    pub id: String,
    /// The reference to quote to the bank.
    pub reference: String,
    /// The amount requested.
    pub amount: String,
    /// Where the top-up stands.
    pub status: String,
    /// The bank to transfer from.
    pub bank_code: String,
    /// The account to transfer to.
    pub bank_account: String,
    /// When the reference expires.
    pub expires_at: Timestamp,
    /// When the top-up was created.
    pub created_at: Timestamp,
}

/// The list of a user's top-ups.
#[derive(Debug, Serialize)]
pub struct TopupList {
    /// The top-ups, newest first.
    pub topups: Vec<TopupDto>,
}

/// `POST /v1/topups`
pub async fn create_topup(
    state: Inject<Wallet>,
    user: AuthUser,
    Json(request): Json<TopupRequest>,
) -> Result<Json<TopupDto>, ServerError> {
    let amount = Money::parse(&request.amount).map_err(|e| LeosError::InvalidAmount(e.to_string()))?;
    if !amount.is_positive() {
        return Err(LeosError::InvalidAmount("the amount must be greater than zero".to_string()).into());
    }

    let policy = WalletPolicy::default();
    if amount > policy.max_top_up {
        return Err(LeosError::LimitExceeded(format!(
            "a single top up cannot be more than {}",
            policy.max_top_up.to_display_string()
        ))
        .into());
    }

    let id = new_id("top");
    let reference = new_reference();
    let expires_at = laravel::now().plus(24.hours()).timestamp();

    let user_id = &user.user_id;
    let amount_centavos = amount.centavos();
    db::query!(
        state.db,
        "INSERT INTO topups (id, user_id, reference, amount, status, bank_code, expires_at)
         VALUES ({id}, {user_id}, {reference}, {amount_centavos}, 'pending', {BANK_CODE}, {expires_at})"
    )
    .insert()
    .await?;

    Ok(Json(TopupDto {
        id,
        reference: reference.clone(),
        amount: amount.to_string(),
        status: "pending".to_string(),
        bank_code: BANK_CODE.to_string(),
        bank_account: BANK_ACCOUNT.to_string(),
        expires_at,
        created_at: laravel::now().timestamp(),
    }))
}

/// `GET /v1/topups`
pub async fn list_topups(state: Inject<Wallet>, user: AuthUser) -> Result<Json<TopupList>, ServerError> {
    let user_id = &user.user_id;
    let rows = db::query!(
        state.db,
        "SELECT id, reference, amount, status, bank_code, expires_at, created_at
         FROM topups WHERE user_id = {user_id} ORDER BY created_at DESC LIMIT 50"
    )
    .select()
    .await?;

    let mut topups = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get("id")?;
        let reference: String = row.try_get("reference")?;
        let amount: i64 = row.try_get("amount")?;
        let status: String = row.try_get("status")?;
        let bank_code: String = row.try_get("bank_code")?;
        let expires_at: Timestamp = row.try_get("expires_at")?;
        let created_at: Timestamp = row.try_get("created_at")?;
        topups.push(TopupDto {
            id,
            reference,
            amount: Money::from_centavos(amount).to_string(),
            status,
            bank_code,
            bank_account: BANK_ACCOUNT.to_string(),
            expires_at,
            created_at,
        });
    }

    Ok(Json(TopupList { topups }))
}

/// `POST /v1/topups/{reference}/confirm`
///
/// Called by the bank once the transfer has settled.
pub(super) async fn confirm_topup(state: &Wallet, reference: String) -> Result<Json<TopupDto>, ServerError> {
    let mut tx = state.db.begin().await?;
    let row = db::query!(
        &mut tx,
        "SELECT id, user_id, amount, status, bank_code, expires_at, created_at
         FROM topups WHERE reference = {reference} FOR UPDATE"
    )
    .select_one()
    .await?
    .ok_or_else(|| LeosError::NotFound("no top up with that reference".to_string()))?;

    let id: String = row.try_get("id")?;
    let status: String = row.try_get("status")?;
    let amount_centavos: i64 = row.try_get("amount")?;
    let bank_code: String = row.try_get("bank_code")?;
    let expires_at: Timestamp = row.try_get("expires_at")?;
    let created_at: Timestamp = row.try_get("created_at")?;
    if status == "credited" {
        tx.commit().await?;
        return Ok(Json(TopupDto {
            id,
            reference,
            amount: Money::from_centavos(amount_centavos).to_string(),
            status,
            bank_code,
            bank_account: BANK_ACCOUNT.to_string(),
            expires_at,
            created_at,
        }));
    }
    if status != "pending" {
        return Err(LeosError::Conflict(format!("the top up is {status}")).into());
    }
    if expires_at <= laravel::now().timestamp() {
        return Err(LeosError::Conflict("the top up reference has expired".to_string()).into());
    }

    let user_id: String = row.try_get("user_id")?;
    let amount = Money::from_centavos(amount_centavos);
    let journal_id = new_id("txn");
    let journal_reference = new_reference();
    ledger::post_journal(
        &mut tx,
        &PostJournal {
            id: journal_id,
            tx_type: TransactionType::TopUp,
            status: TransactionStatus::Completed,
            reference: journal_reference,
            memo: Some(format!("Top up {reference}")),
            metadata: serde_json::json!({ "topup": id }),
            postings: vec![
                Posting {
                    account: "cash:bank".to_string(),
                    direction: Direction::Debit,
                    amount,
                },
                Posting {
                    account: ledger::user_account(&user_id),
                    direction: Direction::Credit,
                    amount,
                },
            ],
        },
    )
    .await?;

    db::query!(
        &mut tx,
        "UPDATE topups SET status = 'credited', credited_at = now() WHERE id = {id}"
    )
    .update()
    .await?;
    tx.commit().await?;

    Ok(Json(TopupDto {
        id,
        reference,
        amount: amount.to_string(),
        status: "credited".to_string(),
        bank_code,
        bank_account: BANK_ACCOUNT.to_string(),
        expires_at,
        created_at,
    }))
}
