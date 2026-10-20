# UPN Architecture Specification

## 1. Architectural Style: Modular Monolith (ARC-01)

The Universal Payment Network (UPN) Sandbox v0.1 is structured as a **modular monolith** contained in a single compiled Rust binary with rigorous internal module boundaries:

```
                      +-----------------------------+
                      |     Clients / HTTP API      |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      |     Orchestration Engine    |
                      +-----------------------------+
                        /            |            \
                       v             v             v
             +------------+   +------------+   +------------+
             |   Domain   |   | Providers  |   | Settlement |
             |   Module   |   |  (Mocks)   |   | (Simulator)|
             +------------+   +------------+   +------------+
                       \             |             /
                        \            |            /
                         v           v           v
                      +-----------------------------+
                      |      Double-Entry Ledger    |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      |      Persistence Layer      |
                      |          (SQLite)           |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      |     Reconciliation Engine   |
                      +-----------------------------+
```

---

## 2. Module Responsibilities & Boundary Invariants

1. **`domain` (Pure Business Logic):**
   - Owns Money types (`Amount`, `Asset`, `Rate`), `PaymentState`, state machine transitions, and domain errors.
   - **Boundary Invariant (ARC-03):** Must NEVER depend on HTTP crates (`axum`), persistence (`sqlx`), network (`reqwest`, `hyper`), or async runtimes (`tokio`).

2. **`ledger` (Double-Entry Financial Accounting):**
   - Owns `LedgerAccount`, `JournalTransaction`, `JournalLine`, debits=credits balancing invariants, and compensating reversal records.
   - Completely decoupled from operational payment states (LED-10).

3. **`storage` (Persistence & Transactions):**
   - Owns SQLite schemas, migration execution, idempotency records, and transactional guarantees.

4. **`providers` (Adapter Layer):**
   - Common interface for payment method providers with mock implementations covering 11 simulated edge-case scenarios.

5. **`orchestrator` (Payment Workflow Coordinator):**
   - Coordinates intent creation, state machine transitions, journal postings, and provider dispatch.

6. **`reconciliation` (Audit & Invariant Verification):**
   - Independently compares provider records, payment states, and ledger journals to detect and record discrepancies.

7. **`api` (HTTP Interface):**
   - Localhost-bound Axum REST API with strict request validation, standard DTOs, correlation IDs, and idempotent mutations.
