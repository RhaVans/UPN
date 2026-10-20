use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionReceipt {
    pub chain_id: u64,
    pub tx_hash: String,
    pub token_contract: String,
    pub sender: String,
    pub recipient: String,
    pub amount_units: u128,
    pub status: u64, // 1 = Success, 0 = Reverted
    pub block_number: u64,
    pub confirmations: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChainVerificationOutcome {
    FinalizedSettlement {
        tx_hash: String,
        block_number: u64,
        confirmations: u64,
    },
    PendingFinality {
        tx_hash: String,
        current_confirmations: u64,
        required_confirmations: u64,
    },
    DuplicateIgnored {
        tx_hash: String,
    },
}
