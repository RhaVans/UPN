# UPN Public Hybrid Live Demo: Implementation Plan

- **Date:** 2026-10-20
- **Version:** 1.0.0
- **Tracking Branch:** `live-demo`
- **Baseline Evidence:** [EV-001](evidence/EV-001-capability-check.md), [EV-002](evidence/EV-002-baseline-commands.md)

---

## 1. Executive Summary & Objective

This plan details the systematic implementation of the **UPN Public Hybrid Live Demo**, transitioning UPN from a local sandbox prototype to a production-grade public demo hosted on $0 free-tier cloud infrastructure:
1. **API Backend:** Rust/Axum container on Render Free Tier.
2. **Database:** PostgreSQL on Neon Free Tier with TLS and PL/pgSQL immutability triggers.
3. **Frontend Dashboard:** Vite + TypeScript on Cloudflare Pages.
4. **Blockchain Verification:** Real read-only Sepolia JSON-RPC integration (Alchemy / Infura free endpoints).
5. **Quality & Security Gates:** 100% test pass rate across all ported suites, zero-warning Clippy build, strict rate limiting, quota controls, and zero secret leakage.

---

## 2. Phase-by-Phase Task Breakdown & Dependency Order

```text
+------------------------------------------------------------+
|             Phase 0: Baseline Audit & Plan                 |
|                   (P0-01 .. P0-07) [DONE]                  |
+------------------------------------------------------------+
                              |
                              v
+------------------------------------------------------------+
|            Phase 1: Free-Tier $0 Verification              |
|                   (P1-01 .. P1-05)                         |
|   - Pricing & limits verification for Render, Neon, Pages  |
|   - Budget derivations: RPC RPS and DB capacity caps       |
+------------------------------------------------------------+
                              |
                              v
+------------------------------------------------------------+
|        Phase 2: Backend & PostgreSQL Migration             |
|          (REQ-B01 .. REQ-B22, M-01 .. M-10)                |
|   - Port SQLite to PostgreSQL (sqlx + Neon TLS)            |
|   - PL/pgSQL immutability & balance constraint triggers    |
|   - Axum route protection, body limits, rate limits, CORS  |
|   - /healthz and /readyz endpoints, standard error DTOs    |
|   - Gate G-DB evaluation                                   |
+------------------------------------------------------------+
                              |
                              v
+------------------------------------------------------------+
|          Phase 3: Web Dashboard (Cloudflare Pages)         |
|                   (REQ-W01 .. REQ-W10)                     |
|   - Vite + TypeScript SPA in web/                          |
|   - Monochrome aesthetic, zero emojis, WCAG AA contrast    |
|   - 5 views: Overview, Payments, Ledger, Recon, Evidence   |
|   - Complete state matrix: waking, maintenance, quota      |
+------------------------------------------------------------+
                              |
                              v
+------------------------------------------------------------+
|       Phase 4: Real Sepolia Testnet Integration            |
|                   (REQ-C01 .. REQ-C11)                     |
|   - Read-only JSON-RPC Sepolia verification algorithm      |
|   - Receipt validation, confirmation depth tracking        |
|   - 4-state reconciliation: verified, pending, mismatch    |
+------------------------------------------------------------+
                              |
                              v
+------------------------------------------------------------+
|         Phase 5: Deployment & CI Automation                |
|                   (REQ-D01 .. REQ-D10)                     |
|   - Dockerfile & render.yaml                               |
|   - GitHub Actions CI (Rust, Web, Docker, Security scan)   |
|   - Smoke test script (scripts/smoke.sh)                   |
|   - Security threat model delta (security.md)              |
+------------------------------------------------------------+
                              |
                              v
+------------------------------------------------------------+
|        Phase 6 & 7: Verification & Release Delivery        |
|               (V-01 .. V-24, Definition of Done)           |
|   - Comprehensive verification matrix                      |
|   - Final release report & root README update              |
+------------------------------------------------------------+
```

---

## 3. Database Migration Decision (Gate G-DB Protocol)

- **Initial Decision:** Adopt PostgreSQL as the primary database backend per AR-01.
- **Rationale:** Free-tier container hosting on Render operates with ephemeral disk storage; a restart resets local SQLite databases. Neon PostgreSQL provides persistent cloud storage with TLS, connection pooling, and standard ACID guarantees.
- **Verification Gate (G-DB):**
  1. Every existing integration test (48 tests) must have a passing PostgreSQL equivalent.
  2. PL/pgSQL triggers enforce immutability and debit=credit balance at commit.
  3. TLS connection to Neon verified from container environment.

---

## 4. Deviations & Audit Findings Discovered in Phase 0

1. **Server Bind:** Current code binds to `127.0.0.1:8080`. Remediation: implement `BIND_ADDR` and `PORT` per REQ-B01.
2. **Health Endpoints:** Current code has `GET /health`. Remediation: implement `GET /healthz` (liveness) and `GET /readyz` (readiness) per REQ-B04.
3. **Error Formatting:** Current API errors lack `request_id`. Remediation: implement standardized error envelope `{"error":{"code":"...","message":"...","request_id":"..."}}` per REQ-B07.
4. **Protections:** No request body size limits, rate limits, or demo quotas exist currently. Remediation: implement Tower/Axum middleware per REQ-B05, REQ-B06, and REQ-B15.
5. **Docker in Local Environment:** The execution environment is an Android PRoot container without root access to a Docker daemon. Remediation: Container builds and Dockerfile validation will run via GitHub Actions CI (REQ-D01, REQ-D05).
