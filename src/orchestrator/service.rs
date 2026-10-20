use crate::domain::{Amount, Asset, PaymentIntent, PaymentState};
use crate::ledger::{EntryType, NewJournalEntry, NewJournalLine};
use crate::providers::{MockWebhookPayload, WebhookVerifier};
use crate::storage::{
    Database, IdempotencyOutcome, IdempotencyStore, LedgerRepository, PaymentRepository,
    StorageError,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePaymentRequest {
    pub amount_units: u128,
    pub asset: Asset,
    pub description: String,
    pub payment_method: String,
    pub idempotency_key: String,
}

#[derive(Clone)]
pub struct PaymentOrchestrator {
    db: Database,
    payment_repo: PaymentRepository,
    ledger_repo: LedgerRepository,
    idempotency_store: IdempotencyStore,
    webhook_secret: Vec<u8>,
    processed_events: Arc<Mutex<HashSet<String>>>,
}

impl PaymentOrchestrator {
    pub fn new(db: Database, webhook_secret: Vec<u8>) -> Self {
        Self {
            db: db.clone(),
            payment_repo: PaymentRepository::new(db.clone()),
            ledger_repo: LedgerRepository::new(db.clone()),
            idempotency_store: IdempotencyStore::new(db),
            webhook_secret,
            processed_events: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub fn db(&self) -> &Database {
        &self.db
    }

    /// Creates and persists a payment intent with idempotency protection (DOM-10, DOM-11, DB-05).
    pub async fn create_payment_intent(
        &self,
        req: &CreatePaymentRequest,
    ) -> Result<PaymentIntent, StorageError> {
        let payload_bytes = serde_json::to_vec(req).unwrap_or_default();
        let hash = IdempotencyStore::hash_payload(&payload_bytes);

        match self
            .idempotency_store
            .acquire(&req.idempotency_key, &hash)
            .await?
        {
            IdempotencyOutcome::Completed(body) => {
                let intent: PaymentIntent = serde_json::from_str(&body)
                    .map_err(|e| StorageError::ConstraintViolation(e.to_string()))?;
                return Ok(intent);
            }
            IdempotencyOutcome::Acquired => {}
        }

        let amount = Amount::new(req.amount_units, req.asset)?;
        let intent = PaymentIntent::new(
            amount,
            req.description.clone(),
            req.payment_method.clone(),
            req.asset,
            "sandbox".to_string(),
            Some(req.idempotency_key.clone()),
        )?;

        self.payment_repo.save_intent(&intent).await?;

        let resp_json = serde_json::to_string(&intent).unwrap_or_default();
        self.idempotency_store
            .complete(&req.idempotency_key, &resp_json)
            .await?;

        Ok(intent)
    }

    /// Processes an incoming provider webhook with full signature verification and replay protection (EVT-01..04).
    pub async fn handle_webhook(
        &self,
        payload_bytes: &[u8],
        signature_header: &str,
        now_seconds: i64,
    ) -> Result<PaymentState, StorageError> {
        // 1. Verify HMAC-SHA256 signature (EVT-01)
        WebhookVerifier::verify_signature(payload_bytes, signature_header, &self.webhook_secret)
            .map_err(|e| StorageError::ConstraintViolation(e.to_string()))?;

        // 2. Parse payload (handle malformed JSON -> store in DLQ / audit log) (EVT-04)
        let payload: MockWebhookPayload = match serde_json::from_slice(payload_bytes) {
            Ok(p) => p,
            Err(e) => {
                let raw_str = String::from_utf8_lossy(payload_bytes);
                let redacted = WebhookVerifier::redact_sensitive_json(&raw_str);
                self.payment_repo
                    .record_audit_event(
                        "WEBHOOK_DEAD_LETTER",
                        "unknown",
                        "MALFORMED_PAYLOAD",
                        &redacted,
                    )
                    .await?;
                return Err(StorageError::ConstraintViolation(format!(
                    "Malformed payload recorded in dead-letter queue: {e}"
                )));
            }
        };

        // 3. Verify timestamp replay window (EVT-02)
        if let Err(err) = WebhookVerifier::verify_timestamp(
            payload.timestamp_seconds,
            now_seconds,
            WebhookVerifier::DEFAULT_TOLERANCE_SECONDS,
        ) {
            self.payment_repo
                .record_audit_event(
                    "WEBHOOK_EXPIRED",
                    &payload.event_id,
                    "TIMESTAMP_OUTSIDE_TOLERANCE",
                    &payload.timestamp_seconds.to_string(),
                )
                .await?;
            return Err(StorageError::ConstraintViolation(err.to_string()));
        }

        // 4. Deduplicate event (replay protection) (EVT-02, PROV-01 scenario 4)
        {
            let mut events = self.processed_events.lock().await;
            if events.contains(&payload.event_id) {
                // Event already processed: idempotently return current status without double-posting
                let current_intent = self
                    .payment_repo
                    .get_intent(payload.payment_intent_id)
                    .await?;
                return Ok(current_intent.state);
            }
            events.insert(payload.event_id.clone());
        }

        // 5. Unrecognized / custom event -> store in audit log without failure (EVT-04, PROV-01 scenario 10)
        if payload.event_type.starts_with("custom.unrecognized") {
            self.payment_repo
                .record_audit_event(
                    "UNRECOGNIZED_EVENT",
                    &payload.payment_intent_id.to_string(),
                    &payload.event_type,
                    &payload.status,
                )
                .await?;
            let current = self
                .payment_repo
                .get_intent(payload.payment_intent_id)
                .await?;
            return Ok(current.state);
        }

        // 6. Load intent
        let mut intent = self
            .payment_repo
            .get_intent(payload.payment_intent_id)
            .await?;

        // 7. Check terminal state immutability (PROV-01 scenario 7: late event)
        if intent.state.is_terminal() {
            self.payment_repo
                .record_audit_event(
                    "LATE_WEBHOOK_IGNORED",
                    &intent.id.to_string(),
                    &payload.event_type,
                    &format!("Ignored late webhook in terminal state {:?}", intent.state),
                )
                .await?;
            return Ok(intent.state);
        }

        // 8. Map webhook status to target domain state
        let target_state = match payload.status.as_str() {
            "CONFIRMED" => PaymentState::PaymentConfirmed,
            "SETTLED" => PaymentState::Settled,
            "FAILED" => PaymentState::Failed,
            _ => PaymentState::RequiresReview,
        };

        // 9. Check transition validity or conflicting status (PROV-01 scenario 9, SM-10, OD-02)
        if !intent.can_transition_to(target_state) {
            if intent.can_transition_to(PaymentState::RequiresReview) {
                let flagged_state = PaymentState::RequiresReview;
                intent.transition_to(flagged_state)?;
                self.payment_repo
                    .update_status(intent.id, flagged_state)
                    .await?;
                self.payment_repo
                    .record_audit_event(
                        "CONFLICTING_EVENT_FLAGGED",
                        &intent.id.to_string(),
                        "STATE_FLAGGED_FOR_REVIEW",
                        &format!(
                            "Attempted invalid transition from {:?} to {:?}",
                            intent.state, target_state
                        ),
                    )
                    .await?;
                return Ok(flagged_state);
            } else {
                // Per SM-10 & OD-02: state does not change, exception stored
                self.payment_repo
                    .record_audit_event(
                        "UNPERMITTED_TRANSITION_EXCEPTION",
                        &intent.id.to_string(),
                        "RECONCILIATION_EXCEPTION",
                        &format!(
                            "Event target state {:?} not permitted from {:?}; state unchanged per SM-10/OD-02",
                            target_state, intent.state
                        ),
                    )
                    .await?;
                return Ok(intent.state);
            }
        }

        // 10. Execute valid transition
        intent.transition_to(target_state)?;
        self.payment_repo
            .update_status(intent.id, target_state)
            .await?;

        // 11. If PaymentConfirmed, post balanced double-entry ledger entry atomically (LED-01, LED-08)
        if target_state == PaymentState::PaymentConfirmed {
            let clearing_acc = self.ledger_repo.find_account_by_code("clearing").await?;
            let user_funds_acc = self.ledger_repo.find_account_by_code("user_funds").await?;

            let entry = NewJournalEntry {
                reference_id: intent.id.to_string(),
                description: format!("Payment confirmation for intent {}", intent.id),
                lines: vec![
                    NewJournalLine {
                        account_id: clearing_acc.id,
                        amount: intent.amount,
                        entry_type: EntryType::Debit,
                    },
                    NewJournalLine {
                        account_id: user_funds_acc.id,
                        amount: intent.amount,
                        entry_type: EntryType::Credit,
                    },
                ],
            };
            self.ledger_repo.post_entry(&entry).await?;
        }

        Ok(target_state)
    }

    /// Cancels a payment intent (STA-02, T-PAY-07).
    pub async fn cancel_intent(&self, id: Uuid) -> Result<PaymentState, StorageError> {
        let mut intent = self.payment_repo.get_intent(id).await?;
        intent.transition_to(PaymentState::Cancelled)?;
        self.payment_repo
            .update_status(id, PaymentState::Cancelled)
            .await?;
        Ok(PaymentState::Cancelled)
    }
}
