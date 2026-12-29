//! Registration, login, PIN reset and session management.

use crate::support::wallet::error::LeosError;
use crate::support::wallet::ids::{new_id, random_otp};
use crate::support::wallet::phone::PhoneNumber;
use crate::wallet::Wallet;
use crate::wallet::auth::{LOCKOUT, MAX_PIN_ATTEMPTS, hash_code, hash_secret, hash_token, random_token, verify_secret};
use crate::wallet::error::ServerError;
use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

const PIN_SECRET_LEN: usize = 64;

#[laravel::input]
#[derive(Debug)]
pub struct StartRegistration {
    pub phone: String,
}

#[derive(Debug, Serialize)]
pub struct ChallengeResponse {
    pub challenge_id: String,
    pub expires_at: Timestamp,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dev_code: Option<String>,
}

#[laravel::input]
#[derive(Debug)]
pub struct VerifyRegistration {
    pub challenge_id: String,
    pub code: String,
    pub pin_secret: String,
}
#[laravel::input]
#[derive(Debug)]
pub struct LoginRequest {
    pub phone: String,
    pub pin_secret: String,
}
#[laravel::input]
#[derive(Debug)]
pub struct StartPinReset {
    pub phone: String,
}
#[laravel::input]
#[derive(Debug)]
pub struct VerifyPinReset {
    pub challenge_id: String,
    pub code: String,
    pub pin_secret: String,
}
#[laravel::input]
#[derive(Debug)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserDto {
    pub id: String,
    pub phone: String,
    pub display_name: Option<String>,
    pub status: String,
}
#[derive(Debug, Serialize)]
pub struct SessionResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub user: UserDto,
}

pub async fn start_registration(
    state: Inject<Wallet>,
    Json(request): Json<StartRegistration>,
) -> Result<Json<ChallengeResponse>, ServerError> {
    let phone = parse_mobile(&request.phone)?;
    let phone_raw = phone.e164();
    let existing = db::query!(
        state.db,
        "SELECT id, status FROM wallet_users WHERE phone = {phone_raw}"
    )
    .select_one()
    .await?;
    if let Some(row) = existing {
        let status: String = row.try_get("status")?;
        if status != "pending" {
            return Err(LeosError::Conflict("this number is already registered".to_string()).into());
        }
    }
    Ok(Json(create_challenge(&state, &phone, "registration").await?))
}

pub async fn verify_registration(
    state: Inject<Wallet>,
    Json(request): Json<VerifyRegistration>,
) -> Result<Json<SessionResponse>, ServerError> {
    validate_pin_secret(&request.pin_secret)?;
    let phone = consume_challenge(&state, &request.challenge_id, &request.code, "registration").await?;
    let phone_raw = phone.e164();
    let (verifier, salt) = hash_secret(&request.pin_secret)?;
    let mut tx = state.db.begin().await?;
    let existing = db::query!(
        &mut tx,
        "SELECT id, status FROM wallet_users WHERE phone = {phone_raw} FOR UPDATE"
    )
    .select_one()
    .await?;
    let user_id = match existing {
        Some(row) => {
            let status: String = row.try_get("status")?;
            if status == "active" {
                return Err(LeosError::Conflict("this number is already registered".to_string()).into());
            }
            row.try_get::<String>("id")?
        }
        None => {
            let id = new_id("usr");
            db::query!(&mut tx, "INSERT INTO wallet_users (id, phone, status, pin_verifier, pin_salt) VALUES ({id}, {phone_raw}, 'pending', '', '')").insert().await?;
            id
        }
    };
    db::query!(&mut tx, "UPDATE wallet_users SET pin_verifier = {verifier}, pin_salt = {salt}, status = 'active', failed_attempts = 0, locked_until = NULL, updated_at = now() WHERE id = {user_id}").update().await?;
    let account_id = format!("user:{user_id}");
    db::query!(&mut tx, "INSERT INTO accounts (id, kind, owner_user_id) VALUES ({account_id}, 'user_wallet', {user_id}) ON CONFLICT (id) DO NOTHING").insert().await?;
    db::query!(&mut tx, "INSERT INTO account_balances (account_id, balance, allow_negative) VALUES ({account_id}, 0, FALSE) ON CONFLICT (account_id) DO NOTHING").insert().await?;
    tx.commit().await?;
    issue_session(&state, &user_id, None).await.map(Json)
}

pub async fn login(
    state: Inject<Wallet>,
    Json(request): Json<LoginRequest>,
) -> Result<Json<SessionResponse>, ServerError> {
    let phone = parse_mobile(&request.phone)?;
    let phone_raw = phone.e164();
    let row = db::query!(
        state.db,
        "SELECT id, pin_verifier, failed_attempts, locked_until, status FROM wallet_users WHERE phone = {phone_raw}"
    )
    .select_one()
    .await?;
    let Some(row) = row else {
        verify_secret(&request.pin_secret, DUMMY_VERIFIER);
        return Err(LeosError::Unauthorized("invalid credentials".to_string()).into());
    };
    let status: String = row.try_get("status")?;
    if status != "active" {
        return Err(LeosError::Forbidden(format!("account is {status}")).into());
    }
    let locked_until: Option<Timestamp> = row.try_get("locked_until")?;
    if locked_until.is_some_and(|until| until > laravel::now().timestamp()) {
        return Err(LeosError::Locked("too many incorrect attempts, try again later".to_string()).into());
    }
    let user_id: String = row.try_get("id")?;
    let verifier: String = row.try_get("pin_verifier")?;
    if !verify_secret(&request.pin_secret, &verifier) {
        let failed: i32 = row.try_get("failed_attempts")?;
        let attempts = failed + 1;
        let lock = attempts >= MAX_PIN_ATTEMPTS;
        let locked_until = if lock {
            Some(laravel::now().timestamp().plus(LOCKOUT.num_seconds().seconds()))
        } else {
            None
        };
        db::query!(state.db, "UPDATE wallet_users SET failed_attempts = {attempts}, locked_until = {locked_until}, updated_at = now() WHERE id = {user_id}").update().await?;
        if lock {
            return Err(LeosError::Locked("too many incorrect attempts, try again later".to_string()).into());
        }
        return Err(LeosError::Unauthorized("invalid credentials".to_string()).into());
    }
    db::query!(
        state.db,
        "UPDATE wallet_users SET failed_attempts = 0, locked_until = NULL, updated_at = now() WHERE id = {user_id}"
    )
    .update()
    .await?;
    issue_session(&state, &user_id, None).await.map(Json)
}

pub async fn start_pin_reset(
    state: Inject<Wallet>,
    Json(request): Json<StartPinReset>,
) -> Result<Json<ChallengeResponse>, ServerError> {
    let phone = parse_mobile(&request.phone)?;
    let phone_raw = phone.e164();
    if db::query!(state.db, "SELECT id FROM wallet_users WHERE phone = {phone_raw}")
        .select_one()
        .await?
        .is_none()
    {
        return Err(LeosError::NotFound("no wallet for that number".to_string()).into());
    }
    Ok(Json(create_challenge(&state, &phone, "pin_reset").await?))
}

pub async fn verify_pin_reset(
    state: Inject<Wallet>,
    Json(request): Json<VerifyPinReset>,
) -> Result<Json<SessionResponse>, ServerError> {
    validate_pin_secret(&request.pin_secret)?;
    let phone = consume_challenge(&state, &request.challenge_id, &request.code, "pin_reset").await?;
    let phone_raw = phone.e164();
    let row = db::query!(state.db, "SELECT id FROM wallet_users WHERE phone = {phone_raw}")
        .select_one()
        .await?;
    let row = row.ok_or_else(|| LeosError::NotFound("no wallet for that number".to_string()))?;
    let user_id: String = row.try_get("id")?;
    let (verifier, salt) = hash_secret(&request.pin_secret)?;
    state.db.transaction(async |tx| {
        db::query!(tx, "UPDATE wallet_users SET pin_verifier = {verifier}, pin_salt = {salt}, failed_attempts = 0, locked_until = NULL, updated_at = now() WHERE id = {user_id}").update().await?;
        db::query!(tx, "UPDATE wallet_sessions SET revoked_at = now() WHERE user_id = {user_id} AND revoked_at IS NULL").update().await?;
        Ok(())
    }).await?;
    issue_session(&state, &user_id, None).await.map(Json)
}

pub async fn refresh(
    state: Inject<Wallet>,
    Json(request): Json<RefreshRequest>,
) -> Result<Json<SessionResponse>, ServerError> {
    let refresh_hash = hash_token(&request.refresh_token);
    let row = db::query!(
        state.db,
        "SELECT id, user_id, expires_at, revoked_at FROM wallet_sessions WHERE refresh_hash = {refresh_hash}"
    )
    .select_one()
    .await?;
    let Some(row) = row else {
        return Err(LeosError::Unauthorized("unknown refresh token".to_string()).into());
    };
    let revoked_at: Option<Timestamp> = row.try_get("revoked_at")?;
    if revoked_at.is_some() {
        return Err(LeosError::Unauthorized("session has been revoked".to_string()).into());
    }
    let expires_at: Timestamp = row.try_get("expires_at")?;
    if expires_at <= laravel::now().timestamp() {
        return Err(LeosError::Unauthorized("session has expired".to_string()).into());
    }
    let user_id: String = row.try_get("user_id")?;
    let old_session_id: String = row.try_get("id")?;
    let access_token = random_token();
    let refresh_token = random_token();
    let access_hash = hash_token(&access_token);
    let new_refresh_hash = hash_token(&refresh_token);
    let expires_at = laravel::now()
        .timestamp()
        .plus((state.config.session_ttl_seconds as i64).seconds());
    db::query!(state.db, "UPDATE wallet_sessions SET id = {access_hash}, refresh_hash = {new_refresh_hash}, expires_at = {expires_at} WHERE id = {old_session_id}").update().await?;
    let user = load_user(&state, &user_id).await?;
    Ok(Json(SessionResponse {
        access_token,
        refresh_token,
        expires_in: state.config.session_ttl_seconds as i64,
        user,
    }))
}

pub async fn logout(
    state: Inject<Wallet>,
    user: crate::wallet::auth::AuthUser,
) -> Result<Json<serde_json::Value>, ServerError> {
    let session_id = user.session_id;
    db::query!(
        state.db,
        "UPDATE wallet_sessions SET revoked_at = now() WHERE id = {session_id}"
    )
    .update()
    .await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

fn parse_mobile(raw: &str) -> Result<PhoneNumber, ServerError> {
    let phone = PhoneNumber::parse(raw).map_err(|e| LeosError::InvalidPhoneNumber(e.to_string()))?;
    if !phone.is_mobile() {
        return Err(
            LeosError::InvalidPhoneNumber("Leos wallets are registered with a mobile number".to_string()).into(),
        );
    }
    Ok(phone)
}

pub fn validate_pin_secret(secret: &str) -> Result<(), ServerError> {
    if secret.len() != PIN_SECRET_LEN || !secret.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(LeosError::InvalidPin("the PIN secret is malformed".to_string()).into());
    }
    Ok(())
}

async fn create_challenge(
    state: &Wallet,
    phone: &PhoneNumber,
    purpose: &str,
) -> Result<ChallengeResponse, ServerError> {
    let code = random_otp(crate::support::wallet::policy::OTP_LEN);
    let challenge_id = new_id("chl");
    let expires_at = laravel::now()
        .timestamp()
        .plus((state.config.otp_ttl_seconds as i64).seconds());
    let phone_raw = phone.e164();
    let code_hash = hash_code(&code);
    db::query!(state.db, "INSERT INTO auth_challenges (id, phone, code_hash, purpose, expires_at) VALUES ({challenge_id}, {phone_raw}, {code_hash}, {purpose}, {expires_at})").insert().await?;
    tracing::info!(challenge = %challenge_id, phone = %phone.masked(), purpose, "one-time passcode issued");
    if state.config.dev_mode {
        tracing::info!(code, "development one-time passcode");
    }
    Ok(ChallengeResponse {
        challenge_id,
        expires_at,
        dev_code: state.config.dev_mode.then_some(code),
    })
}

async fn consume_challenge(
    state: &Wallet,
    challenge_id: &str,
    code: &str,
    purpose: &str,
) -> Result<PhoneNumber, ServerError> {
    let row = db::query!(state.db, "SELECT phone, code_hash, purpose, attempts, expires_at, consumed_at FROM auth_challenges WHERE id = {challenge_id}").select_one().await?;
    let Some(row) = row else {
        return Err(LeosError::NotFound("unknown challenge".to_string()).into());
    };
    let stored_purpose: String = row.try_get("purpose")?;
    if stored_purpose != purpose {
        return Err(LeosError::InvalidOtp.into());
    }
    let consumed_at: Option<Timestamp> = row.try_get("consumed_at")?;
    if consumed_at.is_some() {
        return Err(LeosError::InvalidOtp.into());
    }
    let expires_at: Timestamp = row.try_get("expires_at")?;
    if expires_at <= laravel::now().timestamp() {
        return Err(LeosError::InvalidOtp.into());
    }
    let attempts: i32 = row.try_get("attempts")?;
    if attempts >= 5 {
        return Err(LeosError::Locked("too many incorrect codes".to_string()).into());
    }
    let stored_hash: String = row.try_get("code_hash")?;
    if !constant_time_eq(&stored_hash, &hash_code(code)) {
        db::query!(
            state.db,
            "UPDATE auth_challenges SET attempts = attempts + 1 WHERE id = {challenge_id}"
        )
        .update()
        .await?;
        return Err(LeosError::InvalidOtp.into());
    }
    let consumed = db::query!(
        state.db,
        "UPDATE auth_challenges SET consumed_at = now() WHERE id = {challenge_id}
         AND consumed_at IS NULL AND expires_at > now() AND attempts < 5"
    )
    .update()
    .await?;
    if consumed == 0 {
        return Err(LeosError::InvalidOtp.into());
    }
    let phone_raw: String = row.try_get("phone")?;
    PhoneNumber::parse(&phone_raw)
        .map_err(|e| LeosError::Internal(format!("stored phone number is invalid: {e}")).into())
}

pub async fn issue_session(
    state: &Wallet,
    user_id: &str,
    device_label: Option<String>,
) -> Result<SessionResponse, ServerError> {
    let access_token = random_token();
    let refresh_token = random_token();
    let access_hash = hash_token(&access_token);
    let refresh_hash = hash_token(&refresh_token);
    let expires_at = laravel::now()
        .timestamp()
        .plus((state.config.session_ttl_seconds as i64).seconds());
    db::query!(state.db, "INSERT INTO wallet_sessions (id, user_id, refresh_hash, device_label, expires_at) VALUES ({access_hash}, {user_id}, {refresh_hash}, {device_label}, {expires_at})").insert().await?;
    let user = load_user(state, user_id).await?;
    Ok(SessionResponse {
        access_token,
        refresh_token,
        expires_in: state.config.session_ttl_seconds as i64,
        user,
    })
}

pub async fn load_user(state: &Wallet, user_id: &str) -> Result<UserDto, ServerError> {
    let row = db::query!(
        state.db,
        "SELECT id, phone, display_name, status FROM wallet_users WHERE id = {user_id}"
    )
    .select_one()
    .await?;
    let row = row.ok_or_else(|| LeosError::NotFound("user not found".to_string()))?;
    Ok(UserDto {
        id: row.try_get("id")?,
        phone: row.try_get("phone")?,
        display_name: row.try_get("display_name")?,
        status: row.try_get("status")?,
    })
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.bytes().zip(right.bytes()) {
        difference |= a ^ b;
    }
    difference == 0
}

const DUMMY_VERIFIER: &str = "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$Ry9J0Yy0lW2jL3VwQ0h6bFZ2Y3R0eXc";

pub async fn verify_pin(state: &Wallet, user_id: &str, pin_secret: &str) -> Result<(), ServerError> {
    let row = db::query!(
        state.db,
        "SELECT pin_verifier, failed_attempts, locked_until FROM wallet_users WHERE id = {user_id}"
    )
    .select_one()
    .await?;
    let Some(row) = row else {
        return Err(LeosError::Unauthorized("invalid credentials".to_string()).into());
    };
    let locked_until: Option<Timestamp> = row.try_get("locked_until")?;
    if locked_until.is_some_and(|until| until > laravel::now().timestamp()) {
        return Err(LeosError::Locked("too many incorrect attempts, try again later".to_string()).into());
    }
    let verifier: String = row.try_get("pin_verifier")?;
    if !verify_secret(pin_secret, &verifier) {
        let failed: i32 = row.try_get("failed_attempts")?;
        let attempts = failed + 1;
        let lock = attempts >= MAX_PIN_ATTEMPTS;
        let locked_until = if lock {
            Some(laravel::now().timestamp().plus(LOCKOUT.num_seconds().seconds()))
        } else {
            None
        };
        db::query!(state.db, "UPDATE wallet_users SET failed_attempts = {attempts}, locked_until = {locked_until}, updated_at = now() WHERE id = {user_id}").update().await?;
        if lock {
            return Err(LeosError::Locked("too many incorrect attempts, try again later".to_string()).into());
        }
        return Err(LeosError::Unauthorized("incorrect PIN".to_string()).into());
    }
    db::query!(
        state.db,
        "UPDATE wallet_users SET failed_attempts = 0, locked_until = NULL, updated_at = now() WHERE id = {user_id}"
    )
    .update()
    .await?;
    Ok(())
}
