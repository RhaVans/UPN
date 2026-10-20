# Universal Payment Network (UPN) Threat Model & Security Review

> **STATUS: SANDBOX / NON-PRODUCTION.**
> Security assessment and defensive controls for the UPN Sandbox prototype.

---

## 1. System Architecture & Trust Boundaries

```text
[ Client / Payer / API Consumer ]
              |
         (HTTP JSON)  <-- Boundary 1: Localhost Loopback / Network Ingress
              v
     [ Axum REST API Router ]
              |
      (Service Invocations)
              v
 [ Payment Orchestrator & State Machine ] <--- Boundary 2: Provider Ingress (Webhooks)
        |                      |
 (Invariants Engine)   (HMAC-SHA256 Verification)
        v                      v
[ Double-Entry Ledger ]    [ Mock Simulator ]
        |
 (ACID SQLite WAL) <--- Boundary 3: Persistence Layer
        v
 [ SQLite Database & Triggers ]
```

---

## 2. Threat Analysis & Mitigations

### 2.1 Injection & Malformed Input (OWASP A03:2021)
- **Threat:** SQL injection or JSON deserialization vulnerabilities attempting arbitrary execution or parameter tampering.
- **Controls:**
  - SQLx parameterized queries (`sqlx::query`) for 100% of database interactions; zero string concatenation.
  - Strict Rust type system with Serde deserializers enforcing schema validation before handlers execute.
  - Character limit constraints (e.g. 500 characters max on descriptions).

### 2.2 Replay Attacks & Duplicate Delivery (EVT-02, DB-05)
- **Threat:** Malicious or buggy upstream providers re-delivering confirmed webhooks to cause double-crediting of merchant balances.
- **Controls:**
  - **Idempotency Store:** Keyed SHA-256 hash checking (`idempotency_records`) rejects payload mutations with 409 Conflict.
  - **Replay Window:** Webhook timestamps validated against a 300-second tolerance window (`WebhookVerifier::verify_timestamp`).
  - **Event Deduplication:** Processed event IDs cached in memory and database; repeated deliveries return cached state without triggering additional ledger postings (tested in `test_t_prv_04`).

### 2.3 Timing Attacks on HMAC Signatures (EVT-01, SEC-01)
- **Threat:** Side-channel timing discrepancies in byte-by-byte string comparison revealing valid webhook signatures.
- **Controls:**
  - Constant-time comparison implemented via `subtle::ConstantTimeEq` (prevents early termination on mismatch).

### 2.4 Race Conditions & Double-Crediting (LED-01, DB-04)
- **Threat:** Concurrent requests simultaneously processing confirmation, leading to duplicate balance increases.
- **Controls:**
  - In-flight request locking (`status = 'IN_FLIGHT'`) in SQLite idempotency store.
  - All state transitions and accompanying ledger postings execute within a single atomic database transaction (`tx.begin()` ... `tx.commit()`).
  - SQLite WAL mode ensures serializable transaction execution.

### 2.5 Ledger Tampering & History Manipulation (LED-04, LED-05)
- **Threat:** Application bugs or rogue queries attempting to alter or delete historical ledger transactions.
- **Controls:**
  - Database-level SQLite triggers (`trg_prevent_update_journal_entries`, `trg_prevent_delete_journal_entries`, etc.) abort any `UPDATE` or `DELETE` with `RAISE(ABORT)`.
  - Application logic requires adjustments to occur solely via compensating reversal entries (`reversals` table).

### 2.6 Sensitive Data Exposure in Logs (SEC-02, EVT-03)
- **Threat:** API keys, secrets, tokens, or credit card numbers leaking into audit logs or stdout.
- **Controls:**
  - `WebhookVerifier::redact_sensitive_json` recursively redacts keys matching `secret`, `api_key`, `token`, `password`, `card_number`, `cvv`, `pan` prior to persistence.
  - Zero hardcoded production secrets in source code; sandbox defaults strictly segregated.

---

## 3. Defense-in-Depth Summary

| Layer | Primary Defense | Verification Test |
|---|---|---|
| **Domain Layer** | Default-deny state machine, checked integer math | `phase1_domain_tests.rs` |
| **Ledger Engine** | Balanced debits=credits, exact integer minor units | `phase2_ledger_tests.rs` |
| **Storage Layer** | SQLite WAL mode, foreign keys, immutability triggers | `test_t_led_05_immutability...` |
| **Provider Adapter** | Constant-time HMAC-SHA256, replay window | `test_t_prv_05_invalid_signature...` |
| **API Boundary** | Localhost binding, strict error mapping, sandbox tags | `phase4_api_tests.rs` |
