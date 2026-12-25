//! The ledger: posting journals, balances and limits.
//!
//! Every unit that moves is written as a journal of postings that balances.
//! A journal is posted inside a database transaction together with the
//! balance updates it causes, and the `account_balances` table carries a
//! `balance >= 0` constraint so the wallet cannot go negative even if a
//! caller forgets to check.

use crate::wallet::error::ServerError;
use chrono::{DateTime, Datelike, Duration, Utc};
use laravel::db::{self, Connection, Transaction};
use laravel::time::Timestamp;
use std::collections::{HashMap, HashSet};

use crate::support::wallet::error::LeosError;
use crate::support::wallet::ledger::{Direction, Journal, Posting, TransactionStatus, TransactionType};

/// The Philippines is a fixed eight hours ahead of UTC and does not observe
/// daylight saving, so limits can be computed against Manila days without a
/// timezone database.
const MANILA_OFFSET: Duration = Duration::hours(8);

/// A journal to be posted.
#[derive(Debug, Clone)]
pub struct PostJournal {
    /// The journal identifier.
    pub id: String,
    /// What kind of transaction this is.
    pub tx_type: TransactionType,
    /// Where the transaction stands.
    pub status: TransactionStatus,
    /// The reference shown to both parties.
    pub reference: String,
    /// A human readable note.
    pub memo: Option<String>,
    /// Structured details, kept for reconciliation.
    pub metadata: serde_json::Value,
    /// The postings that make up the journal.
    pub postings: Vec<Posting>,
}

/// The ledger account of a user.
pub fn user_account(user_id: &str) -> String {
    format!("user:{user_id}")
}

/// Works out the kind of a ledger account from its identifier.
fn account_kind(account_id: &str) -> &'static str {
    if account_id.starts_with("user:") {
        "user_wallet"
    } else if account_id.starts_with("cash:agents") {
        "agent_cash"
    } else if account_id.starts_with("cash:bank") {
        "bank_funding"
    } else if account_id.starts_with("fee:") {
        "platform_fee"
    } else if account_id.starts_with("platform:") {
        "equity"
    } else {
        "merchant"
    }
}

/// Creates the ledger account for a user if it does not exist yet.
pub async fn ensure_user_account(tx: &mut Transaction<'_>, user_id: &str) -> Result<(), ServerError> {
    let account_id = user_account(user_id);
    db::query!(
        tx,
        "INSERT INTO accounts (id, kind, owner_user_id) VALUES ({account_id}, 'user_wallet', {user_id})
         ON CONFLICT (id) DO NOTHING",
    )
    .insert()
    .await?;

    db::query!(
        tx,
        "INSERT INTO account_balances (account_id, balance, allow_negative)
         VALUES ({account_id}, 0, FALSE)
         ON CONFLICT (account_id) DO NOTHING",
    )
    .insert()
    .await?;

    Ok(())
}

/// Posts a balanced journal and updates the balances it touches.
///
/// The whole thing runs inside the caller's transaction so the journal and
/// the balances move together or not at all.
pub async fn post_journal(tx: &mut Transaction<'_>, input: &PostJournal) -> Result<(), ServerError> {
    // A journal that does not balance is a programming error, and it must
    // never reach the database.
    let journal = Journal::new(input.postings.clone())?;

    let tx_type = tx_type_label(input.tx_type);
    let status = tx_status_label(input.status);
    db::query!(
        tx,
        "INSERT INTO journals (id, tx_type, status, reference, memo, metadata)
         VALUES ({input.id}, {tx_type}, {status}, {input.reference}, {input.memo}, {input.metadata})",
    )
    .insert()
    .await?;

    // Make sure every account involved exists, and take its balance row.
    let mut account_ids: Vec<String> = journal.postings.iter().map(|posting| posting.account.clone()).collect();
    account_ids.sort();
    account_ids.dedup();

    for account_id in &account_ids {
        let kind = account_kind(account_id);
        let allow_negative = kind != "user_wallet";
        db::query!(
            tx,
            "INSERT INTO accounts (id, kind) VALUES ({account_id}, {kind}) ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;

        db::query!(
            tx,
            "INSERT INTO account_balances (account_id, balance, allow_negative)
             VALUES ({account_id}, 0, {allow_negative})
             ON CONFLICT (account_id) DO NOTHING",
        )
        .insert()
        .await?;
    }

    // Lock the balance rows in a fixed order. Two transfers crossing over
    // each other would otherwise be able to deadlock.
    let locked = db::query!(
        tx,
        "SELECT account_id, balance, allow_negative FROM account_balances
         WHERE account_id IN ({...account_ids}) ORDER BY account_id FOR UPDATE",
    )
    .select()
    .await?;

    let mut balances: std::collections::HashMap<String, i64> = HashMap::new();
    let mut protected: std::collections::HashSet<String> = HashSet::new();

    for row in locked {
        let account_id: String = row.try_get("account_id")?;
        balances.insert(account_id.clone(), row.try_get::<i64>("balance")?);
        if !row.try_get::<bool>("allow_negative")? {
            protected.insert(account_id);
        }
    }

    for posting in &journal.postings {
        let signed = match posting.direction {
            Direction::Debit => -posting.amount.centavos(),
            Direction::Credit => posting.amount.centavos(),
        };
        let current = balances.get(&posting.account).copied().unwrap_or(0);
        let updated = current + signed;
        // A customer wallet must never go negative. System accounts are
        // allowed to, because their balances represent money the platform
        // holds rather than money it owes.
        if updated < 0 && protected.contains(&posting.account) {
            return Err(LeosError::InsufficientFunds.into());
        }
        balances.insert(posting.account.clone(), updated);
    }

    for (account_id, balance) in &balances {
        db::query!(
            tx,
            "UPDATE account_balances SET balance = {balance}, updated_at = now() WHERE account_id = {account_id}"
        )
        .update()
        .await?;
    }

    for posting in &journal.postings {
        let direction = direction_label(posting.direction);
        let amount = posting.amount.centavos();
        db::query!(
            tx,
            "INSERT INTO postings (journal_id, account_id, direction, amount)
             VALUES ({input.id}, {posting.account}, {direction}, {amount})",
        )
        .insert()
        .await?;
    }

    Ok(())
}

/// The total debited from an account since a point in time, in centavos.
///
/// This is what daily and monthly limits are measured against.
pub async fn outgoing_since(
    executor: &mut Connection,
    account_id: &str,
    since: DateTime<Utc>,
) -> Result<i64, ServerError> {
    let since: Timestamp = since
        .to_rfc3339()
        .parse()
        .map_err(|error| LeosError::Internal(format!("invalid ledger timestamp: {error}")))?;
    let row = db::query!(
        executor,
        "SELECT COALESCE(SUM(p.amount), 0)::bigint AS total
         FROM postings p
         JOIN journals j ON j.id = p.journal_id
         WHERE p.account_id = {account_id}
           AND p.direction = 'debit'
           AND j.status IN ('completed', 'pending')
           AND j.created_at >= {since}",
    )
    .select_one()
    .await?
    .expect("aggregate query returns a row");

    Ok(row.try_get("total")?)
}

/// The start of the current Manila day.
pub fn manila_day_start(now: DateTime<Utc>) -> DateTime<Utc> {
    let local = now + MANILA_OFFSET;
    let day = local.date_naive();
    let start_local = day.and_hms_opt(0, 0, 0).expect("midnight is a valid time");
    start_local.and_utc() - MANILA_OFFSET
}

/// The start of the current Manila calendar month.
pub fn manila_month_start(now: DateTime<Utc>) -> DateTime<Utc> {
    let local = now + MANILA_OFFSET;
    let first = local.date_naive().with_day(1).expect("day 1 exists");
    let start_local = first.and_hms_opt(0, 0, 0).expect("midnight is a valid time");
    start_local.and_utc() - MANILA_OFFSET
}

/// The label stored for a transaction type.
pub fn tx_type_label(tx_type: TransactionType) -> &'static str {
    match tx_type {
        TransactionType::Transfer => "transfer",
        TransactionType::CashIn => "cash_in",
        TransactionType::CashOut => "cash_out",
        TransactionType::MerchantPay => "merchant_pay",
        TransactionType::TopUp => "top_up",
        TransactionType::Fee => "fee",
        TransactionType::Reversal => "reversal",
    }
}

/// The label stored for a transaction status.
pub fn tx_status_label(status: TransactionStatus) -> &'static str {
    match status {
        TransactionStatus::Pending => "pending",
        TransactionStatus::Completed => "completed",
        TransactionStatus::Failed => "failed",
        TransactionStatus::Reversed => "reversed",
    }
}

/// The label stored for a posting direction.
fn direction_label(direction: Direction) -> &'static str {
    match direction {
        Direction::Debit => "debit",
        Direction::Credit => "credit",
    }
}

/// Parses a stored transaction type.
pub fn parse_tx_type(label: &str) -> Result<TransactionType, ServerError> {
    Ok(match label {
        "transfer" => TransactionType::Transfer,
        "cash_in" => TransactionType::CashIn,
        "cash_out" => TransactionType::CashOut,
        "merchant_pay" => TransactionType::MerchantPay,
        "top_up" => TransactionType::TopUp,
        "fee" => TransactionType::Fee,
        "reversal" => TransactionType::Reversal,
        other => {
            return Err(LeosError::Internal(format!("unknown transaction type {other}")).into());
        }
    })
}

/// Parses a stored transaction status.
pub fn parse_tx_status(label: &str) -> Result<TransactionStatus, ServerError> {
    Ok(match label {
        "pending" => TransactionStatus::Pending,
        "completed" => TransactionStatus::Completed,
        "failed" => TransactionStatus::Failed,
        "reversed" => TransactionStatus::Reversed,
        other => {
            return Err(LeosError::Internal(format!("unknown transaction status {other}")).into());
        }
    })
}
