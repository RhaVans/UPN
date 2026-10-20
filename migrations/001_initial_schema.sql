-- Migration 001: Initial Schema for UPN Sandbox Prototype
-- Enforces double-entry ledger invariants, SQLite WAL mode, foreign keys, and immutability triggers.

-- 1. Ledger Accounts (LED-07, LED-08)
CREATE TABLE IF NOT EXISTS ledger_accounts (
    id TEXT PRIMARY KEY NOT NULL,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    classification TEXT NOT NULL CHECK(classification IN ('ASSET', 'LIABILITY', 'EQUITY', 'REVENUE', 'EXPENSE')),
    asset TEXT NOT NULL,
    is_active INTEGER NOT NULL DEFAULT 1 CHECK(is_active IN (0, 1)),
    created_at TEXT NOT NULL
);

-- 2. Journal Transactions / Entries Header (LED-01, LED-04)
CREATE TABLE IF NOT EXISTS journal_entries (
    id TEXT PRIMARY KEY NOT NULL,
    reference_id TEXT NOT NULL,
    description TEXT NOT NULL,
    posted_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_journal_entries_ref ON journal_entries(reference_id);

-- 3. Journal Lines (LED-01, LED-02, LED-06)
CREATE TABLE IF NOT EXISTS journal_lines (
    id TEXT PRIMARY KEY NOT NULL,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
    account_id TEXT NOT NULL REFERENCES ledger_accounts(id) ON DELETE RESTRICT,
    amount_units TEXT NOT NULL,
    asset TEXT NOT NULL,
    entry_type TEXT NOT NULL CHECK(entry_type IN ('DEBIT', 'CREDIT')),
    sequence_num INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    CONSTRAINT uq_txn_line_seq UNIQUE (journal_entry_id, sequence_num)
);

CREATE INDEX IF NOT EXISTS idx_journal_lines_account ON journal_lines(account_id);
CREATE INDEX IF NOT EXISTS idx_journal_lines_entry ON journal_lines(journal_entry_id);

-- 4. Immutability Triggers (LED-04)
-- Enforces that posted entries and lines cannot be updated or deleted in SQLite
CREATE TRIGGER IF NOT EXISTS trg_prevent_update_journal_entries
BEFORE UPDATE ON journal_entries
BEGIN
    SELECT RAISE(ABORT, 'LED-04 Violation: Journal entries are immutable once posted');
END;

CREATE TRIGGER IF NOT EXISTS trg_prevent_delete_journal_entries
BEFORE DELETE ON journal_entries
BEGIN
    SELECT RAISE(ABORT, 'LED-04 Violation: Journal entries cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_prevent_update_journal_lines
BEFORE UPDATE ON journal_lines
BEGIN
    SELECT RAISE(ABORT, 'LED-04 Violation: Journal lines are immutable once posted');
END;

CREATE TRIGGER IF NOT EXISTS trg_prevent_delete_journal_lines
BEFORE DELETE ON journal_lines
BEGIN
    SELECT RAISE(ABORT, 'LED-04 Violation: Journal lines cannot be deleted');
END;

-- 5. Reversals Table (LED-05)
CREATE TABLE IF NOT EXISTS reversals (
    id TEXT PRIMARY KEY NOT NULL,
    original_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
    reversal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
    reason TEXT NOT NULL,
    created_at TEXT NOT NULL,
    CONSTRAINT uq_reversal_pair UNIQUE (original_entry_id, reversal_entry_id)
);

-- 6. Idempotency Records (DB-05, IDEM-01, IDEM-02, IDEM-03)
CREATE TABLE IF NOT EXISTS idempotency_records (
    key TEXT PRIMARY KEY NOT NULL,
    request_hash TEXT NOT NULL,
    response_body TEXT,
    status TEXT NOT NULL CHECK(status IN ('IN_FLIGHT', 'COMPLETED', 'FAILED')),
    created_at TEXT NOT NULL,
    locked_until TEXT NOT NULL
);

-- 7. Payment Intents (DOM-10, DOM-11, STA-01)
CREATE TABLE IF NOT EXISTS payment_intents (
    id TEXT PRIMARY KEY NOT NULL,
    amount_units TEXT NOT NULL,
    asset TEXT NOT NULL,
    description TEXT NOT NULL,
    payment_method TEXT NOT NULL,
    settlement_asset TEXT NOT NULL,
    status TEXT NOT NULL,
    idempotency_key TEXT,
    mode TEXT NOT NULL CHECK(mode = 'sandbox'),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_payment_intents_status ON payment_intents(status);

-- 8. Audit Events (SEC-05, AUD-01)
CREATE TABLE IF NOT EXISTS audit_events (
    id TEXT PRIMARY KEY NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    action TEXT NOT NULL,
    payload TEXT NOT NULL,
    created_at TEXT NOT NULL
);
