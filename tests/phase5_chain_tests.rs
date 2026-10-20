#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use upn::chain::{
    ChainAdapter, ChainConfig, ChainError, ChainVerificationOutcome, TransactionReceipt,
};

fn setup_test_adapter() -> (ChainAdapter, ChainConfig) {
    let config = ChainConfig {
        chain_id: 11155111, // Sepolia testnet (CHN-01)
        network_name: "Sepolia Testnet".to_string(),
        token_contract: "0x1111222233334444555566667777888899990000".to_string(),
        required_confirmations: 2, // DEL-14
        rpc_timeout_ms: 3000,
    };
    let adapter = ChainAdapter::new(config.clone());
    (adapter, config)
}

fn valid_receipt(config: &ChainConfig, amount: u128) -> TransactionReceipt {
    TransactionReceipt {
        chain_id: config.chain_id,
        tx_hash: "0xabc123456789abcdef0123456789abcdef0123456789abcdef0123456789abcd".to_string(),
        token_contract: config.token_contract.clone(),
        sender: "0xSender1111111111111111111111111111111111".to_string(),
        recipient: "0xRecipient22222222222222222222222222222222".to_string(),
        amount_units: amount,
        status: 1, // Success
        block_number: 5_000_100,
        confirmations: 2,
    }
}

#[test]
fn test_t_chn_01_correct_chain_id_accepted() {
    let (adapter, config) = setup_test_adapter();
    let receipt = valid_receipt(&config, 100_000);

    let res = adapter.verify_receipt(&receipt, 100_000);
    assert!(matches!(
        res,
        Ok(ChainVerificationOutcome::FinalizedSettlement { .. })
    ));
}

#[test]
fn test_t_chn_02_incorrect_chain_id_rejected() {
    let (adapter, config) = setup_test_adapter();
    let mut receipt = valid_receipt(&config, 100_000);
    receipt.chain_id = 1; // Attempt to use Ethereum Mainnet (strictly forbidden CHN-01, CHN-04)

    let res = adapter.verify_receipt(&receipt, 100_000);
    assert_eq!(
        res,
        Err(ChainError::WrongNetwork {
            expected: 11155111,
            found: 1
        })
    );
}

#[test]
fn test_t_chn_03_correct_contract_and_amount_verified() {
    let (adapter, config) = setup_test_adapter();

    // 1. Token mismatch
    let mut bad_token_receipt = valid_receipt(&config, 100_000);
    bad_token_receipt.token_contract = "0x9999999999999999999999999999999999999999".to_string();

    let res1 = adapter.verify_receipt(&bad_token_receipt, 100_000);
    assert!(matches!(res1, Err(ChainError::TokenMismatch { .. })));

    // 2. Amount mismatch
    let bad_amount_receipt = valid_receipt(&config, 50_000);
    let res2 = adapter.verify_receipt(&bad_amount_receipt, 100_000);
    assert_eq!(
        res2,
        Err(ChainError::AmountMismatch {
            expected: 100_000,
            found: 50_000
        })
    );
}

#[test]
fn test_t_chn_04_successful_receipt_verified() {
    let (adapter, config) = setup_test_adapter();
    let receipt = valid_receipt(&config, 250_000);

    let res = adapter.verify_receipt(&receipt, 250_000).unwrap();
    match res {
        ChainVerificationOutcome::FinalizedSettlement {
            tx_hash,
            block_number,
            confirmations,
        } => {
            assert_eq!(tx_hash, receipt.tx_hash);
            assert_eq!(block_number, 5_000_100);
            assert_eq!(confirmations, 2);
        }
        _ => panic!("Expected FinalizedSettlement outcome"),
    }
}

#[test]
fn test_t_chn_05_reverted_transaction_handled() {
    let (adapter, config) = setup_test_adapter();
    let mut receipt = valid_receipt(&config, 100_000);
    receipt.status = 0; // On-chain revert

    let res = adapter.verify_receipt(&receipt, 100_000);
    assert_eq!(
        res,
        Err(ChainError::TransactionReverted {
            tx_hash: receipt.tx_hash
        })
    );
}

#[test]
fn test_t_chn_06_rpc_timeout_handled() {
    let (adapter, config) = setup_test_adapter();
    let receipt = valid_receipt(&config, 100_000);

    let res = adapter.simulate_rpc_query(&receipt.tx_hash, true, Some(receipt.clone()));
    assert_eq!(
        res,
        Err(ChainError::RpcTimeout {
            tx_hash: receipt.tx_hash
        })
    );
}

#[test]
fn test_t_chn_07_insufficient_confirmations_does_not_settle() {
    let (adapter, config) = setup_test_adapter();
    let mut receipt = valid_receipt(&config, 100_000);
    receipt.confirmations = 1; // Less than required 2

    let outcome = adapter.verify_receipt(&receipt, 100_000).unwrap();
    assert_eq!(
        outcome,
        ChainVerificationOutcome::PendingFinality {
            tx_hash: receipt.tx_hash,
            current_confirmations: 1,
            required_confirmations: 2
        }
    );
}

#[test]
fn test_t_chn_08_duplicate_receipt_observation_is_idempotent() {
    let (adapter, config) = setup_test_adapter();
    let receipt = valid_receipt(&config, 100_000);

    // First observation: finalized settlement
    let outcome1 = adapter
        .observe_receipt_idempotent(&receipt, 100_000)
        .unwrap();
    assert!(matches!(
        outcome1,
        ChainVerificationOutcome::FinalizedSettlement { .. }
    ));

    // Duplicate observation: duplicate ignored idempotently (CHN-08)
    let outcome2 = adapter
        .observe_receipt_idempotent(&receipt, 100_000)
        .unwrap();
    assert_eq!(
        outcome2,
        ChainVerificationOutcome::DuplicateIgnored {
            tx_hash: receipt.tx_hash
        }
    );
}

#[test]
fn test_t_chn_09_wrong_network_fails_closed() {
    let (adapter, config) = setup_test_adapter();
    let mut receipt = valid_receipt(&config, 100_000);
    receipt.chain_id = 99999999; // Unknown / unconfigured network

    let res = adapter.verify_receipt(&receipt, 100_000);
    assert_eq!(
        res,
        Err(ChainError::WrongNetwork {
            expected: 11155111,
            found: 99999999
        })
    );
}
