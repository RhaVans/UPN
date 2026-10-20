#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use upn::domain::{Amount, Asset, PaymentIntent};
use upn::ledger::{EntryType, LedgerEngine, LedgerError, NewJournalEntry, NewJournalLine};
use upn::storage::{
    Database, IdempotencyOutcome, IdempotencyStore, LedgerRepository, PaymentRepository,
    StorageError,
};
use uuid::Uuid;

#[tokio::test]
async fn test_t_led_01_valid_balanced_entry_posts_successfully() {
    let db = Database::in_memory().await.expect("in-memory db ok");
    let repo = LedgerRepository::new(db);

    let clearing_acc = repo
        .find_account_by_code("clearing")
        .await
        .expect("clearing account");
    let user_funds_acc = repo
        .find_account_by_code("user_funds")
        .await
        .expect("user funds account");

    let entry = NewJournalEntry {
        reference_id: "pay-1001".to_string(),
        description: "Payment authorization for 5000 IDR".to_string(),
        lines: vec![
            NewJournalLine {
                account_id: clearing_acc.id,
                amount: Amount::new(5000, Asset::Idr).unwrap(),
                entry_type: EntryType::Debit,
            },
            NewJournalLine {
                account_id: user_funds_acc.id,
                amount: Amount::new(5000, Asset::Idr).unwrap(),
                entry_type: EntryType::Credit,
            },
        ],
    };

    let posted = repo
        .post_entry(&entry)
        .await
        .expect("posting balanced entry succeeds");
    assert_eq!(posted.lines.len(), 2);
    assert_eq!(posted.reference_id, "pay-1001");

    // Verify balances
    let clearing_bal = repo.get_account_balance(clearing_acc.id).await.unwrap();
    let user_funds_bal = repo.get_account_balance(user_funds_acc.id).await.unwrap();
    assert_eq!(
        clearing_bal, 5000,
        "Clearing (Asset) balance should be +5000"
    );
    assert_eq!(
        user_funds_bal, 5000,
        "User funds (Liability) balance should be +5000"
    );
}

#[tokio::test]
async fn test_t_led_02_unbalanced_entry_is_rejected() {
    let db = Database::in_memory().await.expect("in-memory db ok");
    let repo = LedgerRepository::new(db);

    let clearing_acc = repo.find_account_by_code("clearing").await.unwrap();
    let user_funds_acc = repo.find_account_by_code("user_funds").await.unwrap();

    let entry = NewJournalEntry {
        reference_id: "unbalanced-1".to_string(),
        description: "Invalid unbalanced entry".to_string(),
        lines: vec![
            NewJournalLine {
                account_id: clearing_acc.id,
                amount: Amount::new(5000, Asset::Idr).unwrap(),
                entry_type: EntryType::Debit,
            },
            NewJournalLine {
                account_id: user_funds_acc.id,
                amount: Amount::new(4000, Asset::Idr).unwrap(), // Unbalanced!
                entry_type: EntryType::Credit,
            },
        ],
    };

    let res = repo.post_entry(&entry).await;
    assert!(matches!(
        res,
        Err(StorageError::Ledger(LedgerError::UnbalancedLines {
            asset: Asset::Idr,
            debits: 5000,
            credits: 4000
        }))
    ));
}

#[tokio::test]
async fn test_t_led_03_single_line_entry_is_rejected() {
    let db = Database::in_memory().await.expect("in-memory db ok");
    let repo = LedgerRepository::new(db);

    let clearing_acc = repo.find_account_by_code("clearing").await.unwrap();

    let entry = NewJournalEntry {
        reference_id: "single-line".to_string(),
        description: "Illegal single-line entry".to_string(),
        lines: vec![NewJournalLine {
            account_id: clearing_acc.id,
            amount: Amount::new(5000, Asset::Idr).unwrap(),
            entry_type: EntryType::Debit,
        }],
    };

    let res = repo.post_entry(&entry).await;
    assert!(matches!(
        res,
        Err(StorageError::Ledger(LedgerError::TooFewLines(1)))
    ));
}

#[tokio::test]
async fn test_t_led_04_mixed_asset_without_conversion_is_rejected() {
    let db = Database::in_memory().await.expect("in-memory db ok");
    let repo = LedgerRepository::new(db);

    let clearing_idr = repo.find_account_by_code("clearing_idr").await.unwrap();
    let user_usd = repo.find_account_by_code("user_funds_usd").await.unwrap();

    let entry = NewJournalEntry {
        reference_id: "cross-asset-no-rate".to_string(),
        description: "Cross-asset mixing without conversion rate".to_string(),
        lines: vec![
            NewJournalLine {
                account_id: clearing_idr.id,
                amount: Amount::new(5000, Asset::Idr).unwrap(),
                entry_type: EntryType::Debit,
            },
            NewJournalLine {
                account_id: user_usd.id,
                amount: Amount::new(50, Asset::Usd).unwrap(),
                entry_type: EntryType::Credit,
            },
        ],
    };

    let res = repo.post_entry(&entry).await;
    assert!(matches!(
        res,
        Err(StorageError::Ledger(
            LedgerError::MixedAssetsWithoutConversion
        ))
    ));
}

#[tokio::test]
async fn test_t_led_05_immutability_enforced_by_triggers() {
    let db = Database::in_memory().await.expect("in-memory db ok");
    let repo = LedgerRepository::new(db);

    let clearing_acc = repo.find_account_by_code("clearing").await.unwrap();
    let user_funds_acc = repo.find_account_by_code("user_funds").await.unwrap();

    let entry = NewJournalEntry {
        reference_id: "immutability-check".to_string(),
        description: "Immutability probe".to_string(),
        lines: vec![
            NewJournalLine {
                account_id: clearing_acc.id,
                amount: Amount::new(1000, Asset::Idr).unwrap(),
                entry_type: EntryType::Debit,
            },
            NewJournalLine {
                account_id: user_funds_acc.id,
                amount: Amount::new(1000, Asset::Idr).unwrap(),
                entry_type: EntryType::Credit,
            },
        ],
    };

    let posted = repo.post_entry(&entry).await.expect("post ok");

    // 1. Direct UPDATE must be aborted by SQLite trigger (LED-04)
    let update_res = repo.attempt_direct_update_entry(posted.id).await;
    assert!(update_res.is_err(), "Trigger must reject UPDATE");
    let err_msg = update_res.unwrap_err().to_string();
    assert!(
        err_msg.contains("LED-04 Violation"),
        "Error message must cite LED-04 trigger, found: {err_msg}"
    );

    // 2. Direct DELETE must be aborted by SQLite trigger (LED-04)
    let delete_res = repo.attempt_direct_delete_entry(posted.id).await;
    assert!(delete_res.is_err(), "Trigger must reject DELETE");
    let err_msg = delete_res.unwrap_err().to_string();
    assert!(
        err_msg.contains("LED-04 Violation"),
        "Error message must cite LED-04 trigger, found: {err_msg}"
    );
}

#[tokio::test]
async fn test_t_led_06_compensating_reversal_balances_entry() {
    let db = Database::in_memory().await.expect("in-memory db ok");
    let repo = LedgerRepository::new(db);

    let clearing_acc = repo.find_account_by_code("clearing").await.unwrap();
    let user_funds_acc = repo.find_account_by_code("user_funds").await.unwrap();

    let entry = NewJournalEntry {
        reference_id: "pay-to-reverse".to_string(),
        description: "Original payment 20000 IDR".to_string(),
        lines: vec![
            NewJournalLine {
                account_id: clearing_acc.id,
                amount: Amount::new(20000, Asset::Idr).unwrap(),
                entry_type: EntryType::Debit,
            },
            NewJournalLine {
                account_id: user_funds_acc.id,
                amount: Amount::new(20000, Asset::Idr).unwrap(),
                entry_type: EntryType::Credit,
            },
        ],
    };

    let posted = repo.post_entry(&entry).await.unwrap();
    assert_eq!(
        repo.get_account_balance(clearing_acc.id).await.unwrap(),
        20000
    );
    assert_eq!(
        repo.get_account_balance(user_funds_acc.id).await.unwrap(),
        20000
    );

    // Post compensating reversal (LED-05)
    let reversal = repo
        .reverse_entry(posted.id, "Customer refund requested")
        .await
        .expect("reversal ok");

    assert_eq!(reversal.lines.len(), 2);
    // Net balance after reversal must return strictly to zero
    assert_eq!(repo.get_account_balance(clearing_acc.id).await.unwrap(), 0);
    assert_eq!(
        repo.get_account_balance(user_funds_acc.id).await.unwrap(),
        0
    );

    // Reversing a second time must be rejected
    let second_rev = repo.reverse_entry(posted.id, "Duplicate reversal").await;
    assert!(matches!(
        second_rev,
        Err(StorageError::Ledger(LedgerError::AlreadyReversed(_)))
    ));
}

#[tokio::test]
async fn test_t_led_07_zero_amount_line_is_rejected() {
    let clearing_acc = Uuid::new_v4();
    let user_funds_acc = Uuid::new_v4();

    // Raw zero amount line checked by LedgerEngine
    let entry = NewJournalEntry {
        reference_id: "zero-amt".to_string(),
        description: "Zero amount rejection test".to_string(),
        lines: vec![
            NewJournalLine {
                account_id: clearing_acc,
                amount: Amount::from_raw_parts(0, Asset::Idr),
                entry_type: EntryType::Debit,
            },
            NewJournalLine {
                account_id: user_funds_acc,
                amount: Amount::from_raw_parts(0, Asset::Idr),
                entry_type: EntryType::Credit,
            },
        ],
    };

    let res = LedgerEngine::validate_entry(&entry);
    assert_eq!(res, Err(LedgerError::ZeroAmountLine));
}

#[tokio::test]
async fn test_t_led_08_account_balance_calculation_matches_lines() {
    let db = Database::in_memory().await.expect("in-memory db ok");
    let repo = LedgerRepository::new(db);

    let settlement_acc = repo.find_account_by_code("settlement").await.unwrap();
    let fee_expense_acc = repo.find_account_by_code("fee_expense").await.unwrap();
    let clearing_acc = repo.find_account_by_code("clearing").await.unwrap();

    // Multi-line settlement:
    // Debit settlement: 4950
    // Debit fee_expense: 50
    // Credit clearing: 5000
    let entry = NewJournalEntry {
        reference_id: "settle-1".to_string(),
        description: "Settlement with provider processing fee".to_string(),
        lines: vec![
            NewJournalLine {
                account_id: settlement_acc.id,
                amount: Amount::new(4950, Asset::Idr).unwrap(),
                entry_type: EntryType::Debit,
            },
            NewJournalLine {
                account_id: fee_expense_acc.id,
                amount: Amount::new(50, Asset::Idr).unwrap(),
                entry_type: EntryType::Debit,
            },
            NewJournalLine {
                account_id: clearing_acc.id,
                amount: Amount::new(5000, Asset::Idr).unwrap(),
                entry_type: EntryType::Credit,
            },
        ],
    };

    repo.post_entry(&entry)
        .await
        .expect("settlement entry posted");

    // Verify balances
    assert_eq!(
        repo.get_account_balance(settlement_acc.id).await.unwrap(),
        4950
    );
    assert_eq!(
        repo.get_account_balance(fee_expense_acc.id).await.unwrap(),
        50
    );
    assert_eq!(
        repo.get_account_balance(clearing_acc.id).await.unwrap(),
        -5000
    );
}

#[tokio::test]
async fn test_t_per_01_persistence_across_connection_restarts() {
    let db_path = format!(
        "/root/projects/UPN/target/test_persist_{}.db",
        Uuid::new_v4()
    );
    let db_url = format!("sqlite://{}", db_path);

    let intent_id = Uuid::new_v4();

    // 1. First connection: write data
    {
        let db = Database::new(&db_url).await.expect("db open ok");
        let pay_repo = PaymentRepository::new(db.clone());
        let ledger_repo = LedgerRepository::new(db);

        let intent = PaymentIntent::new(
            Amount::new(7500, Asset::Idr).unwrap(),
            "Persistence test order".to_string(),
            "mock_qris".to_string(),
            Asset::Idr,
            "sandbox".to_string(),
            Some("idem-persist-1".to_string()),
        )
        .unwrap();

        let mut intent_with_id = intent;
        intent_with_id.id = intent_id;
        pay_repo
            .save_intent(&intent_with_id)
            .await
            .expect("save intent");

        let clearing_acc = ledger_repo.find_account_by_code("clearing").await.unwrap();
        let user_funds_acc = ledger_repo
            .find_account_by_code("user_funds")
            .await
            .unwrap();

        ledger_repo
            .post_entry(&NewJournalEntry {
                reference_id: intent_id.to_string(),
                description: "Journal entry for persistence".to_string(),
                lines: vec![
                    NewJournalLine {
                        account_id: clearing_acc.id,
                        amount: Amount::new(7500, Asset::Idr).unwrap(),
                        entry_type: EntryType::Debit,
                    },
                    NewJournalLine {
                        account_id: user_funds_acc.id,
                        amount: Amount::new(7500, Asset::Idr).unwrap(),
                        entry_type: EntryType::Credit,
                    },
                ],
            })
            .await
            .unwrap();
        // Database connection pool dropped here
    }

    // 2. Second connection: reopen from disk and verify data
    {
        let db2 = Database::new(&db_url).await.expect("db reopen ok");
        let pay_repo2 = PaymentRepository::new(db2.clone());
        let ledger_repo2 = LedgerRepository::new(db2);

        let retrieved_intent = pay_repo2
            .get_intent(intent_id)
            .await
            .expect("intent exists");
        assert_eq!(retrieved_intent.amount.units(), 7500);
        assert_eq!(retrieved_intent.description, "Persistence test order");

        let clearing_acc = ledger_repo2.find_account_by_code("clearing").await.unwrap();
        let bal = ledger_repo2
            .get_account_balance(clearing_acc.id)
            .await
            .unwrap();
        assert_eq!(bal, 7500, "Balance must persist across pool restarts");
    }

    // Cleanup test database file
    let _ = std::fs::remove_file(&db_path);
}

#[tokio::test]
async fn test_t_per_04_wal_mode_active() {
    let db_path = format!("/root/projects/UPN/target/test_wal_{}.db", Uuid::new_v4());
    let db_url = format!("sqlite://{}", db_path);

    let db = Database::new(&db_url).await.expect("db created");
    let mode = db.query_journal_mode().await.expect("query mode ok");
    assert_eq!(
        mode, "wal",
        "SQLite database must operate in WAL journal mode (DB-02)"
    );

    let _ = std::fs::remove_file(&db_path);
}

#[tokio::test]
async fn test_idempotency_store_scenarios() {
    let db = Database::in_memory().await.unwrap();
    let idem_store = IdempotencyStore::new(db);

    let key = "idem-key-abc";
    let payload = b"{\"amount\": 5000, \"currency\": \"IDR\"}";
    let hash = IdempotencyStore::hash_payload(payload);

    // 1. Initial request: acquired lock (IN_FLIGHT)
    let outcome1 = idem_store.acquire(key, &hash).await.unwrap();
    assert_eq!(outcome1, IdempotencyOutcome::Acquired);

    // 2. Concurrent request while in-flight: returns IdempotencyInFlight (IDEM-03)
    let in_flight_err = idem_store.acquire(key, &hash).await;
    assert!(matches!(
        in_flight_err,
        Err(StorageError::IdempotencyInFlight { .. })
    ));

    // 3. Complete initial request
    let response_json = "{\"status\": \"CREATED\", \"id\": \"intent-1\"}";
    idem_store.complete(key, response_json).await.unwrap();

    // 4. Repeated request with identical payload: returns cached response (IDEM-01)
    let outcome2 = idem_store.acquire(key, &hash).await.unwrap();
    assert_eq!(
        outcome2,
        IdempotencyOutcome::Completed(response_json.to_string())
    );

    // 5. Repeated request with different payload: returns IdempotencyPayloadMismatch (IDEM-02)
    let different_payload = b"{\"amount\": 99999, \"currency\": \"IDR\"}";
    let different_hash = IdempotencyStore::hash_payload(different_payload);
    let mismatch_err = idem_store.acquire(key, &different_hash).await;
    assert!(matches!(
        mismatch_err,
        Err(StorageError::IdempotencyPayloadMismatch { .. })
    ));
}
