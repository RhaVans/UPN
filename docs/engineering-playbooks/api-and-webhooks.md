# Engineering Playbook: REST API & Webhook Security

> Grounded in `api-design-and-evolution` skill guidelines.

---

## 1. Idempotency Key Lifecycle

1. **Extraction:** Read `Idempotency-Key` header on all mutating `POST` endpoints.
2. **Deterministic Hash:** Compute SHA-256 hex digest of the request payload.
3. **Store Lookup:**
   - Key absent: Insert `status = 'IN_FLIGHT'` with 60-second lock window.
   - Key present & completed with identical hash: Return cached response.
   - Key present & completed with different hash: Return `409 Conflict`.
   - Key present & in-flight: Return `409 Conflict` (concurrent request).

## 2. Webhook Signature Verification

- Generate HMAC-SHA256 hex signature using shared secret.
- Compare incoming signature with computed signature using constant-time equality check (`subtle::ConstantTimeEq`) to prevent timing side channels.
- Enforce timestamp tolerance window (default 300 seconds) against replay attacks.

## 3. Sensitive Data Redaction

- Log payloads with `WebhookVerifier::redact_sensitive_json()` to recursively mask keys containing `secret`, `token`, `password`, `card_number`, `cvv`, `pan`.
