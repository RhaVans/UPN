use crate::api::error::ApiError;
use crate::domain::Asset;
use crate::ledger::JournalEntry;
use crate::orchestrator::{CreatePaymentRequest, PaymentOrchestrator};
use crate::storage::{LedgerRepository, PaymentRepository};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub orchestrator: PaymentOrchestrator,
    pub payment_repo: PaymentRepository,
    pub ledger_repo: LedgerRepository,
}

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub version: &'static str,
    pub mode: &'static str,
}

#[derive(Deserialize, Serialize)]
pub struct CreateIntentApiRequest {
    pub amount: u128,
    pub currency: String,
    pub description: String,
    pub payment_method: String,
}

#[derive(Serialize)]
pub struct CancelResponse {
    pub id: Uuid,
    pub status: String,
    pub mode: &'static str,
}

#[derive(Serialize)]
pub struct TestEventResponse {
    pub status: &'static str,
    pub resulting_state: String,
    pub mode: &'static str,
}

pub fn create_router(orchestrator: PaymentOrchestrator) -> Router {
    let db = orchestrator.db().clone();
    let state = Arc::new(AppState {
        orchestrator,
        payment_repo: PaymentRepository::new(db.clone()),
        ledger_repo: LedgerRepository::new(db),
    });

    Router::new()
        .route("/health", get(health_handler))
        .route("/v1/health", get(health_handler))
        .route("/v1/payment-intents", post(create_intent_handler))
        .route("/v1/payment-intents/:id", get(get_intent_handler))
        .route(
            "/v1/payment-intents/:id/cancel",
            post(cancel_intent_handler),
        )
        .route("/v1/test-events", post(test_event_handler))
        .route(
            "/v1/ledger/transactions/:id",
            get(get_ledger_transaction_handler),
        )
        .with_state(state)
}

async fn health_handler() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "pass",
        version: "0.1.0",
        mode: "sandbox",
    })
}

async fn create_intent_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(payload): Json<CreateIntentApiRequest>,
) -> Result<(StatusCode, impl IntoResponse), ApiError> {
    let idempotency_key = headers
        .get("Idempotency-Key")
        .and_then(|h| h.to_str().ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let asset = Asset::from_str(&payload.currency)
        .map_err(|e| ApiError::BadRequest(format!("Unsupported or invalid currency: {e}")))?;

    let req = CreatePaymentRequest {
        amount_units: payload.amount,
        asset,
        description: payload.description,
        payment_method: payload.payment_method,
        idempotency_key,
    };

    let intent = state.orchestrator.create_payment_intent(&req).await?;
    Ok((StatusCode::CREATED, Json(intent)))
}

async fn get_intent_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    let intent = state.payment_repo.get_intent(id).await?;
    Ok(Json(intent))
}

async fn cancel_intent_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    let resulting_state = state.orchestrator.cancel_intent(id).await?;
    Ok(Json(CancelResponse {
        id,
        status: resulting_state.as_str().to_string(),
        mode: "sandbox",
    }))
}

async fn test_event_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body_bytes: axum::body::Bytes,
) -> Result<impl IntoResponse, ApiError> {
    let signature = headers
        .get("X-Signature-SHA256")
        .or_else(|| headers.get("x-signature-sha256"))
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();

    let now_seconds = chrono::Utc::now().timestamp();
    let resulting_state = state
        .orchestrator
        .handle_webhook(&body_bytes, signature, now_seconds)
        .await?;

    Ok(Json(TestEventResponse {
        status: "EVENT_PROCESSED",
        resulting_state: resulting_state.as_str().to_string(),
        mode: "sandbox",
    }))
}

async fn get_ledger_transaction_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<JournalEntry>, ApiError> {
    let entry = state.ledger_repo.get_entry(id).await?;
    Ok(Json(entry))
}
