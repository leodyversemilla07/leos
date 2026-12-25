//! Partner endpoints: what an agent terminal or a bank can do.
//!
//! These are not part of the consumer app. They are the machine facing side
//! of the payment rails, and they are guarded by a partner key rather than a
//! user session.

use crate::wallet::error::ServerError;
use laravel::db;
use laravel::http::HeaderMap;
use laravel::prelude::*;
use serde::Serialize;

use crate::support::wallet::error::LeosError;
use crate::support::wallet::ids::new_id;
use crate::support::wallet::ledger::{Direction, Posting, TransactionStatus, TransactionType};
use crate::support::wallet::money::Money;
use crate::support::wallet::phone::PhoneNumber;

use crate::wallet::Wallet;
use crate::wallet::ledger::{self, PostJournal};

/// The header a partner presents.
pub const PARTNER_KEY_HEADER: &str = "x-leos-partner-key";

/// A request from an agent terminal to issue a cash-in voucher.
#[laravel::input]
#[derive(Debug)]
pub struct CashInRequest {
    /// The agent's code.
    pub agent_code: String,
    /// The customer's mobile number.
    pub phone: String,
    /// The amount of cash taken, as a decimal string.
    pub amount: String,
}

/// A newly issued voucher.
#[derive(Debug, Serialize)]
pub struct VoucherResponse {
    /// The code the customer enters in the app.
    pub voucher_code: String,
    /// The amount credited.
    pub amount: String,
    /// The agent that issued it.
    pub agent_name: String,
    /// When it was issued.
    pub created_at: laravel::time::Timestamp,
}

/// A request to confirm that cash was handed over.
#[laravel::input]
#[derive(Debug)]
pub struct ConfirmPayoutRequest {
    /// The reference the customer presented.
    pub reference: String,
    /// The agent's code.
    pub agent_code: String,
}

/// The outcome of confirming a payout.
#[derive(Debug, Serialize)]
pub struct PayoutResponse {
    /// The payout identifier.
    pub id: String,
    /// The reference.
    pub reference: String,
    /// Where the payout stands.
    pub status: String,
    /// The amount handed over.
    pub amount: String,
}

/// A payout waiting to be collected.
#[derive(Debug, Serialize)]
pub struct PendingPayout {
    /// The reference the customer presents.
    pub reference: String,
    /// The amount to hand over.
    pub amount: String,
    /// The customer's mobile number.
    pub customer_phone: String,
}

fn check_partner_key(state: &Wallet, headers: &HeaderMap) -> Result<(), ServerError> {
    let expected = state.config.partner_key.as_deref();
    let provided = headers.get(PARTNER_KEY_HEADER).and_then(|value| value.to_str().ok());

    if expected.is_none() || provided != expected {
        return Err(LeosError::Unauthorized("the partner key is missing or wrong".to_string()).into());
    }
    Ok(())
}

/// `POST /v1/partner/agents/cash-in`
pub async fn issue_cash_in(
    state: Inject<Wallet>,
    headers: HeaderMap,
    Json(request): Json<CashInRequest>,
) -> Result<Json<VoucherResponse>, ServerError> {
    check_partner_key(&state, &headers)?;

    let phone = PhoneNumber::parse(&request.phone).map_err(|e| LeosError::InvalidPhoneNumber(e.to_string()))?;

    let amount = Money::parse(&request.amount).map_err(|e| LeosError::InvalidAmount(e.to_string()))?;
    if !amount.is_positive() {
        return Err(LeosError::InvalidAmount("the amount must be greater than zero".to_string()).into());
    }

    let mut tx = state.db.begin().await?;

    let agent_code = request.agent_code.trim().to_uppercase();
    let agent = db::query!(
        &mut tx,
        "SELECT id, name, cash_balance FROM agents WHERE code = {agent_code} AND active = TRUE FOR UPDATE"
    )
    .select_one()
    .await?
    .ok_or_else(|| LeosError::NotFound("unknown agent code".to_string()))?;

    let agent_id: String = agent.try_get("id")?;
    let agent_name: String = agent.try_get("name")?;
    let cash_balance: i64 = agent.try_get("cash_balance")?;

    if cash_balance < amount.centavos() {
        return Err(LeosError::Conflict("the agent does not have enough cash".to_string()).into());
    }

    let cash_amount = amount.centavos();
    db::query!(
        &mut tx,
        "UPDATE agents SET cash_balance = cash_balance - {cash_amount} WHERE id = {agent_id}"
    )
    .update()
    .await?;

    let voucher_code = super::cash::new_voucher_code();
    let voucher_id = new_id("vch");
    db::query!(
        &mut tx,
        "INSERT INTO vouchers (id, agent_id, reference, amount, status)
         VALUES ({voucher_id}, {agent_id}, {voucher_code}, {cash_amount}, 'issued')"
    )
    .insert()
    .await?;
    tx.commit().await?;

    tracing::info!(
        agent = %agent_name,
        phone = %phone.masked(),
        amount = %amount.to_display_string(),
        "cash-in voucher issued"
    );

    Ok(Json(VoucherResponse {
        voucher_code,
        amount: amount.to_string(),
        agent_name,
        created_at: laravel::now().timestamp(),
    }))
}

/// `GET /v1/partner/agents/payouts`
pub async fn list_pending_payouts(
    state: Inject<Wallet>,
    headers: HeaderMap,
) -> Result<Json<Vec<PendingPayout>>, ServerError> {
    check_partner_key(&state, &headers)?;

    let rows = db::query!(
        state.db,
        "SELECT p.reference, p.amount, u.phone
         FROM payouts p
         JOIN wallet_users u ON u.id = p.user_id
         WHERE p.status = 'pending'
         ORDER BY p.created_at ASC"
    )
    .select()
    .await?;

    let payouts = rows
        .into_iter()
        .map(|row| {
            Ok(PendingPayout {
                reference: row.try_get("reference")?,
                amount: Money::from_centavos(row.try_get("amount")?).to_string(),
                customer_phone: row.try_get("phone")?,
            })
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(Json(payouts))
}

/// `POST /v1/partner/agents/payouts/confirm`
pub async fn confirm_payout(
    state: Inject<Wallet>,
    headers: HeaderMap,
    Json(request): Json<ConfirmPayoutRequest>,
) -> Result<Json<PayoutResponse>, ServerError> {
    check_partner_key(&state, &headers)?;

    let mut tx = state.db.begin().await?;

    let reference = request.reference.trim();
    let row = db::query!(
        &mut tx,
        "SELECT id, user_id, amount, fee, status FROM payouts WHERE reference = {reference} FOR UPDATE"
    )
    .select_one()
    .await?;

    let Some(row) = row else {
        return Err(LeosError::NotFound("no payout with that reference".to_string()).into());
    };

    let payout_id: String = row.try_get("id")?;
    let amount: i64 = row.try_get("amount")?;
    let fee: i64 = row.try_get("fee")?;
    let status: String = row.try_get("status")?;

    if status == "completed" {
        return Ok(Json(PayoutResponse {
            id: payout_id,
            reference: request.reference.trim().to_string(),
            status,
            amount: Money::from_centavos(amount - fee).to_string(),
        }));
    }

    let agent_code = request.agent_code.trim().to_uppercase();
    let agent = db::query!(
        &mut tx,
        "SELECT id, name, cash_balance FROM agents WHERE code = {agent_code} AND active = TRUE FOR UPDATE"
    )
    .select_one()
    .await?
    .ok_or_else(|| LeosError::NotFound("unknown agent code".to_string()))?;

    let agent_id: String = agent.try_get("id")?;
    let agent_name: String = agent.try_get("name")?;
    let cash_balance: i64 = agent.try_get("cash_balance")?;

    let net = amount - fee;
    if cash_balance < net {
        return Err(LeosError::Conflict("the agent does not have enough cash".to_string()).into());
    }

    // The money moves out of suspense and into the agent's pooled cash.
    ledger::post_journal(
        &mut tx,
        &PostJournal {
            id: new_id("txn"),
            tx_type: TransactionType::CashOut,
            status: TransactionStatus::Completed,
            reference: format!("PAYOUT-{}", &request.reference[..request.reference.len().min(24)]),
            memo: Some(format!("Cash out to {agent_name}")),
            metadata: serde_json::json!({ "payout": payout_id }),
            postings: vec![
                Posting {
                    account: "suspense:cash_out".to_string(),
                    direction: Direction::Debit,
                    amount: Money::from_centavos(net),
                },
                Posting {
                    account: "cash:agents".to_string(),
                    direction: Direction::Credit,
                    amount: Money::from_centavos(net),
                },
            ],
        },
    )
    .await?;

    db::query!(
        &mut tx,
        "UPDATE payouts SET status = 'completed', completed_at = now(), agent_id = {agent_id} WHERE id = {payout_id}"
    )
    .update()
    .await?;

    db::query!(
        &mut tx,
        "UPDATE agents SET cash_balance = cash_balance + {net} WHERE id = {agent_id}"
    )
    .update()
    .await?;

    // The original reservation journal is now settled.
    db::query!(
        &mut tx,
        "UPDATE journals SET status = 'completed' WHERE reference = {reference}"
    )
    .update()
    .await?;
    tx.commit().await?;

    Ok(Json(PayoutResponse {
        id: payout_id,
        reference: request.reference.trim().to_string(),
        status: "completed".to_string(),
        amount: Money::from_centavos(net).to_string(),
    }))
}

/// `POST /v1/partner/bank/topups/{reference}/confirm`
pub async fn confirm_bank_topup(
    state: Inject<Wallet>,
    headers: HeaderMap,
    Params(reference): Params<String>,
) -> Result<Json<super::topup::TopupDto>, ServerError> {
    check_partner_key(&state, &headers)?;
    super::topup::confirm_topup(&state, reference).await
}
