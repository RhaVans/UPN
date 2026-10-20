#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use upn::api::create_router;
use upn::domain::Asset;
use upn::orchestrator::PaymentOrchestrator;
use upn::providers::{MockPaymentProvider, MockScenario};
use upn::storage::Database;
use uuid::Uuid;

const TEST_SECRET: &[u8] = b"api-test-secret-key-1234567890";

async fn setup_test_app() -> axum::Router {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db, TEST_SECRET.to_vec());
    create_router(orchestrator)
}

#[tokio::test]
async fn test_t_api_01_health_check() {
    let app = setup_test_app().await;

    let req = Request::builder()
        .uri("/health")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = res.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "pass");
    assert_eq!(json["mode"], "sandbox");
}

#[tokio::test]
async fn test_t_api_02_create_payment_intent() {
    let app = setup_test_app().await;

    let payload = json!({
        "amount": 5000,
        "currency": "IDR",
        "description": "API test checkout",
        "payment_method": "mock_qris"
    });

    let req = Request::builder()
        .uri("/v1/payment-intents")
        .method("POST")
        .header(header::CONTENT_TYPE, "application/json")
        .header("Idempotency-Key", "idem-api-create-1")
        .body(Body::from(payload.to_string()))
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);

    let body = res.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["mode"], "sandbox");
    assert_eq!(json["state"], "created");
    assert_eq!(json["amount"]["units"], 5000);
    assert_eq!(json["amount"]["asset"], "IDR");
}

#[tokio::test]
async fn test_t_api_03_get_payment_intent() {
    let app = setup_test_app().await;

    // 1. Create intent first
    let payload = json!({
        "amount": 2500,
        "currency": "IDR",
        "description": "Retrieve test",
        "payment_method": "mock_va"
    });

    let create_req = Request::builder()
        .uri("/v1/payment-intents")
        .method("POST")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(payload.to_string()))
        .unwrap();

    let create_res = app.clone().oneshot(create_req).await.unwrap();
    let body = create_res.into_body().collect().await.unwrap().to_bytes();
    let created_json: Value = serde_json::from_slice(&body).unwrap();
    let intent_id = created_json["id"].as_str().unwrap();

    // 2. Retrieve intent
    let get_req = Request::builder()
        .uri(format!("/v1/payment-intents/{}", intent_id))
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let get_res = app.oneshot(get_req).await.unwrap();
    assert_eq!(get_res.status(), StatusCode::OK);

    let get_body = get_res.into_body().collect().await.unwrap().to_bytes();
    let fetched_json: Value = serde_json::from_slice(&get_body).unwrap();
    assert_eq!(fetched_json["id"], intent_id);
    assert_eq!(fetched_json["state"], "created");
}

#[tokio::test]
async fn test_t_api_04_cancel_payment_intent() {
    let app = setup_test_app().await;

    // Create intent
    let payload = json!({
        "amount": 1000,
        "currency": "IDR",
        "description": "Cancel test",
        "payment_method": "mock_qris"
    });

    let create_req = Request::builder()
        .uri("/v1/payment-intents")
        .method("POST")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(payload.to_string()))
        .unwrap();

    let create_res = app.clone().oneshot(create_req).await.unwrap();
    let body = create_res.into_body().collect().await.unwrap().to_bytes();
    let created_json: Value = serde_json::from_slice(&body).unwrap();
    let intent_id = created_json["id"].as_str().unwrap();

    // Cancel intent
    let cancel_req = Request::builder()
        .uri(format!("/v1/payment-intents/{}/cancel", intent_id))
        .method("POST")
        .body(Body::empty())
        .unwrap();

    let cancel_res = app.oneshot(cancel_req).await.unwrap();
    assert_eq!(cancel_res.status(), StatusCode::OK);

    let cancel_body = cancel_res.into_body().collect().await.unwrap().to_bytes();
    let cancel_json: Value = serde_json::from_slice(&cancel_body).unwrap();
    assert_eq!(cancel_json["status"], "cancelled");
    assert_eq!(cancel_json["mode"], "sandbox");
}

#[tokio::test]
async fn test_t_api_05_idempotency_behavior() {
    let app = setup_test_app().await;

    let payload = json!({
        "amount": 5000,
        "currency": "IDR",
        "description": "Idempotent API call",
        "payment_method": "mock_qris"
    });

    // 1. First call with key
    let req1 = Request::builder()
        .uri("/v1/payment-intents")
        .method("POST")
        .header(header::CONTENT_TYPE, "application/json")
        .header("Idempotency-Key", "idem-api-test-key-5")
        .body(Body::from(payload.to_string()))
        .unwrap();

    let res1 = app.clone().oneshot(req1).await.unwrap();
    assert_eq!(res1.status(), StatusCode::CREATED);
    let body1 = res1.into_body().collect().await.unwrap().to_bytes();
    let json1: Value = serde_json::from_slice(&body1).unwrap();

    // 2. Repeat call with identical payload returns cached intent
    let req2 = Request::builder()
        .uri("/v1/payment-intents")
        .method("POST")
        .header(header::CONTENT_TYPE, "application/json")
        .header("Idempotency-Key", "idem-api-test-key-5")
        .body(Body::from(payload.to_string()))
        .unwrap();

    let res2 = app.clone().oneshot(req2).await.unwrap();
    assert_eq!(res2.status(), StatusCode::CREATED);
    let body2 = res2.into_body().collect().await.unwrap().to_bytes();
    let json2: Value = serde_json::from_slice(&body2).unwrap();
    assert_eq!(json1["id"], json2["id"]);

    // 3. Repeat call with different payload returns 409 Conflict (IDEM-02)
    let different_payload = json!({
        "amount": 999999,
        "currency": "IDR",
        "description": "Tampered payload",
        "payment_method": "mock_qris"
    });

    let req3 = Request::builder()
        .uri("/v1/payment-intents")
        .method("POST")
        .header(header::CONTENT_TYPE, "application/json")
        .header("Idempotency-Key", "idem-api-test-key-5")
        .body(Body::from(different_payload.to_string()))
        .unwrap();

    let res3 = app.oneshot(req3).await.unwrap();
    assert_eq!(res3.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn test_t_api_06_malformed_input_returns_bad_request() {
    let app = setup_test_app().await;

    // 1. Zero amount (DOM-09)
    let zero_payload = json!({
        "amount": 0,
        "currency": "IDR",
        "description": "Zero amount",
        "payment_method": "mock_qris"
    });

    let req1 = Request::builder()
        .uri("/v1/payment-intents")
        .method("POST")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(zero_payload.to_string()))
        .unwrap();

    let res1 = app.clone().oneshot(req1).await.unwrap();
    assert_eq!(res1.status(), StatusCode::BAD_REQUEST);

    // 2. Unsupported currency
    let bad_curr_payload = json!({
        "amount": 5000,
        "currency": "NON_EXISTENT_COIN",
        "description": "Invalid coin",
        "payment_method": "mock_qris"
    });

    let req2 = Request::builder()
        .uri("/v1/payment-intents")
        .method("POST")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(bad_curr_payload.to_string()))
        .unwrap();

    let res2 = app.oneshot(req2).await.unwrap();
    assert_eq!(res2.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_t_api_07_test_event_ingestion() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db.clone(), TEST_SECRET.to_vec());
    let app = create_router(orchestrator.clone());

    // Create intent
    let create_payload = json!({
        "amount": 8000,
        "currency": "IDR",
        "description": "Webhook ingestion test",
        "payment_method": "mock_qris"
    });

    let create_req = Request::builder()
        .uri("/v1/payment-intents")
        .method("POST")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(create_payload.to_string()))
        .unwrap();

    let create_res = app.clone().oneshot(create_req).await.unwrap();
    let body = create_res.into_body().collect().await.unwrap().to_bytes();
    let created_json: Value = serde_json::from_slice(&body).unwrap();
    let intent_id_str = created_json["id"].as_str().unwrap();
    let intent_id = Uuid::parse_str(intent_id_str).unwrap();

    // Advance to PendingPayment in db
    let pay_repo = upn::storage::PaymentRepository::new(db);
    pay_repo
        .update_status(intent_id, upn::domain::PaymentState::PendingPayment)
        .await
        .unwrap();

    // Generate signed event
    let provider = MockPaymentProvider::new(MockScenario::ImmediateSuccess, TEST_SECRET.to_vec());
    let now_seconds = chrono::Utc::now().timestamp();
    let (event_json, signature) =
        provider.generate_webhook_event(intent_id, 8000, Asset::Idr, now_seconds);

    // Send to /v1/test-events
    let event_req = Request::builder()
        .uri("/v1/test-events")
        .method("POST")
        .header(header::CONTENT_TYPE, "application/json")
        .header("X-Signature-SHA256", signature)
        .body(Body::from(event_json))
        .unwrap();

    let event_res = app.clone().oneshot(event_req).await.unwrap();
    assert_eq!(event_res.status(), StatusCode::OK);

    let event_body = event_res.into_body().collect().await.unwrap().to_bytes();
    let resp_json: Value = serde_json::from_slice(&event_body).unwrap();
    assert_eq!(resp_json["resulting_state"], "payment_confirmed");
}

#[tokio::test]
async fn test_t_api_08_get_ledger_transaction() {
    let db = Database::in_memory().await.unwrap();
    let orchestrator = PaymentOrchestrator::new(db.clone(), TEST_SECRET.to_vec());
    let ledger_repo = upn::storage::LedgerRepository::new(db.clone());
    let app = create_router(orchestrator);

    let clearing_acc = ledger_repo.find_account_by_code("clearing").await.unwrap();
    let user_funds_acc = ledger_repo
        .find_account_by_code("user_funds")
        .await
        .unwrap();

    let entry = upn::ledger::NewJournalEntry {
        reference_id: "test-ref-123".to_string(),
        description: "Test transaction".to_string(),
        lines: vec![
            upn::ledger::NewJournalLine {
                account_id: clearing_acc.id,
                amount: upn::domain::Amount::new(5000, Asset::Idr).unwrap(),
                entry_type: upn::ledger::EntryType::Debit,
            },
            upn::ledger::NewJournalLine {
                account_id: user_funds_acc.id,
                amount: upn::domain::Amount::new(5000, Asset::Idr).unwrap(),
                entry_type: upn::ledger::EntryType::Credit,
            },
        ],
    };

    let posted = ledger_repo.post_entry(&entry).await.unwrap();

    let req = Request::builder()
        .uri(format!("/v1/ledger/transactions/{}", posted.id))
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = res.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["id"], posted.id.to_string());
    assert_eq!(json["lines"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn test_t_api_09_not_found() {
    let app = setup_test_app().await;

    let req = Request::builder()
        .uri(format!("/v1/payment-intents/{}", Uuid::new_v4()))
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}
