use crate::domain::error::DomainError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// The canonical 10 payment states for UPN Sandbox (SM-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentState {
    Created,
    PendingPayment,
    PaymentConfirmed,
    SettlementPending,
    SettlementSubmitted,
    Settled,
    Failed,
    Expired,
    Cancelled,
    RequiresReview,
}

impl PaymentState {
    /// Returns true if this state is terminal and cannot be reopened (SM-05).
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            PaymentState::Settled
                | PaymentState::Failed
                | PaymentState::Expired
                | PaymentState::Cancelled
        )
    }

    /// Evaluates whether a transition from `from` to `to` is permitted by the §9.2 state machine.
    /// Default-deny: any pair not explicitly listed returns false (SM-04).
    pub fn can_transition(from: PaymentState, to: PaymentState) -> bool {
        // Self-transitions are not permitted (SM-04)
        if from == to {
            return false;
        }

        match from {
            PaymentState::Created => matches!(
                to,
                PaymentState::PendingPayment | PaymentState::Cancelled | PaymentState::Expired
            ),
            PaymentState::PendingPayment => matches!(
                to,
                PaymentState::PaymentConfirmed
                    | PaymentState::Failed
                    | PaymentState::Expired
                    | PaymentState::Cancelled
                    | PaymentState::RequiresReview
            ),
            PaymentState::PaymentConfirmed => {
                matches!(to, PaymentState::SettlementPending)
            }
            PaymentState::SettlementPending => matches!(
                to,
                PaymentState::SettlementSubmitted
                    | PaymentState::Failed
                    | PaymentState::RequiresReview
            ),
            PaymentState::SettlementSubmitted => matches!(
                to,
                PaymentState::Settled | PaymentState::Failed | PaymentState::RequiresReview
            ),
            PaymentState::Settled => false,
            PaymentState::Failed => false,
            PaymentState::Expired => false,
            PaymentState::Cancelled => false,
            PaymentState::RequiresReview => false, // Default deny per §9.2 / OD-02
        }
    }

    /// Pure centralized state transition function (SM-01).
    /// Executes without database or network dependencies.
    pub fn transition(from: PaymentState, to: PaymentState) -> Result<PaymentState, DomainError> {
        if from.is_terminal() {
            return Err(DomainError::TerminalState(from));
        }

        if !Self::can_transition(from, to) {
            return Err(DomainError::InvalidTransition { from, to });
        }

        Ok(to)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            PaymentState::Created => "created",
            PaymentState::PendingPayment => "pending_payment",
            PaymentState::PaymentConfirmed => "payment_confirmed",
            PaymentState::SettlementPending => "settlement_pending",
            PaymentState::SettlementSubmitted => "settlement_submitted",
            PaymentState::Settled => "settled",
            PaymentState::Failed => "failed",
            PaymentState::Expired => "expired",
            PaymentState::Cancelled => "cancelled",
            PaymentState::RequiresReview => "requires_review",
        }
    }
}

impl fmt::Display for PaymentState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for PaymentState {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "created" => Ok(PaymentState::Created),
            "pending_payment" => Ok(PaymentState::PendingPayment),
            "payment_confirmed" => Ok(PaymentState::PaymentConfirmed),
            "settlement_pending" => Ok(PaymentState::SettlementPending),
            "settlement_submitted" => Ok(PaymentState::SettlementSubmitted),
            "settled" => Ok(PaymentState::Settled),
            "failed" => Ok(PaymentState::Failed),
            "expired" => Ok(PaymentState::Expired),
            "cancelled" => Ok(PaymentState::Cancelled),
            "requires_review" => Ok(PaymentState::RequiresReview),
            other => Err(DomainError::ValidationError(format!(
                "Unknown payment state: {other}"
            ))),
        }
    }
}
