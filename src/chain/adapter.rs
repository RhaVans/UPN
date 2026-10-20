use crate::chain::config::ChainConfig;
use crate::chain::error::ChainError;
use crate::chain::types::{ChainVerificationOutcome, TransactionReceipt};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct ChainAdapter {
    config: ChainConfig,
    observed_tx_hashes: Arc<Mutex<HashSet<String>>>,
}

impl ChainAdapter {
    pub fn new(config: ChainConfig) -> Self {
        Self {
            config,
            observed_tx_hashes: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub fn config(&self) -> &ChainConfig {
        &self.config
    }

    /// Verifies transaction receipt against configuration and expected payment amount (CHN-03..08).
    pub fn verify_receipt(
        &self,
        receipt: &TransactionReceipt,
        expected_amount: u128,
    ) -> Result<ChainVerificationOutcome, ChainError> {
        // 1. Fail closed if chain ID does not match approved network (CHN-04, CHN-09)
        if receipt.chain_id != self.config.chain_id {
            return Err(ChainError::WrongNetwork {
                expected: self.config.chain_id,
                found: receipt.chain_id,
            });
        }

        // 2. Verify token contract
        if receipt.token_contract.to_lowercase() != self.config.token_contract.to_lowercase() {
            return Err(ChainError::TokenMismatch {
                expected: self.config.token_contract.clone(),
                found: receipt.token_contract.clone(),
            });
        }

        // 3. Verify transfer amount
        if receipt.amount_units != expected_amount {
            return Err(ChainError::AmountMismatch {
                expected: expected_amount,
                found: receipt.amount_units,
            });
        }

        // 4. Verify transaction execution status (status = 1 for success) (CHN-06)
        if receipt.status == 0 {
            return Err(ChainError::TransactionReverted {
                tx_hash: receipt.tx_hash.clone(),
            });
        }

        // 5. Verify confirmation depth for settlement finality (CHN-07, CHN-08, DEL-14)
        if receipt.confirmations < self.config.required_confirmations {
            return Ok(ChainVerificationOutcome::PendingFinality {
                tx_hash: receipt.tx_hash.clone(),
                current_confirmations: receipt.confirmations,
                required_confirmations: self.config.required_confirmations,
            });
        }

        Ok(ChainVerificationOutcome::FinalizedSettlement {
            tx_hash: receipt.tx_hash.clone(),
            block_number: receipt.block_number,
            confirmations: receipt.confirmations,
        })
    }

    /// Idempotently observes an on-chain receipt (CHN-08).
    pub fn observe_receipt_idempotent(
        &self,
        receipt: &TransactionReceipt,
        expected_amount: u128,
    ) -> Result<ChainVerificationOutcome, ChainError> {
        let mut hashes = self
            .observed_tx_hashes
            .lock()
            .map_err(|_| ChainError::RpcTimeout {
                tx_hash: receipt.tx_hash.clone(),
            })?;

        if hashes.contains(&receipt.tx_hash) {
            return Ok(ChainVerificationOutcome::DuplicateIgnored {
                tx_hash: receipt.tx_hash.clone(),
            });
        }

        let outcome = self.verify_receipt(receipt, expected_amount)?;
        if matches!(
            outcome,
            ChainVerificationOutcome::FinalizedSettlement { .. }
        ) {
            hashes.insert(receipt.tx_hash.clone());
        }
        Ok(outcome)
    }

    /// Simulates querying RPC endpoint with timeout detection (CHN-06).
    pub fn simulate_rpc_query(
        &self,
        tx_hash: &str,
        should_timeout: bool,
        receipt: Option<TransactionReceipt>,
    ) -> Result<Option<TransactionReceipt>, ChainError> {
        if should_timeout {
            return Err(ChainError::RpcTimeout {
                tx_hash: tx_hash.to_string(),
            });
        }
        Ok(receipt)
    }
}
