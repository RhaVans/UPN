# Universal Payment Network (UPN) — Sandbox Prototype v0.1

> **NON-PRODUCTION / TEST SANDBOX NOTICE**
> This repository contains a local sandbox prototype designed for payment orchestration, double-entry financial ledger validation, and automated reconciliation testing. It does not process real currency, issue tokens, or connect to production financial rails.

---

## 1. Overview & Capabilities

UPN coordinates payment initiation across diverse payment methods, records immutable double-entry accounting transactions, and reconciles internal ledgers against provider and settlement evidence.

### Implementation Status: Core Definition of Done Achieved

- **Phase 0 (Environment & Toolchain):** Verified Rust 1.85.1 toolchain, ARM64 environment, filesystem safety, and tool capabilities.
- **Phase 1 (Domain Foundation):** Strongly typed `Amount` and `Asset` arithmetic with checked math, zero floats, exact rational conversion rates, and the canonical 10-state payment state machine.
- **Phase 2 (Double-Entry Ledger & Persistence):** ACID SQLite persistence in WAL mode, balanced debits=credits invariant per asset, database immutability triggers, compensating reversals, and atomic idempotency locks.
- **Phase 3 (Simulator & Orchestration):** Mock payment provider with all 11 failure scenarios, HMAC-SHA256 constant-time webhook verification, replay window protection, sensitive field redaction, and multi-scenario reconciliation engine.
- **Phase 4 (Localhost REST API):** Axum HTTP server bound to `127.0.0.1` exposing standardized sandbox endpoints (`/health`, `/v1/payment-intents`, `/v1/test-events`, `/v1/ledger/transactions`).
- **Phase 5 & 6 (Optional Modules):** Bounded by $0 cost gate and founder decision tiers (OD-06/OD-07); local simulator and CLI/harness chosen as the definitive test boundaries.
- **Phase 7 (Review & Hand-off):** Zero-warning clippy check, zero code formatting diffs, 100% test pass rate (39/39 tests), zero leaked secrets, and comprehensive documentation.

---

## 2. Architecture & Modules

```text
[ Client / Webhook Caller ]
            |
       (HTTP JSON)  <-- Boundary: Localhost 127.0.0.1:8080 (API-04)
            v
   [ src/api/ (Axum) ]
            |
            v
 [ src/orchestrator/ ] <---> [ src/providers/ (Mock Simulator) ]
   (Payment Service)            (11 Scenarios & HMAC Verification)
            |
            v
   [ src/ledger/ ]  <------- [ src/domain/ ]
(Double-Entry Engine)       (Money, State Machine, Rate)
            |
            v
   [ src/storage/ ]
 (SQLite WAL + Triggers)
```

---

## 3. Prerequisites & Toolchain

- **Target OS:** Linux ARM64 (Debian Trixie / Android Termux container) / Standard POSIX Linux.
- **Toolchain:** Rust stable (`rustc 1.85+`, `cargo 1.85+`).
- **Dependencies:** SQLite3 development libraries, C compiler (`gcc`).
- **Budget / Cost:** **$0** (zero paid infrastructure, cloud APIs, or services).

---

## 4. Build, Test & Run Commands

```bash
# Verify formatting
cargo fmt --all -- --check

# Check compilation across all targets
cargo check --all-targets -j 2

# Run all 39 automated tests
cargo test -j 2

# Run strict Clippy lints (zero warnings enforced)
cargo clippy --all-targets -- -D warnings

# Launch local sandbox REST server
cargo run
```

---

## 5. Security & Invariant Guarantees

1. **Zero Floats (DOM-01):** All monetary computations use checked integer units (`u128`) bound to explicit `Asset` definitions.
2. **Double-Entry Invariant (LED-01, LED-02):** Debits strictly equal credits per asset for every transaction; entries have at least 2 lines.
3. **Database Immutability (LED-04):** SQLite database triggers abort any `UPDATE` or `DELETE` on posted journal entries and lines.
4. **Constant-Time Verification (EVT-01):** Webhook signatures verified via `subtle::ConstantTimeEq` against timing attacks.
5. **Replay & Idempotency (IDEM-01..03, EVT-02):** Idempotency records track SHA-256 payload hashes and reject concurrent or divergent requests.

---

## 6. Limitations & Boundary Notices

1. **Sandbox Only:** All payment methods (e.g. `mock_qris`) and settlement assets (e.g. `TEST_TOKEN`) are simulated fixtures.
2. **No Real Funds:** No real bank accounts, real QRIS, or mainnet cryptocurrency assets are supported or authorized.
3. **Regulatory Notice:** This sandbox is an engineering prototype and does not constitute a licensed payment service or money transmission facility.
