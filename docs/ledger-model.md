# Double-Entry Ledger Architecture & Model

> **STATUS: SANDBOX / NON-PRODUCTION.**
> Specification of the internal double-entry accounting engine for Universal Payment Network (UPN).

---

## 1. Accounting Philosophy and Invariants

The UPN ledger is an immutable, multi-asset double-entry financial ledger modeled on standard GAAP/IFRS principles and the mathematical rules defined in `double-entry-ledger-architecture`.

### Invariants

1. **Balance Invariant (LED-01, LED-02):**
   Every journal transaction consists of at least two lines. For every asset present in a transaction, the sum of debits must strictly equal the sum of credits:
   $$\sum \text{Debits}_{\text{Asset}} = \sum \text{Credits}_{\text{Asset}}$$

2. **Asset Segregation (LED-03):**
   Multi-asset transactions cannot cross currency boundaries without an explicit exchange rate entry.

3. **Immutability (LED-04):**
   Posted journal transactions and journal lines cannot be updated (`UPDATE`) or deleted (`DELETE`). Immutability is enforced at both the domain layer and via SQLite database triggers (`BEFORE UPDATE` and `BEFORE DELETE`).

4. **Compensating Reversals (LED-05):**
   No back-dated edits or line removals. Adjustments or reversals are executed by appending a new compensating entry that mirrors the original entry with inverted line types (debits become credits, credits become debits), referencing the original entry ID.

5. **Exact Positive Integer Quantities (LED-06):**
   Amounts on every line are strictly positive integers (`units > 0`) representing the smallest minor unit of the currency. Line direction is dictated strictly by `entry_type` (`DEBIT` or `CREDIT`).

---

## 2. Standard Chart of Accounts (LED-07, LED-08)

Accounts fall into five canonical classifications:
- **ASSET:** Resources owned / funds in transit. Increases with Debit (+), decreases with Credit (-).
- **LIABILITY:** Obligations owed / user merchant funds held. Increases with Credit (+), decreases with Debit (-).
- **EQUITY:** Residual value. Increases with Credit (+), decreases with Debit (-).
- **REVENUE:** Inflow from fees/operations. Increases with Credit (+), decreases with Debit (-).
- **EXPENSE:** Outflow to providers/rails. Increases with Debit (+), decreases with Credit (-).

### Seeded Accounts Table

| Account Code | Classification | Normal Balance | Purpose / Flow |
|---|---|---|---|
| `clearing` | ASSET | Debit | Funds authorized and in transit from payment provider |
| `settlement` | ASSET | Debit | Funds settled in network custody bank / gateway pool |
| `user_funds` | LIABILITY | Credit | Funds credited to merchant / user balance |
| `fee_expense` | EXPENSE | Debit | Processing fees paid to upstream providers |
| `fee_revenue` | REVENUE | Credit | Network service fees earned |

---

## 3. Standard Transaction Flows

### Flow A: Payment Authorization / Confirmation
When a payment of 5,000 IDR is confirmed by the provider:
- **Debit:** `clearing` 5,000 IDR (Asset increases — receivable from provider)
- **Credit:** `user_funds` 5,000 IDR (Liability increases — network owes merchant)

### Flow B: Settlement Received
When clearing funds are paid out to settlement account with a provider fee of 50 IDR:
- **Debit:** `settlement` 4,950 IDR (Asset increases — net cash received)
- **Debit:** `fee_expense` 50 IDR (Expense increases — cost of processing)
- **Credit:** `clearing` 5,000 IDR (Asset decreases — receivable cleared)

### Flow C: Compensating Reversal (Refund / Void)
To reverse Flow A:
- **Debit:** `user_funds` 5,000 IDR (Liability decreases)
- **Credit:** `clearing` 5,000 IDR (Asset decreases)
- Reversal table records: `original_entry_id`, `reversal_entry_id`, `reason`.
