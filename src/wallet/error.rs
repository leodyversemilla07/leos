//! Turning wallet errors into HTTP responses.
//!
//! The server owns a small error type of its own. `LeosError` lives in
//! the shared wallet support module, which has no opinion about HTTP, so the wrapping type is
//! what carries the status code.

use laravel::http::{IntoResponse, Json, Response, StatusCode};
use serde::Serialize;

use crate::support::wallet::error::LeosError;

/// The error type every handler returns.
#[derive(Debug)]
pub struct ServerError(LeosError);

impl std::fmt::Display for ServerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for ServerError {}

impl From<LeosError> for ServerError {
    fn from(error: LeosError) -> Self {
        Self(error)
    }
}

impl From<laravel::Error> for ServerError {
    fn from(error: laravel::Error) -> Self {
        if laravel::db::is_check_violation(&error) {
            return Self(LeosError::InsufficientFunds);
        }

        tracing::error!(error = %error, "wallet service error");
        Self(LeosError::Internal("wallet service unavailable".to_string()))
    }
}

/// The body returned for any failed request.
#[derive(Debug, Serialize)]
pub struct ErrorBody {
    /// The failing part of the request.
    pub error: ErrorDetail,
}

/// The detail of a failure.
#[derive(Debug, Serialize)]
pub struct ErrorDetail {
    /// A stable, machine readable code.
    pub code: &'static str,
    /// A human readable message.
    pub message: String,
    /// Whether the client should try again.
    pub retryable: bool,
}

impl laravel::axum::response::IntoResponse for ServerError {
    fn into_response(self) -> laravel::axum::response::Response {
        IntoResponse::into_response(self).into_http()
    }
}

impl IntoResponse for ServerError {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.0.http_status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let body = ErrorBody {
            error: ErrorDetail {
                code: self.0.code(),
                message: self.0.to_string(),
                retryable: self.0.is_retryable(),
            },
        };
        (status, Json(body)).into_response()
    }
}
