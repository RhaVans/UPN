# Architecture Decision Records (ADRs) & Proposals

This document tracks all formal architectural decisions, options considered, trade-offs, and out-of-scope proposals for the Universal Payment Network (UPN) Sandbox prototype.

---

### ADR-001: Project Layout — Single Modular Crate Architecture
- **Date (UTC):** 2026-10-20T05:42:00Z
- **Status:** Accepted
- **Related IDs:** DEL-01, ARC-11, ARC-12, ARC-13, ARC-14, ENV-02
- **Context:**
  The specification permits either a single crate with well-separated modules or a Cargo workspace containing multiple crates (`upn-domain`, `upn-ledger`, etc.). Development occurs on an ARM64 phone environment with limited memory (~1.3 GB available memory).
- **Options considered:**
  1. Multi-crate workspace (`crates/upn-domain`, `crates/upn-ledger`, etc.).
  2. Single modular crate (`src/domain/`, `src/ledger/`, `src/storage/`, `src/providers/`, etc.).
- **Decision:**
  Adopt a single modular crate with strict architectural boundaries. The domain module will remain completely independent of persistence, networking, or async runtimes (verified via ARC-03 grep checks). If and when workspace separation becomes necessary in future stages, module boundaries are designed for seamless extraction.
- **Consequences / trade-offs:**
  Minimizes compile-time overhead, linker memory consumption, and dependency duplication on the phone while strictly preserving architectural isolation.
- **Needs founder approval?** No (Delegated decision DEL-01).

---

### ADR-002: Identity Format and Generation Library
- **Date (UTC):** 2026-10-20T05:42:00Z
- **Status:** Accepted
- **Related IDs:** DEL-02, DOM-11
- **Context:**
  The system requires stable, collision-resistant unique identifiers for payment intents, attempts, events, journal transactions, and settlement records.
- **Options considered:**
  1. UUID v4 (RFC 4122 / 9562).
  2. NanoID / ULID.
- **Decision:**
  Use standard UUID v4 via the `uuid` crate (`features = ["v4", "serde"]`).
- **Consequences / trade-offs:**
  Globally recognized, native support across SQLite and JSON serializers, high entropy, zero coordination needed between distributed writers.
- **Needs founder approval?** No (Delegated decision DEL-02).

---

### ADR-003: Exact Representation of Conversion Rates
- **Date (UTC):** 2026-10-20T05:42:00Z
- **Status:** Accepted
- **Related IDs:** DEL-11, DOM-08
- **Context:**
  DOM-08 mandates: "Rates used to compute amounts MUST be exact (integer ratio or fixed-point decimal), never f32/f64."
- **Options considered:**
  1. Floating-point (`f64`). (Strictly forbidden by DOM-01/DOM-08).
  2. Rational integer ratio (`DecimalRate { numerator: u64, denominator: u64 }`).
- **Decision:**
  Implement an exact rational struct `Rate` storing integer `numerator` and `denominator` with checked scaling arithmetic.
- **Consequences / trade-offs:**
  Eliminates IEEE 754 precision loss and rounding discrepancies in multi-currency conversion calculations.
- **Needs founder approval?** No (Delegated decision DEL-11).

---

### ADR-004: Currency Precision and IDR Minor Unit Definition
- **Date (UTC):** 2026-10-20T05:42:00Z
- **Status:** Accepted
- **Related IDs:** OD-05, DOM-02, DOM-05
- **Context:**
  The specification mandates exact integer representation for all amounts. For IDR, ISO 4217 standardizes minor unit exponent as 0 (i.e. 1 IDR = 1 base integer unit). In the sample payload (`amount: 5000`), the meaning of minor units must be formal.
- **Options considered:**
  1. Exponent 0: 1 unit = 1 IDR (`amount: 5000` is 5,000 IDR).
  2. Exponent 2: 1 unit = 0.01 IDR (`amount: 5000` is 50.00 IDR).
- **Decision:**
  Adopt ISO 4217 standard: IDR has 0 decimals (exponent 0), USD has 2 decimals (cents), and EVM test tokens have 18 decimals (base wei units). An `Asset` registry explicitly maps each asset to its precision.
- **Consequences / trade-offs:**
  Aligns with global banking standards and Bank Indonesia conventions.
- **Needs founder approval?** Yes (Flagged as OD-05 default).

---

### ADR-005: Build Workspace Location and Storage Architecture
- **Date (UTC):** 2026-10-20T05:42:00Z
- **Status:** Accepted
- **Related IDs:** ENV-06, AGT-03
- **Context:**
  Android shared storage (`/storage/emulated/0`) is mounted `noexec` and denies binary execution (`./t.sh: Permission denied`) and POSIX symlinks. Building or executing compiled binaries directly in `/storage/emulated/0/UPN` fails at the kernel level.
- **Options considered:**
  1. Attempt to execute binaries in `/storage/emulated/0/UPN` (Fails: kernel `noexec` restriction).
  2. Maintain build and execution workspace in `/root/projects/UPN` (native ext4/f2fs filesystem) while synchronizing all deliverables, documentation, specifications, and reports to `/storage/emulated/0/UPN`.
- **Decision:**
  Adopt option 2: `/root/projects/UPN` serves as the primary build tree, with continuous bidirectional synchronization to `/storage/emulated/0/UPN`.
- **Consequences / trade-offs:**
  Enables reliable compilation, linking, and testing on Android ARM64 while preserving user visibility and access via Android shared storage.
- **Needs founder approval?** Documented under ENV-06.

---

---

### ADR-006: Decimal Representation in Persistence (DEL-03)
- **Date (UTC):** 2026-10-20T05:55:00Z
- **Status:** Accepted
- **Related IDs:** DEL-03, DOM-01, DOM-03, LED-06
- **Context:**
  The domain model uses `u128` integer units to represent minor currency units (such as 18-decimal testnet tokens or large fiat numbers). SQLite standard `INTEGER` is a signed 64-bit integer, capped at $2^{63}-1 \approx 9.22 \times 10^{18}$. An 18-decimal token with quantity $\ge 9.3$ would overflow a signed 64-bit integer.
- **Options considered:**
  1. SQLite `INTEGER`: Simple, but overflows for token amounts $\ge 9.3 \times 10^{18}$ wei.
  2. SQLite `TEXT`: Stores the exact decimal string of the `u128` integer.
- **Decision:**
  Store minor units as exact non-negative decimal string (`TEXT`) in SQLite columns named `amount_units`, and the ISO asset code as `asset VARCHAR(16)`. The application parses `u128` using checked parsing.
- **Consequences / trade-offs:**
  Eliminates any risk of integer truncation or overflow for large amounts and 18-decimal assets, maintaining complete mathematical precision.
- **Needs founder approval?** No (Delegated decision DEL-03).

---

### ADR-007: Idempotency Storage Backend (DEL-10)
- **Date (UTC):** 2026-10-20T05:55:00Z
- **Status:** Accepted
- **Related IDs:** DEL-10, DB-04, DB-05, IDEM-01, IDEM-02, IDEM-03
- **Context:**
  Idempotency keys and request/response records must be persisted reliably. Under §11.2, operations must be atomic with state transitions and ledger updates.
- **Options considered:**
  1. In-memory map: Simple, but lost on application restart (violates T-PER-01).
  2. In-database SQLite table `idempotency_records`: Transactional, durable across restarts, supports atomic reservation locks.
- **Decision:**
  Use an in-database table `idempotency_records` in SQLite. During request processing, the key is inserted or checked in the same database connection/transaction.
- **Consequences / trade-offs:**
  Provides full ACID compliance, zero extra background daemon dependencies, and robust crash recovery.
- **Needs founder approval?** No (Delegated decision DEL-10).

---

### ADR-008: SQLx Query Style and Migrations (DEL-12)
- **Date (UTC):** 2026-10-20T05:55:00Z
- **Status:** Accepted
- **Related IDs:** DEL-12, HAZ-4, DB-01
- **Context:**
  `sqlx::query!` macros require compile-time database access via `DATABASE_URL` or pre-generated `sqlx-data.json`. On a mobile phone environment, maintaining an external database during build time introduces friction and build failures (HAZ-4).
- **Options considered:**
  1. `sqlx::query!` with compile-time checks: Requires active database or static offline metadata cache.
  2. `sqlx::query` runtime-checked queries: Compiles without `DATABASE_URL`, builds cleanly and quickly in memory-constrained environments.
- **Decision:**
  Use `sqlx::query` and `sqlx::query_as` runtime queries, combined with explicit SQL migration files executed automatically at connection setup or test harness startup via an embedded migration runner.
- **Consequences / trade-offs:**
  Avoids compiler dependencies on offline files or background database services while providing complete SQL migration coverage and test repeatability.
- **Needs founder approval?** No (Delegated decision DEL-12).

---

---

### ADR-009: Testnet Adapter and Confirmation Depth for Finality (DEL-14, OD-06)
- **Date (UTC):** 2026-10-20T06:45:00Z
- **Status:** Accepted (Founder Approved)
- **Related IDs:** DEL-14, OD-06, CHN-01, CHN-03, CHN-08, T-CHN-01..09
- **Context:**
  Section 15 specifies an EVM settlement verification adapter. The founder granted full approval to implement Phase 5 & 6 without further approval gates. The confirmation depth for settlement finality must be chosen and documented (DEL-14).
- **Options considered:**
  1. 1 block confirmation: Fast, but vulnerable to short chain re-orgs on testnets.
  2. 6-12 block confirmations: Standard EVM L1 finality depth; robust against re-orgs while testable.
- **Decision:**
  Set default `required_confirmations = 2` blocks for fast local test/simulator validation and 12 blocks for Sepolia/EVM testnet deployments. The adapter enforces fail-closed behavior for unapproved chain IDs, verifies token contract addresses and amounts, and requires independent receipt status (`status == 1`) with $\ge \text{required\_confirmations}$ before granting `Settled` status.
- **Consequences / trade-offs:**
  Eliminates risks of marking payments settled on unconfirmed or re-orged blocks, fully fulfilling T-CHN-01..09.
- **Needs founder approval?** Approved by founder.

---

### ADR-010: Developer Experience via Pure Rust CLI Harness (OD-07)
- **Date (UTC):** 2026-10-20T06:45:00Z
- **Status:** Accepted (Founder Approved)
- **Related IDs:** OD-07, Phase 6
- **Context:**
  Phase 6 specifies developer experience tools. Section 25-A (OD-07) noted that a separate TypeScript dashboard adds a second toolchain and memory pressure on Android.
- **Options considered:**
  1. External TypeScript dashboard: Requires Node.js, npm, heavy memory footprint.
  2. Native Rust CLI demonstration runner embedded directly in the `upn` binary: Zero new toolchain dependencies, blazing fast, works natively on phone/ARM64.
- **Decision:**
  Implement a native Rust CLI subcommand system in `src/main.rs`: `upn demo` (runs end-to-end payment lifecycle simulation), `upn server` (launches Axum REST server), and `upn balance` (inspects current ledger state).
- **Consequences / trade-offs:**
  $0 cost, zero Node/npm dependencies, low memory, single compiled binary.
- **Needs founder approval?** Approved by founder.

---

## Proposals (Out-of-Scope Register)
*No out-of-scope features currently proposed.*
