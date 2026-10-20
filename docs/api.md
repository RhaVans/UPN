# Universal Payment Network (UPN) REST API Specification

> **STATUS: SANDBOX / NON-PRODUCTION.**
> Local test prototype bound to `127.0.0.1` (API-04). All responses explicitly tagged `mode: "sandbox"` (API-07).

---

## 1. Design & Protocol Principles

- **Base URL:** `http://127.0.0.1:8080` (Localhost loopback only)
- **Content-Type:** `application/json`
- **Idempotency:** Driven by the `Idempotency-Key` header on mutating `POST` endpoints (DB-05, IDEM-01..03).
- **Exact Integers:** Monetary amounts are specified as integer minor units (`amount: 5000` = 5,000 IDR or 50.00 USD cents). No floating-point numbers are accepted or emitted.

---

## 2. Standard Error Format

When an error occurs, the server responds with a standard JSON envelope:

```json
{
  "error": "BAD_REQUEST",
  "message": "Unsupported or invalid currency: Unknown asset",
  "mode": "sandbox"
}
```

### HTTP Status Code Mapping (API-06)

| Code | Meaning | Example Trigger |
|---|---|---|
| `200 OK` | Successful retrieval or cancellation | GET intent, POST cancel |
| `201 Created` | Successful intent creation | POST /v1/payment-intents |
| `400 Bad Request` | Validation failure / malformed JSON | Negative/zero amount, invalid currency |
| `401 Unauthorized` | Invalid HMAC signature | Tampered webhook signature |
| `404 Not Found` | Resource does not exist | Unknown intent ID or ledger ID |
| `409 Conflict` | Idempotency or state conflict | Different payload for same key, or invalid state transition |
| `422 Unprocessable` | Financial rule violation | Unbalanced entry, mixed asset without conversion |
| `500 Server Error` | Internal infrastructure error | Database connection failure |

---

## 3. Endpoints

### 3.1 Health Check
- **Route:** `GET /health` or `GET /v1/health`
- **Description:** Verifies service availability and sandbox mode.
- **Response `200 OK`:**
  ```json
  {
    "status": "pass",
    "version": "0.1.0",
    "mode": "sandbox"
  }
  ```

---

### 3.2 Create Payment Intent
- **Route:** `POST /v1/payment-intents`
- **Headers:**
  - `Idempotency-Key: <unique-string>` (Optional, generated if omitted)
- **Request Body:**
  ```json
  {
    "amount": 5000,
    "currency": "IDR",
    "description": "Sandbox test checkout",
    "payment_method": "mock_qris"
  }
  ```
- **Response `201 Created`:**
  ```json
  {
    "id": "e7b0e1b2-...",
    "amount": { "units": 5000, "asset": "IDR" },
    "description": "Sandbox test checkout",
    "payment_method": "mock_qris",
    "settlement_asset": "IDR",
    "mode": "sandbox",
    "state": "Created",
    "created_at": "2026-10-20T06:00:00Z",
    "updated_at": "2026-10-20T06:00:00Z",
    "idempotency_key": "user-key-123"
  }
  ```

---

### 3.3 Retrieve Payment Intent
- **Route:** `GET /v1/payment-intents/{id}`
- **Response `200 OK`:** Returns current payment intent representation.
- **Response `404 Not Found`:** Returned if intent ID does not exist.

---

### 3.4 Cancel Payment Intent
- **Route:** `POST /v1/payment-intents/{id}/cancel`
- **Description:** Cancels an unconfirmed payment intent.
- **Response `200 OK`:**
  ```json
  {
    "id": "e7b0e1b2-...",
    "status": "Cancelled",
    "mode": "sandbox"
  }
  ```
- **Response `409 Conflict`:** Returned if intent has already reached a terminal state or cannot be cancelled.

---

### 3.5 Test Event Ingestion (Test-Only)
- **Route:** `POST /v1/test-events`
- **Headers:**
  - `X-Signature-SHA256: <hex-hmac-sha256>`
- **Request Body:**
  ```json
  {
    "event_id": "evt-123",
    "event_type": "payment.confirmed",
    "payment_intent_id": "e7b0e1b2-...",
    "provider_reference": "prov-ref-123",
    "amount_units": 5000,
    "asset": "IDR",
    "status": "CONFIRMED",
    "timestamp_seconds": 1792476000
  }
  ```
- **Response `200 OK`:**
  ```json
  {
    "status": "EVENT_PROCESSED",
    "resulting_state": "PaymentConfirmed",
    "mode": "sandbox"
  }
  ```

---

### 3.6 Retrieve Ledger Transaction (Test-Only)
- **Route:** `GET /v1/ledger/transactions/{id}`
- **Response `200 OK`:**
  ```json
  {
    "id": "8c41d1a9-...",
    "reference_id": "e7b0e1b2-...",
    "description": "Payment confirmation for intent e7b0e1b2-...",
    "posted_at": "2026-10-20T06:05:00Z",
    "lines": [
      {
        "id": "...",
        "journal_entry_id": "8c41d1a9-...",
        "account_id": "...",
        "amount": { "units": 5000, "asset": "IDR" },
        "entry_type": "DEBIT",
        "sequence_num": 0,
        "created_at": "2026-10-20T06:05:00Z"
      },
      {
        "id": "...",
        "journal_entry_id": "8c41d1a9-...",
        "account_id": "...",
        "amount": { "units": 5000, "asset": "IDR" },
        "entry_type": "CREDIT",
        "sequence_num": 1,
        "created_at": "2026-10-20T06:05:00Z"
      }
    ]
  }
  ```
