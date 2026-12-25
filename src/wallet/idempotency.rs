//! Idempotency: making a retried request safe.
//!
//! Mobile networks retry. If a transfer request is sent twice because the
//! first response was lost, the wallet must not move the money twice. The
//! first request to claim a key stores its response; later requests with the
//! same key replay that response instead of doing the work again.

use crate::wallet::error::ServerError;
use laravel::db;

use crate::support::wallet::error::LeosError;

/// The outcome of trying to claim an idempotency key.
pub enum Claim {
    /// The caller owns the key and should carry on.
    Fresh,
    /// The key was already used and the stored response should be replayed.
    Replay(serde_json::Value),
}

/// Claims a key for a request.
///
/// Returns [`Claim::Replay`] when the key has already been used, in which
/// case the caller must return the stored response untouched.
pub async fn claim(
    connection: &db::Connection,
    user_id: &str,
    endpoint: &str,
    key: &str,
) -> Result<Claim, ServerError> {
    let inserted = db::query!(
        connection,
        "INSERT INTO idempotency_keys (key, user_id, endpoint) VALUES ({key}, {user_id}, {endpoint})
         ON CONFLICT (user_id, endpoint, key) DO NOTHING"
    )
    .insert()
    .await?;

    if inserted.rows_affected() == 1 {
        return Ok(Claim::Fresh);
    }

    let row = db::query!(
        connection,
        "SELECT response FROM idempotency_keys WHERE user_id = {user_id} AND endpoint = {endpoint} AND key = {key}"
    )
    .select_one()
    .await?;

    let response: Option<serde_json::Value> = match row {
        Some(row) => row.try_get("response")?,
        None => None,
    };
    match response {
        Some(response) => Ok(Claim::Replay(response)),
        // The first request is still running.
        None => Err(LeosError::Conflict("an identical request is still in flight".to_string()).into()),
    }
}

/// Stores the response for a claimed key.
pub async fn store(
    connection: &db::Connection,
    user_id: &str,
    endpoint: &str,
    key: &str,
    response: &serde_json::Value,
) -> Result<(), ServerError> {
    db::query!(
        connection,
        "UPDATE idempotency_keys SET response = {response}
         WHERE user_id = {user_id} AND endpoint = {endpoint} AND key = {key}"
    )
    .update()
    .await?;
    Ok(())
}

/// Checks that an idempotency key is present and sane.
pub fn validate_key(key: &str) -> Result<(), ServerError> {
    if key.trim().is_empty() {
        return Err(LeosError::InvalidRequest("an idempotency key is required".to_string()).into());
    }
    if key.len() > 128 {
        return Err(LeosError::InvalidRequest("the idempotency key is too long".to_string()).into());
    }
    Ok(())
}
