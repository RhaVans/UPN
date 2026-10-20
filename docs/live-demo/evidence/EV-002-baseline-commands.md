# EV-002: Baseline Commands on Unmodified Code (P0-05)

- **Timestamp (UTC):** 2026-10-20T10:51:37Z
- **Commit SHA:** `c860d28d58c1b3bd04d0bd8b515794749fec9b16`
- **Branch:** `live-demo`
- **Toolchain:** `rustc 1.85.1`, `cargo 1.85.1`, `rustfmt 1.8.0`, `clippy 0.1.85`

## 1. cargo fmt --all -- --check
- **Exit Code:** 0
- **Duration:** 1.867s (real)
- **Output:** Clean (no diffs)

## 2. cargo build --all-targets --locked
- **Exit Code:** 0
- **Duration:** 6.405s (real)
- **Output:** `Finished dev profile [unoptimized + debuginfo] target(s) in 6.25s`

## 3. cargo test --all --locked
- **Exit Code:** 0
- **Duration:** 10.407s (real)
- **Summary:** 48 passed, 0 failed, 0 ignored
  - `phase1_domain_tests`: 6 passed
  - `phase2_ledger_tests`: 11 passed
  - `phase3_orchestrator_tests`: 13 passed
  - `phase4_api_tests`: 9 passed
  - `phase5_chain_tests`: 9 passed
  - Doc-tests: 0 passed

## 4. cargo clippy --all-targets --all-features -- -D warnings
- **Exit Code:** 0
- **Duration:** 5.246s (real)
- **Output:** Clean (0 warnings, 0 errors)
