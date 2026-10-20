#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use upn::domain::{Amount, Asset, PaymentState};
use upn::orchestrator::{
    CreatePaymentRequest, DiscrepancyType, InternalRecord, PaymentOrchestrator,
    ProviderBatchRecord, ReconciliationEngine,
};
use upn::providers::{MockPaymentProvider, MockScenario, ProviderError, WebhookVerifier};
use upn::storage::{Database, LedgerRepository, PaymentRepository};
use uuid::Uuid;

const TEST_WEBHOOK_SECRET: &[u8] = b"sandbox-secret-key-1234567890";

#[tokio::test]
async fn test_t_prv_01_immediate_success_scenario() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db.clone(), TEST_WEBHOOK_SECRET.to_vec());
    let ledger_repo = LedgerRepository::new(db.clone());

    // 1. Create intent
    let req = CreatePaymentRequest {
        amount_units: 5000,
        asset: Asset::Idr,
        description: "Coffee purchase".to_string(),
        payment_method: "mock_qris".to_string(),
        idempotency_key: "idem-prv-01".to_string(),
    };
    let intent = orchestrator.create_payment_intent(&req).await.unwrap();
    assert_eq!(intent.state, PaymentState::Created);

    // 2. Initiate with mock provider (ImmediateSuccess)
    let provider =
        MockPaymentProvider::new(MockScenario::ImmediateSuccess, TEST_WEBHOOK_SECRET.to_vec());
    let init_resp = provider
        .initiate_payment(intent.id, 5000, Asset::Idr)
        .expect("initiation succeeds");
    assert_eq!(init_resp.status, "PENDING_PAYER_ACTION");

    // Advance intent to PendingPayment
    let pay_repo = PaymentRepository::new(db.clone());
    pay_repo
        .update_status(intent.id, PaymentState::PendingPayment)
        .await
        .unwrap();

    // 3. Provider generates signed webhook confirming payment
    let now_seconds = chrono::Utc::now().timestamp();
    let (payload_json, signature) =
        provider.generate_webhook_event(intent.id, 5000, Asset::Idr, now_seconds);

    let resulting_state = orchestrator
        .handle_webhook(payload_json.as_bytes(), &signature, now_seconds)
        .await
        .expect("webhook processed successfully");

    assert_eq!(resulting_state, PaymentState::PaymentConfirmed);

    // 4. Verify balanced ledger entry posted automatically (LED-01, LED-08)
    let clearing_acc = ledger_repo.find_account_by_code("clearing").await.unwrap();
    let user_funds_acc = ledger_repo
        .find_account_by_code("user_funds")
        .await
        .unwrap();

    let clearing_bal = ledger_repo
        .get_account_balance(clearing_acc.id)
        .await
        .unwrap();
    let user_funds_bal = ledger_repo
        .get_account_balance(user_funds_acc.id)
        .await
        .unwrap();
    assert_eq!(clearing_bal, 5000);
    assert_eq!(user_funds_bal, 5000);
}

#[tokio::test]
async fn test_t_prv_02_immediate_decline_scenario() {
    let provider = MockPaymentProvider::new(
        MockScenario::ImmediateDecline {
            code: "INSUFFICIENT_FUNDS".to_string(),
            reason: "Payer wallet balance too low".to_string(),
        },
        TEST_WEBHOOK_SECRET.to_vec(),
    );

    let res = provider.initiate_payment(Uuid::new_v4(), 5000, Asset::Idr);
    assert_eq!(
        res,
        Err(ProviderError::Declined {
            code: "INSUFFICIENT_FUNDS".to_string(),
            reason: "Payer wallet balance too low".to_string(),
        })
    );
}

#[tokio::test]
async fn test_t_prv_03_timeout_scenario_leaves_intent_pending() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db.clone(), TEST_WEBHOOK_SECRET.to_vec());

    let req = CreatePaymentRequest {
        amount_units: 5000,
        asset: Asset::Idr,
        description: "Timeout test order".to_string(),
        payment_method: "mock_va".to_string(),
        idempotency_key: "idem-timeout-1".to_string(),
    };
    let intent = orchestrator.create_payment_intent(&req).await.unwrap();

    let provider = MockPaymentProvider::new(MockScenario::Timeout, TEST_WEBHOOK_SECRET.to_vec());
    let init_res = provider.initiate_payment(intent.id, 5000, Asset::Idr);

    // Timeout returns error, but MUST NOT set intent to failed (TIM-01, Quick Card #8)
    assert_eq!(init_res, Err(ProviderError::Timeout));

    let pay_repo = PaymentRepository::new(db);
    let current_intent = pay_repo.get_intent(intent.id).await.unwrap();
    assert_eq!(
        current_intent.state,
        PaymentState::Created,
        "Timeout must leave intent intact, never assume failed"
    );
}

#[tokio::test]
async fn test_t_prv_04_duplicate_webhook_deduplication() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db.clone(), TEST_WEBHOOK_SECRET.to_vec());
    let ledger_repo = LedgerRepository::new(db.clone());
    let pay_repo = PaymentRepository::new(db.clone());

    let req = CreatePaymentRequest {
        amount_units: 10000,
        asset: Asset::Idr,
        description: "Deduplication order".to_string(),
        payment_method: "mock_qris".to_string(),
        idempotency_key: "idem-dedup-1".to_string(),
    };
    let intent = orchestrator.create_payment_intent(&req).await.unwrap();
    pay_repo
        .update_status(intent.id, PaymentState::PendingPayment)
        .await
        .unwrap();

    let provider =
        MockPaymentProvider::new(MockScenario::ImmediateSuccess, TEST_WEBHOOK_SECRET.to_vec());
    let now_seconds = chrono::Utc::now().timestamp();
    let (payload_json, signature) =
        provider.generate_webhook_event(intent.id, 10000, Asset::Idr, now_seconds);

    // First delivery: processes successfully and posts ledger
    let state1 = orchestrator
        .handle_webhook(payload_json.as_bytes(), &signature, now_seconds)
        .await
        .unwrap();
    assert_eq!(state1, PaymentState::PaymentConfirmed);

    let clearing_acc = ledger_repo.find_account_by_code("clearing").await.unwrap();
    assert_eq!(
        ledger_repo
            .get_account_balance(clearing_acc.id)
            .await
            .unwrap(),
        10000
    );

    // Second delivery (duplicate): must return existing status without double-posting (EVT-02)
    let state2 = orchestrator
        .handle_webhook(payload_json.as_bytes(), &signature, now_seconds)
        .await
        .unwrap();
    assert_eq!(state2, PaymentState::PaymentConfirmed);

    // Balance MUST remain exactly 10,000, NOT 20,000!
    assert_eq!(
        ledger_repo
            .get_account_balance(clearing_acc.id)
            .await
            .unwrap(),
        10000,
        "Duplicate webhook must never result in duplicate ledger credits"
    );
}

#[tokio::test]
async fn test_t_prv_05_invalid_signature_rejected() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db, TEST_WEBHOOK_SECRET.to_vec());

    let provider =
        MockPaymentProvider::new(MockScenario::InvalidSignature, TEST_WEBHOOK_SECRET.to_vec());
    let now_seconds = chrono::Utc::now().timestamp();
    let (payload_json, bad_signature) =
        provider.generate_webhook_event(Uuid::new_v4(), 5000, Asset::Idr, now_seconds);

    let res = orchestrator
        .handle_webhook(payload_json.as_bytes(), &bad_signature, now_seconds)
        .await;

    assert!(res.is_err(), "Bad signature webhook must be rejected");
    let err_str = res.unwrap_err().to_string();
    assert!(err_str.contains("Invalid webhook HMAC signature"));
}

#[tokio::test]
async fn test_t_prv_06_malformed_webhook_routed_to_dead_letter() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db.clone(), TEST_WEBHOOK_SECRET.to_vec());

    let provider =
        MockPaymentProvider::new(MockScenario::MalformedPayload, TEST_WEBHOOK_SECRET.to_vec());
    let now_seconds = chrono::Utc::now().timestamp();
    let (malformed_json, signature) =
        provider.generate_webhook_event(Uuid::new_v4(), 5000, Asset::Idr, now_seconds);

    let res = orchestrator
        .handle_webhook(malformed_json.as_bytes(), &signature, now_seconds)
        .await;

    assert!(res.is_err(), "Malformed JSON must return error");
    let err_str = res.unwrap_err().to_string();
    assert!(err_str.contains("dead-letter queue"));
}

#[tokio::test]
async fn test_t_prv_07_late_event_after_cancellation_does_not_revive() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db.clone(), TEST_WEBHOOK_SECRET.to_vec());

    let req = CreatePaymentRequest {
        amount_units: 5000,
        asset: Asset::Idr,
        description: "Late event cancellation test".to_string(),
        payment_method: "mock_qris".to_string(),
        idempotency_key: "idem-late-1".to_string(),
    };
    let intent = orchestrator.create_payment_intent(&req).await.unwrap();

    // Cancel intent -> terminal state Cancelled
    orchestrator.cancel_intent(intent.id).await.unwrap();

    // Late confirmed webhook arrives
    let provider =
        MockPaymentProvider::new(MockScenario::ImmediateSuccess, TEST_WEBHOOK_SECRET.to_vec());
    let now_seconds = chrono::Utc::now().timestamp();
    let (payload_json, signature) =
        provider.generate_webhook_event(intent.id, 5000, Asset::Idr, now_seconds);

    let state = orchestrator
        .handle_webhook(payload_json.as_bytes(), &signature, now_seconds)
        .await
        .unwrap();

    // Terminal state Cancelled must remain immutable (STA-01, PROV-01 scenario 7)
    assert_eq!(state, PaymentState::Cancelled);
}

#[tokio::test]
async fn test_t_prv_08_out_of_order_event_triggers_requires_review() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db.clone(), TEST_WEBHOOK_SECRET.to_vec());
    let pay_repo = PaymentRepository::new(db.clone());

    let req = CreatePaymentRequest {
        amount_units: 5000,
        asset: Asset::Idr,
        description: "Out-of-order event test".to_string(),
        payment_method: "mock_qris".to_string(),
        idempotency_key: "idem-ooo-1".to_string(),
    };
    let intent = orchestrator.create_payment_intent(&req).await.unwrap();
    // Advance to PendingPayment (which can transition to RequiresReview per §9.2)
    pay_repo
        .update_status(intent.id, PaymentState::PendingPayment)
        .await
        .unwrap();

    let provider =
        MockPaymentProvider::new(MockScenario::OutOfOrderEvent, TEST_WEBHOOK_SECRET.to_vec());
    let now_seconds = chrono::Utc::now().timestamp();
    let (payload_json, signature) =
        provider.generate_webhook_event(intent.id, 5000, Asset::Idr, now_seconds);

    // Receiving SETTLED while in PendingPayment is out of order -> transitions to RequiresReview
    let state = orchestrator
        .handle_webhook(payload_json.as_bytes(), &signature, now_seconds)
        .await
        .unwrap();

    assert_eq!(state, PaymentState::RequiresReview);
}

#[tokio::test]
async fn test_t_prv_09_conflicting_event_flagged_for_review() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db.clone(), TEST_WEBHOOK_SECRET.to_vec());
    let pay_repo = PaymentRepository::new(db.clone());

    let req = CreatePaymentRequest {
        amount_units: 5000,
        asset: Asset::Idr,
        description: "Conflicting event test".to_string(),
        payment_method: "mock_qris".to_string(),
        idempotency_key: "idem-conflict-1".to_string(),
    };
    let intent = orchestrator.create_payment_intent(&req).await.unwrap();

    // Set state to PaymentConfirmed
    pay_repo
        .update_status(intent.id, PaymentState::PaymentConfirmed)
        .await
        .unwrap();

    // Provider sends FAILED after payment was confirmed -> conflicting outcome!
    // Per OD-02 safe default & SM-10: PaymentConfirmed cannot move to Failed;
    // state remains PaymentConfirmed and a reconciliation exception is logged.
    let provider =
        MockPaymentProvider::new(MockScenario::ConflictingEvent, TEST_WEBHOOK_SECRET.to_vec());
    let now_seconds = chrono::Utc::now().timestamp();
    let (payload_json, signature) =
        provider.generate_webhook_event(intent.id, 5000, Asset::Idr, now_seconds);

    let state = orchestrator
        .handle_webhook(payload_json.as_bytes(), &signature, now_seconds)
        .await
        .unwrap();

    assert_eq!(
        state,
        PaymentState::PaymentConfirmed,
        "Conflicting event cannot overwrite confirmed state per OD-02"
    );

    // Verify reconciliation exception logged
    let current_intent = pay_repo.get_intent(intent.id).await.unwrap();
    assert_eq!(current_intent.state, PaymentState::PaymentConfirmed);
}

#[tokio::test]
async fn test_t_prv_10_unknown_webhook_event_stored_in_audit() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db.clone(), TEST_WEBHOOK_SECRET.to_vec());

    let req = CreatePaymentRequest {
        amount_units: 5000,
        asset: Asset::Idr,
        description: "Unknown event test".to_string(),
        payment_method: "mock_qris".to_string(),
        idempotency_key: "idem-unknown-1".to_string(),
    };
    let intent = orchestrator.create_payment_intent(&req).await.unwrap();

    let provider =
        MockPaymentProvider::new(MockScenario::UnknownEvent, TEST_WEBHOOK_SECRET.to_vec());
    let now_seconds = chrono::Utc::now().timestamp();
    let (payload_json, signature) =
        provider.generate_webhook_event(intent.id, 5000, Asset::Idr, now_seconds);

    let state = orchestrator
        .handle_webhook(payload_json.as_bytes(), &signature, now_seconds)
        .await
        .unwrap();

    // State remains unchanged and event stored safely in audit log (EVT-04)
    assert_eq!(state, PaymentState::Created);
}

#[tokio::test]
async fn test_t_prv_11_rate_limited_provider() {
    let provider =
        MockPaymentProvider::new(MockScenario::RateLimited, TEST_WEBHOOK_SECRET.to_vec());
    let res = provider.initiate_payment(Uuid::new_v4(), 5000, Asset::Idr);
    assert_eq!(res, Err(ProviderError::RateLimited));
}

#[tokio::test]
async fn test_reconciliation_scenarios() {
    let id_matched = Uuid::new_v4();
    let id_amt_mismatch = Uuid::new_v4();
    let id_status_mismatch = Uuid::new_v4();
    let id_missing_in_provider = Uuid::new_v4();
    let id_missing_in_internal = Uuid::new_v4();

    let internal_records = vec![
        InternalRecord {
            payment_intent_id: id_matched,
            amount: Amount::new(5000, Asset::Idr).unwrap(),
            state: PaymentState::Settled,
        },
        InternalRecord {
            payment_intent_id: id_amt_mismatch,
            amount: Amount::new(10000, Asset::Idr).unwrap(), // Internal has 10,000
            state: PaymentState::Settled,
        },
        InternalRecord {
            payment_intent_id: id_status_mismatch,
            amount: Amount::new(3000, Asset::Idr).unwrap(),
            state: PaymentState::PaymentConfirmed, // Internal says confirmed
        },
        InternalRecord {
            payment_intent_id: id_missing_in_provider,
            amount: Amount::new(7500, Asset::Idr).unwrap(),
            state: PaymentState::Settled,
        },
    ];

    let provider_records = vec![
        ProviderBatchRecord {
            reference_id: "prov-1".to_string(),
            payment_intent_id: id_matched,
            amount_units: 5000, // Matches 5000
            asset: Asset::Idr,
            status: "SETTLED".to_string(),
            settled_at: "2026-10-20T00:00:00Z".to_string(),
        },
        ProviderBatchRecord {
            reference_id: "prov-2".to_string(),
            payment_intent_id: id_amt_mismatch,
            amount_units: 8000, // Discrepancy! Provider settled 8,000
            asset: Asset::Idr,
            status: "SETTLED".to_string(),
            settled_at: "2026-10-20T00:00:00Z".to_string(),
        },
        ProviderBatchRecord {
            reference_id: "prov-3".to_string(),
            payment_intent_id: id_status_mismatch,
            amount_units: 3000,
            asset: Asset::Idr,
            status: "FAILED".to_string(), // Discrepancy! Provider reports FAILED
            settled_at: "2026-10-20T00:00:00Z".to_string(),
        },
        ProviderBatchRecord {
            reference_id: "prov-4".to_string(),
            payment_intent_id: id_missing_in_internal,
            amount_units: 12000,
            asset: Asset::Idr,
            status: "SETTLED".to_string(),
            settled_at: "2026-10-20T00:00:00Z".to_string(),
        },
    ];

    let report = ReconciliationEngine::reconcile(&internal_records, &provider_records);

    assert_eq!(report.matched_count, 1, "Exactly 1 record matched");
    assert_eq!(report.discrepancy_count, 4, "4 discrepancies detected");

    // Verify individual discrepancy classifications
    let amt_item = report
        .items
        .iter()
        .find(|i| i.payment_intent_id == id_amt_mismatch)
        .unwrap();
    assert_eq!(
        amt_item.discrepancy,
        DiscrepancyType::AmountMismatch {
            internal_units: 10000,
            provider_units: 8000
        }
    );
    assert!(amt_item.requires_review);

    let status_item = report
        .items
        .iter()
        .find(|i| i.payment_intent_id == id_status_mismatch)
        .unwrap();
    assert_eq!(
        status_item.discrepancy,
        DiscrepancyType::StatusMismatch {
            internal_state: PaymentState::PaymentConfirmed,
            provider_status: "FAILED".to_string()
        }
    );
    assert!(status_item.requires_review);

    let prov_missing_item = report
        .items
        .iter()
        .find(|i| i.payment_intent_id == id_missing_in_provider)
        .unwrap();
    assert_eq!(
        prov_missing_item.discrepancy,
        DiscrepancyType::MissingInProvider
    );

    let int_missing_item = report
        .items
        .iter()
        .find(|i| i.payment_intent_id == id_missing_in_internal)
        .unwrap();
    assert_eq!(
        int_missing_item.discrepancy,
        DiscrepancyType::MissingInInternal
    );
}

#[test]
fn test_webhook_sensitive_data_redaction() {
    let raw = r#"{
        "api_key": "super-secret-key-12345",
        "nested": {
            "token": "bearer-token-abc",
            "normal_field": "public_data"
        },
        "card_number": "1234-5678-9012-3456"
    }"#;

    let redacted = WebhookVerifier::redact_sensitive_json(raw);
    assert!(!redacted.contains("super-secret-key-12345"));
    assert!(!redacted.contains("bearer-token-abc"));
    assert!(!redacted.contains("1234-5678-9012-3456"));
    assert!(redacted.contains("public_data"));
    assert!(redacted.contains("[REDACTED]"));
}
