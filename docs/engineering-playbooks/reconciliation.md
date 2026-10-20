# Engineering Playbook: Settlement & Reconciliation

> Grounded in `qa-methodology` and `double-entry-ledger-architecture`.

---

## 1. Discrepancy Classification

The `ReconciliationEngine` compares internal intent/ledger state against external settlement reports and classifies records into 5 distinct categories:

1. **Matched:** Internal record and provider record agree exactly on amount and final state.
2. **MissingInInternal:** Provider settlement file contains a transaction missing from internal records.
3. **MissingInProvider:** Internal transaction expected to be settled is absent from provider report.
4. **AmountMismatch:** Internal amount units differ from provider settlement units.
5. **StatusMismatch:** Disagreement in terminal status (e.g. internal `Settled` vs provider `FAILED`).

## 2. Review Routing

- Any record exhibiting `MissingInInternal`, `MissingInProvider`, `AmountMismatch`, or `StatusMismatch` is marked `requires_review = true` and logged as a reconciliation exception in the audit table.
- Automated payout retry is strictly blocked when under review (SM-06).
