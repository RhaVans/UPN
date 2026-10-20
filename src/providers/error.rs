use thiserror::Error;

#[derive(Error, Debug, PartialEq, Eq)]
pub enum ProviderError {
    #[error("Provider declined transaction. Code: {code}, Reason: {reason}")]
    Declined { code: String, reason: String },

    #[error("Provider request timed out (unknown outcome) (PROV-01, TIM-01)")]
    Timeout,

    #[error("Provider rate limited (HTTP 429) (PROV-01)")]
    RateLimited,

    #[error("Invalid webhook HMAC signature (EVT-01)")]
    InvalidSignature,

    #[error("Webhook timestamp outside acceptable tolerance window: {timestamp} (EVT-02)")]
    TimestampExpired { timestamp: i64 },

    #[error("Malformed webhook payload: {0} (PROV-01)")]
    MalformedPayload(String),

    #[error("Provider communication error: {0}")]
    Network(String),
}
