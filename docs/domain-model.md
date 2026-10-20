# UPN Domain Model & Financial Specifications

This document defines the core domain concepts, entities, invariants, asset precision rules, and the complete payment state-transition matrix for the Universal Payment Network (UPN) Sandbox.

---

## 1. Core Principles

1. **Exact Integer Arithmetic (DOM-01, DOM-02):** Floating-point data types (`f32`, `f64`) are strictly banned from financial logic, databases, and APIs.
   - Fiat currencies are denominated in integer **minor units** (e.g., USD in cents, IDR in base rupiah).
   - On-chain assets are denominated in integer **base units** (e.g., wei).
2. **Explicit Asset Association (DOM-03, DOM-06):** Every monetary amount is explicitly bound to an immutable asset or currency identifier. Arithmetic operations between mismatched assets are rejected at the type level.
3. **Checked Mathematical Operations (DOM-04):** All arithmetic operations use checked methods (`checked_add`, `checked_sub`, `checked_mul`, `checked_div`). Arithmetic overflow or underflow generates a typed `DomainError::Overflow`, never silent wrapping or panics.
4. **State Machine Default-Deny (SM-04):** Any state transition not explicitly listed in the authorized transition table is rejected with a typed domain error.

---

## 2. Asset & Precision Registry (DOM-05, OD-05)

| Asset Code | Asset Class | Exponent (Decimals) | Minor Unit Representation | Validation Rules |
|---|---|---|---|---|
| `IDR` | Fiat | 0 | 1 unit = 1 Rupiah | Min: 1, Max: 100,000,000,000 |
| `USD` | Fiat | 2 | 1 unit = 0.01 USD (Cent) | Min: 1, Max: 10,000,000,000 |
| `TEST_TOKEN` | Testnet Crypto | 18 | 1 unit = 10^-18 Token (Wei) | Min: 1, Max: 2^128 - 1 |

---

## 3. Payment State Machine Transition Matrix (SM-02, SM-03, SM-04)

The state machine implements a strict **default-deny** policy. The canonical 10 states are:
1. `created`
2. `pending_payment`
3. `payment_confirmed`
4. `settlement_pending`
5. `settlement_submitted`
6. `settled`
7. `failed`
8. `expired`
9. `cancelled`
10. `requires_review`

### Transition Table (SM-02, SM-03)

| Current State (`From`) | Authorized Next States (`To`) | Required Evidence / Trigger | Terminal? |
|---|---|---|---|
| `created` | `pending_payment` | Provider route chosen and payment attempt initiated | No |
| `created` | `cancelled` | Client requested cancellation prior to payment attempt | No |
| `created` | `expired` | Expiry timeout elapsed before payment initiation | No |
| `pending_payment` | `payment_confirmed` | Verified provider event confirming payment receipt | No |
| `pending_payment` | `failed` | Definitive provider decline or payment failure | No |
| `pending_payment` | `expired` | Expiry duration reached with no payment confirmed | No |
| `pending_payment` | `cancelled` | Client cancellation before provider confirmation | No |
| `pending_payment` | `requires_review` | Ambiguous timeout, signature anomaly, or conflicting signal | No |
| `payment_confirmed` | `settlement_pending` | Settlement attempt initialized | No |
| `settlement_pending` | `settlement_submitted` | Settlement instruction submitted to settlement adapter | No |
| `settlement_pending` | `failed` | Immediate adapter submission failure | No |
| `settlement_pending` | `requires_review` | Adapter communication failure / unresolvable submission | No |
| `settlement_submitted` | `settled` | Definitive finality evidence observed from settlement adapter | No |
| `settlement_submitted` | `failed` | Definitive settlement failure / reverted transaction | No |
| `settlement_submitted` | `requires_review` | Dropped transaction, reorg, or ambiguous receipt | No |
| `settled` | *None* | Final settlement state | **Yes** |
| `failed` | *None* | Terminal failure state | **Yes** |
| `expired` | *None* | Terminal expiry state | **Yes** |
| `cancelled` | *None* | Terminal cancellation state | **Yes** |
| `requires_review` | *None (Default Deny)* | Halts automated processing; requires explicit investigation | Non-terminal (Held) |

*Note: Self-transitions (e.g. `pending_payment` -> `pending_payment`) are strictly forbidden. Duplicate events are deduplicated via event IDs (DB-07).*

---

## 4. Domain Entities (Phase 1 Baseline)

- **`Amount`**: Strongly-typed tuple `(u128, Asset)` enforcing non-zero validation and checked math.
- **`Rate`**: Exact rational representation `(numerator: u64, denominator: u64)`.
- **`PaymentState`**: Enumeration of the 10 canonical payment states.
- **`PaymentIntent`**: In-memory domain representation of a payment request.
- **`DomainError`**: Exhaustive typed enum for domain validation and transition failures.
