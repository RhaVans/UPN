# Engineering Playbook: Double-Entry Ledger Correctness

> Grounded in `double-entry-ledger-architecture` skill guidelines.

---

## 1. Mathematical Balance Invariant

Every financial journal transaction must satisfy:
$$\sum \text{Debits}_{\text{Asset}} = \sum \text{Credits}_{\text{Asset}}$$
- Minimum 2 lines per journal transaction.
- Every line amount must be strictly positive (`units > 0`).

## 2. Immutability & Compensating Reversals

- **Zero Modifications:** Posted transactions and lines can never be updated or deleted. Enforced via application logic and SQLite triggers (`BEFORE UPDATE` and `BEFORE DELETE` raising abort).
- **Compensating Reversals:** Adjustments are made strictly by appending a reversal entry that mirrors the original entry with inverted line types (`Debit` <-> `Credit`), linked via `reversals`.
- A transaction can only be reversed once (preventing double reversals).

## 3. Account Classifications & Normal Balances

- **Asset & Expense:** Normal Debit (`balance = debits - credits`).
- **Liability, Equity & Revenue:** Normal Credit (`balance = credits - debits`).
