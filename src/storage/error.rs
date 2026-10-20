use crate::domain::DomainError;
use crate::ledger::LedgerError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Ledger error: {0}")]
    Ledger(#[from] LedgerError),

    #[error("Domain error: {0}")]
    Domain(#[from] DomainError),

    #[error("Idempotency conflict: key '{key}' already completed with different payload")]
    IdempotencyPayloadMismatch { key: String },

    #[error("Idempotency conflict: request for key '{key}' is currently in-flight")]
    IdempotencyInFlight { key: String },

    #[error("Record not found: {0}")]
    NotFound(String),

    #[error("Constraint violation: {0}")]
    ConstraintViolation(String),
}
