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

## Proposals (Out-of-Scope Register)
*No out-of-scope features currently proposed.*
