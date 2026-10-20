use crate::domain::DomainError;
use crate::ledger::LedgerError;
use crate::storage::StorageError;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

#[derive(Serialize)]
pub struct ApiErrorResponse {
    pub error: String,
    pub message: String,
    pub mode: &'static str,
}

impl ApiErrorResponse {
    pub fn new(error: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            error: error.into(),
            message: message.into(),
            mode: "sandbox",
        }
    }
}

pub enum ApiError {
    BadRequest(String),
    NotFound(String),
    Conflict(String),
    Unprocessable(String),
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, err_type, msg) = match self {
            ApiError::BadRequest(msg) => (StatusCode::BAD_REQUEST, "BAD_REQUEST", msg),
            ApiError::NotFound(msg) => (StatusCode::NOT_FOUND, "NOT_FOUND", msg),
            ApiError::Conflict(msg) => (StatusCode::CONFLICT, "CONFLICT", msg),
            ApiError::Unprocessable(msg) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "UNPROCESSABLE_ENTITY",
                msg,
            ),
            ApiError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", msg),
        };

        let body = Json(ApiErrorResponse::new(err_type, msg));
        (status, body).into_response()
    }
}

impl From<StorageError> for ApiError {
    fn from(err: StorageError) -> Self {
        match err {
            StorageError::NotFound(msg) => ApiError::NotFound(msg),
            StorageError::IdempotencyPayloadMismatch { key } => ApiError::Conflict(format!(
                "Idempotency conflict: key '{key}' was already processed with different payload"
            )),
            StorageError::IdempotencyInFlight { key } => ApiError::Conflict(format!(
                "Idempotency conflict: request for key '{key}' is currently in-flight"
            )),
            StorageError::Domain(DomainError::InvalidTransition { from, to }) => {
                ApiError::Conflict(format!("Invalid state transition from {from:?} to {to:?}"))
            }
            StorageError::Domain(DomainError::ValidationError(msg))
            | StorageError::Domain(DomainError::InvalidAmount(msg)) => ApiError::BadRequest(msg),
            StorageError::Ledger(LedgerError::AccountNotFound(msg)) => ApiError::NotFound(msg),
            StorageError::Ledger(l_err) => ApiError::Unprocessable(l_err.to_string()),
            StorageError::ConstraintViolation(msg) => ApiError::BadRequest(msg),
            StorageError::Database(db_err) => ApiError::Internal(db_err.to_string()),
            StorageError::Domain(other) => ApiError::BadRequest(other.to_string()),
        }
    }
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::InvalidTransition { from, to } => {
                ApiError::Conflict(format!("Invalid state transition from {from:?} to {to:?}"))
            }
            DomainError::ValidationError(msg) | DomainError::InvalidAmount(msg) => {
                ApiError::BadRequest(msg)
            }
            other => ApiError::BadRequest(other.to_string()),
        }
    }
}
