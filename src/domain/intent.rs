use crate::domain::asset::Asset;
use crate::domain::error::DomainError;
use crate::domain::money::Amount;
use crate::domain::state::PaymentState;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// In-memory domain representation of a payment request (DOM-E1, DOM-11, DOM-12, SCP-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentIntent {
    pub id: Uuid,
    pub amount: Amount,
    pub description: String,
    pub payment_method: String,
    pub settlement_asset: Asset,
    pub mode: String,
    pub state: PaymentState,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub idempotency_key: Option<String>,
}

impl PaymentIntent {
    pub const MODE_SANDBOX: &'static str = "sandbox";

    pub fn new(
        amount: Amount,
        description: String,
        payment_method: String,
        settlement_asset: Asset,
        mode: String,
        idempotency_key: Option<String>,
    ) -> Result<Self, DomainError> {
        if mode != Self::MODE_SANDBOX {
            return Err(DomainError::ValidationError(format!(
                "Invalid execution mode '{}'. UPN Sandbox only permits mode 'sandbox' (SCP-03).",
                mode
            )));
        }

        if description.trim().is_empty() {
            return Err(DomainError::ValidationError(
                "Payment description cannot be empty".to_string(),
            ));
        }

        if description.len() > 500 {
            return Err(DomainError::ValidationError(
                "Payment description exceeds maximum permitted length of 500 characters"
                    .to_string(),
            ));
        }

        let now = Utc::now();
        Ok(Self {
            id: Uuid::new_v4(),
            amount,
            description,
            payment_method,
            settlement_asset,
            mode,
            state: PaymentState::Created,
            created_at: now,
            updated_at: now,
            idempotency_key,
        })
    }

    /// Checks whether advancing the intent's payment state to new_state is permissible.
    pub fn can_transition_to(&self, new_state: PaymentState) -> bool {
        PaymentState::can_transition(self.state, new_state)
    }

    /// Advance the intent's payment state through the central state transition rules (SM-01).
    pub fn transition_to(&mut self, new_state: PaymentState) -> Result<(), DomainError> {
        let valid_next = PaymentState::transition(self.state, new_state)?;
        self.state = valid_next;
        self.updated_at = Utc::now();
        Ok(())
    }
}
