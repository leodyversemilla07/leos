//! QR pay: paying a merchant by scanning their QR code.

use crate::wallet::error::ServerError;
use laravel::db;
use laravel::prelude::*;

use serde::Serialize;

use crate::support::wallet::error::LeosError;
use crate::support::wallet::ids::{new_id, new_reference};
use crate::support::wallet::ledger::{Direction, Posting, TransactionStatus, TransactionType};
use crate::support::wallet::money::Money;
use crate::support::wallet::policy::WalletPolicy;
use crate::support::wallet::qr::MerchantQr;

use super::account::TransactionDto;
use super::auth::verify_pin;
use crate::wallet::Wallet;
use crate::wallet::auth::AuthUser;
use crate::wallet::idempotency::{self, Claim};
use crate::wallet::ledger::{self, PostJournal};

/// The endpoint identifier used for idempotency keys.
const ENDPOINT: &str = "merchant_pay";

/// A merchant that accepts Leos payments.
#[derive(Debug, Serialize)]
pub struct MerchantDto {
    /// The merchant identifier.
    pub id: String,
    /// The trading name.
    pub name: String,
    /// Where the merchant is.
    pub city: String,
    /// The QR payload the merchant prints.
    pub qr_payload: String,
}

/// The list of merchants.
#[derive(Debug, Serialize)]
pub struct MerchantList {
    /// The merchants.
    pub merchants: Vec<MerchantDto>,
}

/// A request to pay a merchant.
#[laravel::input]
#[derive(Debug)]
pub struct PayRequest {
    /// The scanned QR payload.
    pub qr_payload: String,
    /// The amount, when the QR does not carry one.
    pub amount: Option<String>,
    /// A key that makes a retried request safe.
    pub idempotency_key: String,
    /// The PIN secret derived on the device.
    pub pin_secret: String,
}

/// `GET /v1/merchants`
pub async fn list_merchants(state: Inject<Wallet>) -> Result<Json<MerchantList>, ServerError> {
    let rows = db::query!(
        state.db,
        "SELECT id, name, city, qr_payload FROM merchants WHERE active = TRUE ORDER BY name"
    )
    .select()
    .await?;
    let merchants = rows
        .into_iter()
        .map(|row| {
            Ok(MerchantDto {
                id: row.try_get("id")?,
                name: row.try_get("name")?,
                city: row.try_get("city")?,
                qr_payload: row.try_get("qr_payload")?,
            })
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(Json(MerchantList { merchants }))
}

/// `POST /v1/merchants/pay`
pub async fn pay(
    state: Inject<Wallet>,
    user: AuthUser,
    Json(request): Json<PayRequest>,
) -> Result<Json<TransactionDto>, ServerError> {
    idempotency::validate_key(&request.idempotency_key)?;

    match idempotency::claim(&state.db, &user.user_id, ENDPOINT, &request.idempotency_key).await? {
        Claim::Replay(response) => {
            return serde_json::from_value(response)
                .map(Json)
                .map_err(|e| LeosError::Internal(format!("stored response is unusable: {e}")).into());
        }
        Claim::Fresh => {}
    }

    verify_pin(&state, &user.user_id, &request.pin_secret).await?;

    let qr = MerchantQr::from_payload(&request.qr_payload).map_err(|e| LeosError::InvalidQr(e.to_string()))?;

    if !qr.is_supported_currency() {
        return Err(LeosError::InvalidQr("that QR code is not in Leos Credits".to_string()).into());
    }

    // The amount comes from the QR when the merchant fixed one, and from the
    // customer otherwise.
    let amount = match (qr.amount, request.amount.as_deref()) {
        (Some(fixed), Some(requested)) => {
            let requested = Money::parse(requested).map_err(|e| LeosError::InvalidAmount(e.to_string()))?;
            if requested != fixed {
                return Err(LeosError::InvalidAmount("the amount does not match the QR code".to_string()).into());
            }
            fixed
        }
        (Some(fixed), None) => fixed,
        (None, Some(requested)) => Money::parse(requested).map_err(|e| LeosError::InvalidAmount(e.to_string()))?,
        (None, None) => {
            return Err(LeosError::InvalidAmount("the QR code does not carry an amount".to_string()).into());
        }
    };

    if !amount.is_positive() {
        return Err(LeosError::InvalidAmount("the amount must be greater than zero".to_string()).into());
    }

    let policy = WalletPolicy::default();
    if amount > policy.max_transfer {
        return Err(LeosError::LimitExceeded(format!(
            "a single payment cannot be more than {}",
            policy.max_transfer.to_display_string()
        ))
        .into());
    }

    // Find the merchant. The QR may carry the merchant id directly, or the
    // payload may match one a merchant registered.
    let merchant = find_merchant(&state, &qr, &request.qr_payload).await?;

    let fee = policy.merchant_pay_fee;
    let (net, fee) = amount
        .split_fee(fee)
        .ok_or_else(|| LeosError::Internal("the fee exceeds the amount".to_string()))?;

    let journal_id = new_id("txn");
    let reference = new_reference();

    let mut postings = vec![
        Posting {
            account: ledger::user_account(&user.user_id),
            direction: Direction::Debit,
            amount,
        },
        Posting {
            account: format!("merchant:{}", merchant.0),
            direction: Direction::Credit,
            amount: net,
        },
    ];
    if !fee.is_zero() {
        postings.push(Posting {
            account: "fee:merchant".to_string(),
            direction: Direction::Credit,
            amount: fee,
        });
    }

    let merchant_id = &merchant.0;
    let merchant_name = &merchant.1;
    let fee_centavos = fee.centavos();
    let mut tx = state.db.begin().await?;
    ledger::post_journal(
        &mut tx,
        &PostJournal {
            id: journal_id.clone(),
            tx_type: TransactionType::MerchantPay,
            status: TransactionStatus::Completed,
            reference: reference.clone(),
            memo: qr.merchant_name.clone(),
            metadata: serde_json::json!({
                "merchant_id": merchant_id,
                "merchant_name": merchant_name,
                "fee": fee_centavos,
            }),
            postings,
        },
    )
    .await?;
    tx.commit().await?;

    let response = TransactionDto {
        id: journal_id,
        transaction_type: "merchant_pay".to_string(),
        status: "completed".to_string(),
        amount: amount.to_string(),
        fee: fee.to_string(),
        reference,
        direction: "out".to_string(),
        counterparty_phone: None,
        counterparty_name: Some(merchant.1),
        note: qr.merchant_name,
        created_at: laravel::now().timestamp(),
    };

    let payload =
        serde_json::to_value(&response).map_err(|e| LeosError::Internal(format!("could not encode response: {e}")))?;
    idempotency::store(&state.db, &user.user_id, ENDPOINT, &request.idempotency_key, &payload).await?;

    Ok(Json(response))
}

/// Resolves a scanned QR to a registered merchant.
///
/// Returns the merchant identifier and name.
async fn find_merchant(state: &Wallet, qr: &MerchantQr, raw_payload: &str) -> Result<(String, String), ServerError> {
    if let Some(merchant_id) = qr.merchant_id()
        && let Some(row) = db::query!(
            state.db,
            "SELECT id, name FROM merchants WHERE id = {merchant_id} AND active = TRUE"
        )
        .select_one()
        .await?
    {
        return Ok((row.try_get("id")?, row.try_get("name")?));
    }

    let payload = raw_payload.trim();
    let row = db::query!(
        state.db,
        "SELECT id, name FROM merchants WHERE qr_payload = {payload} AND active = TRUE"
    )
    .select_one()
    .await?;

    match row {
        Some(row) => Ok((row.try_get("id")?, row.try_get("name")?)),
        None => Err(LeosError::NotFound("that merchant does not accept Leos payments".to_string()).into()),
    }
}
