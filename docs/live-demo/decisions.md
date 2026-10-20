# Architecture Decision Records (ADR) — Live Demo

This document logs all architectural and operational decisions for the UPN Public Hybrid Live Demo, following Section 1.4, Section 2.4, and Section 13 of the specification.

---

## Resolved Ambiguities (Normative per Section 2.4)

### AR-01: PostgreSQL Migration Policy
- **Context:** UPN SQLite core vs persistent multi-instance deployment on free-tier infrastructure.
- **Decision:** Full migration to PostgreSQL. Free hosting ephemeral local storage cannot guarantee data durability across restarts. All existing tests will have passing PostgreSQL equivalents. SQLite migration code archived.
- **Consequences:** Requires PostgreSQL migrations, PL/pgSQL triggers, and `sqlx` postgres feature.

### AR-02: Testnet Transaction Provenance
- **Context:** Origin of real Sepolia transactions when public API is read-only toward the chain.
- **Decision:** Multi-source verification: human-supplied tx hashes, optional offline operator CLI tool, and real public Sepolia transactions queried live via RPC. All sources explicitly labeled.

### AR-03: Confirmation Threshold
- **Context:** Determining when a transaction is considered confirmed.
- **Decision:** `EVM_MIN_CONFIRMATIONS` defaults to 12. Formula: `confirmations = latest_block - tx_block + 1`.

### AR-04: Health vs Readiness Probes
- **Context:** Service liveness and readiness definitions on free hosts.
- **Decision:** `/healthz` provides liveness (no DB or RPC I/O). `/readyz` checks DB connectivity, schema migration status, maintenance mode, and chain RPC status (chain degraded does not fail readiness).

### AR-05: Free-Tier Backend Lifecycle Representation in UI
- **Context:** Free hosts spin down after inactivity (Render spin-down).
- **Decision:** UI explicitly distinguishes: `backend_waking` (polling `/healthz` with backoff), `maintenance` (operator maintenance mode active), and `backend_unreachable` (retries exhausted).

### AR-06: Internal Administration Endpoints
- **Context:** Administrative routes in public deployment.
- **Decision:** Set `ADMIN_ENABLED=false` in production. Administrative operations (reset, offline seed) are offline CLI subcommands only.

### AR-07: Testnet Evidence Search vs Independent Lookup
- **Context:** User interaction with blockchain data in the UI.
- **Decision:** Distinct UI features: (1) Search over recorded internal evidence; (2) Independent lookup of any Sepolia transaction hash (rate-limited, read-only, never persisted).

### AR-08: Hostname Strategy
- **Context:** Domain names on free tier.
- **Decision:** Use provider-assigned default domains (`*.onrender.com`, `*.pages.dev`). Zero budget allocated for custom domains.

### AR-09: Reconciliation Engine Extension
- **Context:** Relationship between existing ledger reconciliation and on-chain verification.
- **Decision:** Retain existing reconciliation engine and extend it with the four normative chain reconciliation states: `verified`, `pending`, `mismatched`, `missing`.

### AR-10: Branching and Merge Strategy
- **Context:** Code delivery path.
- **Decision:** Work exclusively on `live-demo` branch. Merge to `main` only after CI is green and verification is complete.

---

## Decisions Log

### DEC-001: Baseline Toolchain and Framework Selection
- **Context:** Frontend implementation for Phase 3 dashboard.
- **Options Considered:**
  1. Vite + React + TypeScript (standard SPA)
  2. Vite + Vanilla TypeScript
  3. Preact + TypeScript
- **Choice:** Vite + TypeScript (React or Vanilla).
- **Why:** Meets REQ-W01 (strict TS, minimal dependencies, high performance on mobile and desktop, zero bloat).
- **Reversible:** Yes, before Phase 3 release.
