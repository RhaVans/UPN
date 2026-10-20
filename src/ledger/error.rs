use crate::domain::Asset;
use thiserror::Error;

#[derive(Error, Debug, PartialEq, Eq)]
pub enum LedgerError {
    #[error(
        "Ledger invariant violation: transaction must have at least 2 lines (LED-01), found {0}"
    )]
    TooFewLines(usize),

    #[error("Ledger invariant violation: debits do not equal credits for asset {asset} (debits={debits}, credits={credits}) (LED-02)")]
    UnbalancedLines {
        asset: Asset,
        debits: u128,
        credits: u128,
    },

    #[error("Multi-asset transaction without conversion rate is prohibited (LED-03)")]
    MixedAssetsWithoutConversion,

    #[error("Ledger invariant violation: line amount must be strictly greater than zero (LED-06)")]
    ZeroAmountLine,

    #[error("Account not found: {0}")]
    AccountNotFound(String),

    #[error("Account is inactive: {0}")]
    InactiveAccount(String),

    #[error("Journal entry not found: {0}")]
    EntryNotFound(String),

    #[error("Journal entry has already been reversed: {0}")]
    AlreadyReversed(String),

    #[error("Database error: {0}")]
    DatabaseError(String),

    #[error("Parse error for amount string '{value}': {reason}")]
    InvalidAmountString { value: String, reason: String },
}
