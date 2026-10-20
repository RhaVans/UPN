# Universal Payment Network (UPN)

> **Notice:** This repository contains a sandbox implementation designed for payment orchestration, double-entry financial ledger accounting, and automated reconciliation. It does not process real currency, issue tokens, or interface with live production financial systems.

---

## 1. Overview

The Universal Payment Network (UPN) is a high-integrity payment orchestration and accounting sandbox implemented in Rust. It coordinates multi-asset payment lifecycles, guarantees strict double-entry ledger invariants, enforces ACID persistence with tamper-evident immutability triggers, and reconciles transactions across mock providers and EVM testnet settlement evidence.

### Core Capabilities

- **Fixed-Precision Monetary Calculations:** Exact integer arithmetic (`u128`) and fractional rational rates (`u64 / u64`). Floating-point arithmetic is strictly banned.
- **Double-Entry Financial Ledger:** Strict debit-equals-credit invariants per asset. Posted entries are immutable and can only be amended via compensating reversal transactions.
- **ACID Persistence & SQLite Triggers:** SQLite storage running in Write-Ahead Logging (WAL) mode with SQL triggers that abort any `UPDATE` or `DELETE` operations on posted ledger records.
- **Atomic Idempotency:** In-database idempotency keys with payload SHA-256 fingerprinting to prevent duplicate execution and handle concurrent requests safely.
- **Mock Payment Simulator:** Deterministic simulation covering 11 realistic failure scenarios, network timeouts, and HMAC-SHA256 authenticated webhooks with 300-second replay window checks.
- **Automated Reconciliation Engine:** Three-way reconciliation comparing internal payment states, double-entry ledger balances, provider records, and on-chain settlement receipts.
- **EVM Testnet Adapter:** Verification pipeline for EVM-based settlements including contract call parsing, transaction receipt validation, and confirmation tracking.
- **Localhost REST API:** Axum HTTP service bound to `127.0.0.1` providing standardized endpoints for payment initiation, test event triggering, and ledger queries.

---

## 2. System Architecture

```text
+-------------------------------------------------------------------+
|                           Client Layer                            |
|             (CLI Demo / HTTP API Client / Webhook Caller)         |
+-------------------------------------------------------------------+
                                  |
                                  v
+-------------------------------------------------------------------+
|                         API Layer (Axum)                          |
|    - POST /v1/payment-intents      - POST /v1/test-events         |
|    - GET  /v1/payment-intents/:id  - GET  /v1/ledger/transactions |
+-------------------------------------------------------------------+
                                  |
                                  v
+-------------------------------------------------------------------+
|                       Orchestration Layer                         |
|    - Payment Lifecycle Service     - Reconciliation Engine        |
|    - Webhook Verification          - Settlement Coordinator       |
+-------------------------------------------------------------------+
             |                                    |
             v                                    v
+--------------------------+        +-------------------------------+
|     Provider Layer       |        |       Settlement Layer        |
|  - Mock Simulator        |        |  - EVM Testnet Adapter        |
|  - 11 Failure Scenarios  |        |  - Receipt & Event Verifier   |
+--------------------------+        +-------------------------------+
             |                                    |
             +------------------+-----------------+
                                |
                                v
+-------------------------------------------------------------------+
|                        Core Ledger Engine                         |
|    - Multi-Asset Balance Validation (Debits == Credits)           |
|    - Compensating Reversals & Audit Trail                         |
+-------------------------------------------------------------------+
                                |
                                v
+-------------------------------------------------------------------+
|                       Storage Layer (SQLite)                      |
|    - Write-Ahead Logging (WAL) Mode                               |
|    - Database Triggers (Abort UPDATE / DELETE on Posted Entries)  |
|    - Atomic Idempotency Registry                                  |
+-------------------------------------------------------------------+
```

---

## 3. Repository Structure

```text
UPN/
├── Cargo.toml                  # Cargo workspace manifest and dependencies
├── Cargo.lock                  # Pinned dependency graph
├── README.md                   # Project documentation
├── migrations/                 # SQLite DDL migrations
│   └── 001_initial_schema.sql  # Schema with immutability triggers and indexes
├── docs/                       # Architecture decisions and technical specifications
│   ├── api.md                  # REST API contract and webhook specifications
│   ├── architecture.md         # Component boundaries and architectural requirements
│   ├── decisions.md            # Architecture Decision Records (ADR-001 through ADR-010)
│   ├── domain-model.md         # Domain specifications, state transitions, and math rules
│   ├── ledger-model.md         # Chart of accounts and double-entry invariants
│   ├── threat-model.md         # Threat analysis and security mitigations
│   └── engineering-playbooks/  # Operational runbooks and audit checklists
├── src/                        # Application source code
│   ├── api/                    # Axum HTTP routes, request handlers, and DTOs
│   ├── chain/                  # EVM testnet settlement verifier and adapter
│   ├── domain/                 # Core entities, Amount, Asset, Rate, and State Machine
│   ├── ledger/                 # Double-entry ledger, accounts, and compensating reversals
│   ├── orchestrator/           # Payment service and automated reconciliation engine
│   ├── providers/              # Mock payment provider and constant-time HMAC verification
│   ├── storage/                # SQLite connection pool, repositories, and idempotency
│   ├── lib.rs                  # Module exports and shared definitions
│   └── main.rs                 # CLI entry point (demo runner and HTTP server)
└── tests/                      # Automated test suites (48 integration tests)
    ├── phase1_domain_tests.rs
    ├── phase2_ledger_tests.rs
    ├── phase3_orchestrator_tests.rs
    ├── phase4_api_tests.rs
    └── phase5_chain_tests.rs
```

---

## 4. Engineering Invariants

1. **Zero Floating-Point Arithmetic:** All monetary amounts are represented as fixed-precision `u128` values paired with an explicit `Asset` identifier. Conversions utilize fractional rational numbers (`Rate(u64, u64)`) with checked math to eliminate rounding drift.
2. **Double-Entry Equilibrium:** Every ledger transaction must comprise at least two line items. Sum of debits must strictly equal sum of credits per asset.
3. **Database-Enforced Immutability:** Posted journal entries and lines cannot be updated or deleted. Database-level triggers abort mutation attempts with SQL errors.
4. **Constant-Time Verification:** Webhook signatures are verified using `subtle::ConstantTimeEq` to prevent side-channel timing attacks.
5. **Replay Window Protection:** Webhook requests older than 300 seconds or timestamps from the future are rejected.
6. **Strict Data Sanitization:** Sensitive payload fields (keys, tokens, credentials) are automatically redacted in logs and error responses.

---

## 5. Prerequisites & Environment

- **Target Architecture:** Linux ARM64 / x86_64
- **Language / Compiler:** Rust 1.85.0+ (stable channel)
- **External Dependencies:** SQLite3, standard C compiler (`gcc` or `clang`)
- **Cost / Infrastructure:** Zero external cloud dependencies, paid APIs, or subscriptions.

---

## 6. Build, Test, and Quality Commands

```bash
# Verify code formatting
cargo fmt --all -- --check

# Check compilation across all targets
cargo check --all-targets -j 2

# Execute all 48 automated test cases
cargo test -j 2

# Run strict Clippy analysis (zero warnings allowed)
cargo clippy --all-targets -- -D warnings
```

---

## 7. Running the Application

### Interactive CLI Demonstration

The CLI demo initializes an in-memory SQLite sandbox, generates test ledger accounts, simulates a payment lifecycle with mock provider authorization and settlement, and executes automated three-way reconciliation:

```bash
cargo run -- demo
```

### Local REST API Server

To run the REST API server on localhost:

```bash
cargo run -- server
```

The server binds strictly to `127.0.0.1:8080`.

---

## 8. API Reference

| Method | Endpoint | Description |
|---|---|---|
| `GET` | `/health` | Health check endpoint returning service status. |
| `POST` | `/v1/payment-intents` | Creates a new payment intent with idempotency handling. |
| `GET` | `/v1/payment-intents/{id}` | Retrieves current state and metadata for a payment intent. |
| `POST` | `/v1/test-events` | Injects mock provider events and simulated webhook callbacks. |
| `GET` | `/v1/ledger/transactions` | Queries journal transactions and line item entries. |

For detailed payload schemas and error codes, refer to `docs/api.md`.

---

## 9. Test Verification Matrix

All 48 integration tests pass across five suites:

- **Domain Tests (`tests/phase1_domain_tests.rs`):** 9 tests covering fixed-point math, asset validation, conversion precision, and state machine validity.
- **Ledger Tests (`tests/phase2_ledger_tests.rs`):** 9 tests covering balance invariants, multi-asset journals, immutability triggers, and compensating reversals.
- **Orchestrator Tests (`tests/phase3_orchestrator_tests.rs`):** 11 tests covering idempotency locks, mock provider scenarios, webhook authentication, and reconciliation.
- **API Tests (`tests/phase4_api_tests.rs`):** 10 tests covering Axum routing, DTO serialization, health probes, test events, and error propagation.
- **Chain Adapter Tests (`tests/phase5_chain_tests.rs`):** 9 tests covering EVM testnet settlement verification, receipt polling, and confirmation logic.

---

## 10. License & Sandbox Notice

This project is licensed under the MIT License. See [LICENSE](LICENSE) for details.

This software is strictly intended for educational, testing, and evaluation purposes in local sandbox environments. It is not licensed or configured for production financial operations.
