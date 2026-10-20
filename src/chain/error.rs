use thiserror::Error;

#[derive(Error, Debug, PartialEq, Eq)]
pub enum ChainError {
    #[error("Chain verification failed: wrong network (expected chain ID {expected}, found {found}) (CHN-04, CHN-09)")]
    WrongNetwork { expected: u64, found: u64 },

    #[error("Chain verification failed: token contract mismatch (expected '{expected}', found '{found}')")]
    TokenMismatch { expected: String, found: String },

    #[error(
        "Chain verification failed: transfer amount mismatch (expected {expected}, found {found})"
    )]
    AmountMismatch { expected: u128, found: u128 },

    #[error("Chain transaction reverted on-chain (status 0) for tx {tx_hash} (CHN-06)")]
    TransactionReverted { tx_hash: String },

    #[error("Insufficient confirmations for tx {tx_hash} (current: {current}, required: {required}) (CHN-08)")]
    InsufficientConfirmations {
        tx_hash: String,
        current: u64,
        required: u64,
    },

    #[error("RPC timeout communicating with blockchain provider for tx {tx_hash} (CHN-06)")]
    RpcTimeout { tx_hash: String },

    #[error("Duplicate receipt observation for tx {tx_hash} (CHN-08)")]
    DuplicateObservation { tx_hash: String },
}
