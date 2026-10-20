# UPN Public Hybrid Live Demo: Baseline Audit (Phase 0)

- **Date:** 2026-10-20
- **Commit SHA:** `c860d28d58c1b3bd04d0bd8b515794749fec9b16`
- **Default Branch:** `main`
- **Working Branch:** `live-demo`
- **Audit Toolchain:** `rustc 1.85.1`, `cargo 1.85.1`, `rustfmt 1.8.0`, `clippy 0.1.85`, `node 20.19.2`, `npm 10.9.9`

---

## 1. Environment & Capability Check (P0-01)

| Capability | Status | Evidence ID | Details |
|---|---|---|---|
| Shell | PASSED | EV-001 | Linux ARM64 (PRoot Debian Trixie container) |
| Git Clone / Push | PASSED | EV-001 | Remote `origin` at `https://github.com/RhaVans/UPN.git` |
| Rust Toolchain | PASSED | EV-001 | `rustc 1.85.1`, `cargo 1.85.1`, `rustfmt 1.8.0`, `clippy 0.1.85` |
| Node & npm | PASSED | EV-001 | Node v20.19.2, npm 10.9.9 |
| Docker | BLOCKED | EV-001 | `docker` daemon cannot run inside Android PRoot container. Container builds will be verified in GitHub Actions CI. |
| PostgreSQL | NOT RUN / AVAILABLE | EV-001 | `psql` client not currently installed in container; candidate `postgresql-17` available in Debian trixie apt repository. |
| Network Egress | PASSED | EV-001 | Outbound HTTPS connectivity verified to `docs.render.com` and `neon.tech`. |
| GitHub CLI | NOT RUN | EV-001 | `gh` not installed; standard Git operations via HTTPS available. |
| Provider Dashboard Access | BLOCKED | EV-001 | Automated browser logins cannot run without GUI/2FA; human actions required for dashboard accounts. |

---

## 2. Git & Repository Inventory (P0-02, P0-03)

### 2.1 Git Metadata
- **Commit Count:** 6 commits on `main`
- **Deployment Files:** None (`Dockerfile`, `fly.toml`, `render.yaml`, `.github/workflows` do not yet exist).

### 2.2 Cargo Manifest & Lockfile
- `Cargo.toml`: Package `upn` v0.1.0, Edition 2021.
- `sqlx` Features: `sqlite`, `runtime-tokio`, `migrate`. (Requires migration to `postgres` + TLS feature).
- Pinned Dependencies: `serde`, `serde_json`, `thiserror`, `uuid = "=1.11.1"`, `chrono`, `tokio`, `sha2`, `hex`, `hmac`, `subtle`, `axum 0.7`.
- Dev Dependencies: `tower`, `http-body-util`.

### 2.3 Source Module Inventory (34 files)
| Module Path | Primary Responsibility |
|---|---|
| `src/lib.rs` | Public crate root and module re-exports |
| `src/main.rs` | CLI entry point (`demo` and `server` commands) |
| `src/domain/asset.rs` | Strongly-typed currency identifiers (`IDR`, `USD`, `TEST_TOKEN`) |
| `src/domain/error.rs` | Typed domain errors (overflow, invalid transitions) |
| `src/domain/intent.rs` | `PaymentIntent` entity with state transitions |
| `src/domain/money.rs` | Fixed-point `Amount` with checked `u128` math |
| `src/domain/rate.rs` | Fractional rational exchange rate `Rate(u64, u64)` |
| `src/domain/state.rs` | Canonical 10-state payment state machine |
| `src/ledger/account.rs` | Chart of accounts and GAAP classification |
| `src/ledger/engine.rs` | Multi-asset double-entry balance validation engine |
| `src/ledger/entry.rs` | Immutable `JournalTransaction` and `JournalLine` entities |
| `src/ledger/error.rs` | Double-entry and accounting violation errors |
| `src/ledger/reversal.rs` | Compensating reversal journal generator |
| `src/storage/db.rs` | SQLite connection pool (`SqlitePool`) and migrations |
| `src/storage/error.rs` | Storage errors and domain mapping |
| `src/storage/idempotency.rs` | Atomic SQLite idempotency registry |
| `src/storage/ledger_repo.rs` | Ledger journal transactions and lines repository |
| `src/storage/payment_repo.rs` | Payment intent SQLite persistence repository |
| `src/providers/mock.rs` | Mock payment provider with 11 failure scenarios |
| `src/providers/webhook.rs` | HMAC-SHA256 constant-time webhook verifier & redaction |
| `src/providers/error.rs` | Provider simulation and verification errors |
| `src/orchestrator/service.rs` | Payment intent orchestrator coordinating ledger and mocks |
| `src/orchestrator/reconciliation.rs` | Automated 3-way reconciliation engine |
| `src/api/routes.rs` | Axum HTTP router and endpoint handlers |
| `src/api/error.rs` | HTTP API error responses and status mappings |
| `src/chain/adapter.rs` | EVM settlement verification pipeline |
| `src/chain/config.rs` | EVM testnet configuration and confirmation depths |
| `src/chain/types.rs` | Transaction receipt and verification result DTOs |
| `src/chain/error.rs` | Chain verification failure types |

### 2.4 Existing Migrations
- `migrations/001_initial_schema.sql`: Initial SQLite schema defining `payment_intents`, `accounts`, `journal_entries`, `journal_lines`, `idempotency_keys`, and immutability triggers.

### 2.5 Existing Test Suites
- `tests/phase1_domain_tests.rs`: 6 tests (money arithmetic, rates, state machine transitions)
- `tests/phase2_ledger_tests.rs`: 11 tests (balance invariants, WAL mode, persistence, immutability)
- `tests/phase3_orchestrator_tests.rs`: 13 tests (idempotency, mock scenarios, webhook verification)
- `tests/phase4_api_tests.rs`: 9 tests (Axum routing, payment creation, cancellation, test events)
- `tests/phase5_chain_tests.rs`: 9 tests (EVM testnet receipt verification, confirmation depth)

---

## 3. Documentation vs Code Comparison (P0-04)

| Document | Code Status | Mismatches / Deltas |
|---|---|---|
| `docs/architecture.md` | Accurate | Matches modular monolith structure. Does not yet reflect PostgreSQL backend or web frontend. |
| `docs/api.md` | Partial Mismatch | Current API uses `/health` and returns legacy envelope `{"error":"..."}` instead of RFC standard `{"error":{"code":"...","message":"...","request_id":"..."}}`. Missing `/readyz`. |
| `docs/domain-model.md` | Accurate | Matches `src/domain/` math, integer precision, and state machine. |
| `docs/ledger-model.md` | Accurate | Matches `src/ledger/` double-entry invariants, account types, and immutability rules. |
| `docs/threat-model.md` | Accurate | Matches existing trust boundaries; needs expansion for multi-tenant web deployment (Phase 5). |

---

## 4. Baseline Commands on Unmodified Code (P0-05)

Refer to Evidence Record **EV-002** for raw logs:
1. `cargo fmt --all -- --check`: **PASSED** (Exit 0, 1.867s)
2. `cargo build --all-targets --locked`: **PASSED** (Exit 0, 6.405s)
3. `cargo test --all --locked`: **PASSED** (Exit 0, 10.407s, 48/48 tests passed)
4. `cargo clippy --all-targets --all-features -- -D warnings`: **PASSED** (Exit 0, 5.246s, 0 warnings)

---

## 5. Audits (P0-06)

### 5.1 SQLite Assumptions (Appendix A)
- **Pool Type:** `SqlitePool` in `src/storage/db.rs:12`. Must be replaced with `PgPool`.
- **Connect Options:** `SqliteConnectOptions`, `SqliteJournalMode::Wal`, `SqliteSynchronous::Normal` in `src/storage/db.rs:18-21`. Must be replaced with `PgConnectOptions` + TLS.
- **In-Memory Testing:** `sqlite::memory:` in `src/storage/db.rs:39`. Must be replaced with isolated PostgreSQL test schemas or databases.
- **SQL Placeholders:** `?1, ?2, ...` used in `src/storage/ledger_repo.rs`, `payment_repo.rs`, and `idempotency.rs`. PostgreSQL requires `$1, $2, ...`.
- **Triggers:** `RAISE(ABORT, ...)` SQLite syntax in `migrations/001_initial_schema.sql:43-65`. Must be re-authored in PL/pgSQL for PostgreSQL.
- **Transactions & Locking:** Relies on SQLite single-writer serialization. PostgreSQL requires explicit `SELECT ... FOR UPDATE` or `ON CONFLICT` concurrency guards.

### 5.2 Server Bind Audit
- Current: `src/main.rs:59`: `let addr = SocketAddr::from(([127, 0, 0, 1], 8080));`
- Finding: Hardcoded loopback address and port.
- Required: REQ-B01 configuration via `BIND_ADDR` (default `127.0.0.1`, container `0.0.0.0`) and `PORT` env vars.

### 5.3 Default or Hardcoded Secrets
- Current: `src/main.rs:55`: `.unwrap_or_else(|_| "sandbox-default-hmac-secret-key-32bytes!".to_string())`
- Finding: Hardcoded default webhook secret fallback in `main.rs`.
- Required: REQ-B03 typed config that fails fast on startup in `production` if `WEBHOOK_SECRET` is unset or matches placeholder.

### 5.4 Route Protections Table

| Route | Method | Classification | Auth / Header | Validation | Body Limit | Rate Limit | State Changing | Outbound I/O |
|---|---|---|---|---|---|---|---|---|
| `/health` | GET | public-read | None | None | None | None | No | No |
| `/v1/health` | GET | public-read | None | None | None | None | No | No |
| `/v1/payment-intents` | POST | public-write | Idempotency-Key | DTO parse | None (Unbounded) | None | Yes | No |
| `/v1/payment-intents/:id`| GET | public-read | None | UUID parse | None | None | No | No |
| `/v1/payment-intents/:id/cancel`| POST | public-write | None | UUID parse | None | None | Yes | No |
| `/v1/test-events` | POST | public-write | X-Signature | HMAC verify | None (Unbounded) | None | Yes | No |
| `/v1/ledger/transactions` | GET | public-read | None | None | None | None | No | No |

*Gaps to remediate in Phase 2:*
- Missing `/healthz` (liveness) and `/readyz` (readiness).
- Missing request body size limiter (`MAX_BODY_BYTES`, default 16KB per REQ-B05).
- Missing per-IP rate limiting (`read`, `write`, `chain_lookup`, `scenario` per REQ-B06).
- Standardized error envelope (`request_id` per REQ-B07).
- CORS headers from `CORS_ALLOWED_ORIGINS` (REQ-B08).
- Demo quota guard (`DEMO_MAX_PAYMENTS_TOTAL`, `DEMO_MAX_PAYMENTS_PER_IP_PER_DAY` per REQ-B15).

### 5.5 Fabricated Chain Evidence (Appendix B)
- `src/main.rs:145-155`: `ChainReceipt` in CLI demo hardcodes `block_number: 12_345_678, confirmations: 2`.
  - Finding: Isolated to offline demo subcommand. Must be explicitly labeled or replaced with live RPC read in Phase 4 per REQ-C01..C03.
- `src/chain/config.rs:17`: `token_contract: "0x1234567890123456789012345678901234567890"`.
  - Finding: Default testnet token contract address fixture. Must be configurable via env per REQ-C01.
- `tests/phase5_chain_tests.rs`: Test fixture hashes.
  - Finding: Allowed under test configuration per Appendix B.

### 5.6 Invariants Enforcement Location
- **Balance Invariant (INV-04):** Enforced in application code (`src/ledger/engine.rs:91-113`).
- **Immutability Invariant (INV-05):** Enforced in SQLite triggers (`migrations/001_initial_schema.sql:43-65`).
- **Idempotency Invariant (INV-06):** Enforced via SQLite UNIQUE constraint on `(scope, key)` (`migrations/001_initial_schema.sql:71-77`).
- **Webhook Verification:** Enforced in `src/providers/webhook.rs` using constant-time HMAC-SHA256 (`subtle::ConstantTimeEq`).

### 5.7 Mock Provider Capabilities
- 11 Scenarios supported in `src/providers/mock.rs`:
  `ImmediateSuccess`, `ImmediateDecline`, `Timeout`, `RateLimited`, `MalformedPayload`, `InvalidSignature`, `LateEvent`, `OutOfOrderEvent`, `ConflictingEvent`, `UnknownEvent`, `Normal`.

### 5.8 Internal / Admin Routes
- No admin routes are currently exposed via HTTP. CLI commands `demo` and `server` operate offline or locally. Administrative endpoints will be omitted or disabled (`ADMIN_ENABLED=false`) per AR-06.
