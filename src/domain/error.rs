use crate::domain::asset::Asset;
use crate::domain::state::PaymentState;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum DomainError {
    #[error("Invalid monetary amount: {0}")]
    InvalidAmount(String),

    #[error("Asset mismatch: expected {expected:?}, found {found:?}")]
    AssetMismatch { expected: Asset, found: Asset },

    #[error("Arithmetic overflow or underflow encountered")]
    Overflow,

    #[error("Invalid state transition from {from:?} to {to:?}")]
    InvalidTransition {
        from: PaymentState,
        to: PaymentState,
    },

    #[error("Cannot transition from terminal state: {0:?}")]
    TerminalState(PaymentState),

    #[error("Invalid conversion rate: {0}")]
    InvalidRate(String),

    #[error("Validation error: {0}")]
    ValidationError(String),
}
