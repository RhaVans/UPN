use crate::providers::error::ProviderError;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

pub struct WebhookVerifier;

impl WebhookVerifier {
    /// Default webhook timestamp tolerance window (5 minutes = 300 seconds) (EVT-02).
    pub const DEFAULT_TOLERANCE_SECONDS: i64 = 300;

    /// Computes the HMAC-SHA256 hex signature for a given payload and secret (EVT-01).
    pub fn compute_signature(payload: &[u8], secret: &[u8]) -> Result<String, ProviderError> {
        let mut mac = HmacSha256::new_from_slice(secret)
            .map_err(|e| ProviderError::Network(format!("HMAC init error: {e}")))?;
        mac.update(payload);
        let result = mac.finalize();
        Ok(hex::encode(result.into_bytes()))
    }

    /// Verifies HMAC-SHA256 signature using constant-time equality check (EVT-01).
    pub fn verify_signature(
        payload: &[u8],
        expected_hex_signature: &str,
        secret: &[u8],
    ) -> Result<(), ProviderError> {
        let computed_hex = Self::compute_signature(payload, secret)?;
        let expected_bytes =
            hex::decode(expected_hex_signature).map_err(|_| ProviderError::InvalidSignature)?;
        let computed_bytes =
            hex::decode(&computed_hex).map_err(|_| ProviderError::InvalidSignature)?;

        if expected_bytes.ct_eq(&computed_bytes).unwrap_u8() == 1 {
            Ok(())
        } else {
            Err(ProviderError::InvalidSignature)
        }
    }

    /// Verifies that the webhook timestamp is within the acceptable tolerance window (EVT-02).
    pub fn verify_timestamp(
        timestamp_seconds: i64,
        now_seconds: i64,
        tolerance_seconds: i64,
    ) -> Result<(), ProviderError> {
        let diff = match now_seconds.checked_sub(timestamp_seconds) {
            Some(d) => d.abs(),
            None => i64::MAX,
        };
        if diff > tolerance_seconds {
            Err(ProviderError::TimestampExpired {
                timestamp: timestamp_seconds,
            })
        } else {
            Ok(())
        }
    }

    /// Redacts sensitive fields from webhook or event JSON payloads before logging (EVT-03, SEC-02).
    pub fn redact_sensitive_json(json_str: &str) -> String {
        let sensitive_keys = [
            "secret",
            "api_key",
            "token",
            "password",
            "card_number",
            "cvv",
            "pan",
        ];

        if let Ok(mut val) = serde_json::from_str::<serde_json::Value>(json_str) {
            Self::redact_value(&mut val, &sensitive_keys);
            val.to_string()
        } else {
            "[UNPARSEABLE_DATA_REDACTED]".to_string()
        }
    }

    fn redact_value(val: &mut serde_json::Value, sensitive_keys: &[&str]) {
        match val {
            serde_json::Value::Object(map) => {
                for (k, v) in map.iter_mut() {
                    let k_lower = k.to_lowercase();
                    if sensitive_keys.iter().any(|s| k_lower.contains(s)) {
                        *v = serde_json::Value::String("[REDACTED]".to_string());
                    } else {
                        Self::redact_value(v, sensitive_keys);
                    }
                }
            }
            serde_json::Value::Array(arr) => {
                for item in arr.iter_mut() {
                    Self::redact_value(item, sensitive_keys);
                }
            }
            _ => {}
        }
    }
}
