# Universal Payment Network (UPN) — Sandbox Prototype v0.1

> **NON-PRODUCTION / TEST SANDBOX NOTICE**
> This repository contains a local sandbox prototype designed for payment orchestration, double-entry financial ledger validation, and automated reconciliation testing. It does not process real currency, issue tokens, or connect to production financial rails.

---

## 1. Overview & Capabilities

UPN coordinates payment initiation across diverse payment methods, records immutable double-entry accounting transactions, and reconciles internal ledgers against provider and settlement evidence.

### Current Implementation Status
- **Current Phase:** Phase 1 — Domain Foundation.
- **Implemented:**
  - Strong-typed Money & Asset arithmetic with checked overflow protections (DOM-01..10).
  - Explicit 10-state payment state machine with strict default-deny transitions (SM-01..10).
  - Exact rational rate representation (DOM-08).
- **In Progress / Planned:**
  - Double-entry ledger engine & SQLite persistence (Phase 2).
  - Provider simulator with 11 failure scenarios & reconciliation (Phase 3).
  - Localhost REST API with Axum (Phase 4).

---

## 2. Prerequisites & Toolchain

- **Target OS:** Linux ARM64 (Android + Termux + Debian) / POSIX Linux.
- **Toolchain:** Rust stable (`rustc 1.85+`, `cargo 1.85+`).
- **Dependencies:** SQLite3 development libraries, C compiler (`gcc` or `clang`).
- **Budget / Cost:** **$0** (zero paid infrastructure, cloud APIs, or services).

---

## 3. Build & Test Commands

```bash
# Verify formatting
cargo fmt --all -- --check

# Check compilation
cargo check

# Run all automated tests
cargo test

# Run Clippy lints
cargo clippy --all-targets -- -D warnings
```

---

## 4. Limitations & Non-Claims

1. **Sandbox Only:** All payment methods (e.g. `mock_qris`) and settlement assets (e.g. `TEST_TOKEN`) are simulated test fixtures.
2. **No Real Funds:** No real bank accounts, real QRIS, or mainnet cryptocurrency assets are supported or authorized.
3. **Regulatory Notice:** This sandbox is an engineering simulation and does not constitute a licensed payment service or money transmission facility.
