use crate::domain::Asset;
use crate::providers::error::ProviderError;
use crate::providers::webhook::WebhookVerifier;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MockScenario {
    ImmediateSuccess,
    ImmediateDecline { code: String, reason: String },
    Timeout,
    DuplicateWebhook,
    InvalidSignature,
    MalformedPayload,
    LateEvent,
    OutOfOrderEvent,
    ConflictingEvent,
    UnknownEvent,
    RateLimited,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderInitiationResponse {
    pub provider_reference: String,
    pub status: String,
    pub checkout_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockWebhookPayload {
    pub event_id: String,
    pub event_type: String,
    pub payment_intent_id: Uuid,
    pub provider_reference: String,
    pub amount_units: u128,
    pub asset: Asset,
    pub status: String,
    pub timestamp_seconds: i64,
}

pub struct MockPaymentProvider {
    scenario: MockScenario,
    webhook_secret: Vec<u8>,
}

impl MockPaymentProvider {
    pub fn new(scenario: MockScenario, webhook_secret: Vec<u8>) -> Self {
        Self {
            scenario,
            webhook_secret,
        }
    }

    pub fn set_scenario(&mut self, scenario: MockScenario) {
        self.scenario = scenario;
    }

    /// Simulates initiating payment with upstream provider (PROV-01).
    pub fn initiate_payment(
        &self,
        intent_id: Uuid,
        _amount_units: u128,
        _asset: Asset,
    ) -> Result<ProviderInitiationResponse, ProviderError> {
        match &self.scenario {
            MockScenario::ImmediateSuccess => Ok(ProviderInitiationResponse {
                provider_reference: format!("prov-ref-{}", intent_id),
                status: "PENDING_PAYER_ACTION".to_string(),
                checkout_url: Some(format!("https://sandbox.mock-upn.local/pay/{}", intent_id)),
            }),
            MockScenario::ImmediateDecline { code, reason } => Err(ProviderError::Declined {
                code: code.clone(),
                reason: reason.clone(),
            }),
            MockScenario::Timeout => Err(ProviderError::Timeout),
            MockScenario::RateLimited => Err(ProviderError::RateLimited),
            _ => Ok(ProviderInitiationResponse {
                provider_reference: format!("prov-ref-{}", intent_id),
                status: "PENDING_PAYER_ACTION".to_string(),
                checkout_url: Some(format!("https://sandbox.mock-upn.local/pay/{}", intent_id)),
            }),
        }
    }

    /// Generates a signed webhook payload corresponding to current scenario (PROV-01, EVT-01).
    pub fn generate_webhook_event(
        &self,
        intent_id: Uuid,
        amount_units: u128,
        asset: Asset,
        now_seconds: i64,
    ) -> (String, String) {
        let (event_type, status, timestamp) = match &self.scenario {
            MockScenario::LateEvent => (
                "payment.confirmed",
                "CONFIRMED",
                now_seconds.saturating_sub(600),
            ), // Late / old timestamp
            MockScenario::OutOfOrderEvent => ("settlement.settled", "SETTLED", now_seconds),
            MockScenario::ConflictingEvent => ("payment.failed", "FAILED", now_seconds),
            MockScenario::UnknownEvent => ("custom.unrecognized.action", "UNKNOWN", now_seconds),
            _ => ("payment.confirmed", "CONFIRMED", now_seconds),
        };

        if matches!(self.scenario, MockScenario::MalformedPayload) {
            let malformed_json = "{ invalid_json_payload: true, missing_closing_brace: ";
            let signature =
                WebhookVerifier::compute_signature(malformed_json.as_bytes(), &self.webhook_secret)
                    .unwrap_or_default();
            return (malformed_json.to_string(), signature);
        }

        let payload = MockWebhookPayload {
            event_id: format!("evt-{}", Uuid::new_v4()),
            event_type: event_type.to_string(),
            payment_intent_id: intent_id,
            provider_reference: format!("prov-ref-{}", intent_id),
            amount_units,
            asset,
            status: status.to_string(),
            timestamp_seconds: timestamp,
        };

        let json_bytes = serde_json::to_vec(&payload).unwrap_or_default();
        let signature = if matches!(self.scenario, MockScenario::InvalidSignature) {
            // Sign with a deliberately incorrect key
            WebhookVerifier::compute_signature(&json_bytes, b"wrong-tampered-secret")
                .unwrap_or_default()
        } else {
            WebhookVerifier::compute_signature(&json_bytes, &self.webhook_secret)
                .unwrap_or_default()
        };

        (String::from_utf8(json_bytes).unwrap_or_default(), signature)
    }
}
