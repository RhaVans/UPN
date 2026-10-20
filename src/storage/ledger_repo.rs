use crate::domain::{Amount, Asset};
use crate::ledger::account::{Account, AccountClassification};
use crate::ledger::engine::LedgerEngine;
use crate::ledger::entry::{EntryType, JournalEntry, JournalLine, NewJournalEntry};
use crate::ledger::error::LedgerError;
use crate::storage::db::Database;
use crate::storage::error::StorageError;
use sqlx::Row;
use std::str::FromStr;
use uuid::Uuid;

#[derive(Clone)]
pub struct LedgerRepository {
    db: Database,
}

impl LedgerRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Finds an active account by code.
    pub async fn find_account_by_code(&self, code: &str) -> Result<Account, StorageError> {
        let row = sqlx::query(
            "SELECT id, code, name, classification, asset, is_active, created_at
             FROM ledger_accounts WHERE code = $1",
        )
        .bind(code)
        .fetch_optional(self.db.pool())
        .await?
        .ok_or_else(|| LedgerError::AccountNotFound(code.to_string()))?;

        let id_str: String = row.try_get("id")?;
        let id = Uuid::parse_str(&id_str)
            .map_err(|e| LedgerError::DatabaseError(format!("Invalid UUID: {e}")))?;

        let classification_str: String = row.try_get("classification")?;
        let classification = AccountClassification::from_str(&classification_str)
            .map_err(LedgerError::DatabaseError)?;

        let asset_str: String = row.try_get("asset")?;
        let asset = Asset::from_str(&asset_str).map_err(StorageError::Domain)?;

        let is_active_int: i64 = row.try_get("is_active")?;

        Ok(Account {
            id,
            code: row.try_get("code")?,
            name: row.try_get("name")?,
            classification,
            asset,
            is_active: is_active_int == 1,
            created_at: row.try_get("created_at")?,
        })
    }

    /// Posts a balanced journal entry in a single atomic database transaction (DB-04, LED-01, LED-02).
    pub async fn post_entry(
        &self,
        new_entry: &NewJournalEntry,
    ) -> Result<JournalEntry, StorageError> {
        // Enforce ledger invariants in application logic first
        LedgerEngine::validate_entry(new_entry)?;

        let mut tx = self.db.pool().begin().await?;

        let entry_id = Uuid::new_v4();
        let entry_id_str = entry_id.to_string();
        let posted_at = chrono::Utc::now().to_rfc3339();

        // 1. Insert header
        sqlx::query(
            "INSERT INTO journal_entries (id, reference_id, description, posted_at)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(&entry_id_str)
        .bind(&new_entry.reference_id)
        .bind(&new_entry.description)
        .bind(&posted_at)
        .execute(&mut *tx)
        .await?;

        // 2. Insert lines
        let mut lines = Vec::new();
        for (idx, line) in new_entry.lines.iter().enumerate() {
            let line_id = Uuid::new_v4();
            let seq = u32::try_from(idx).map_err(|e| LedgerError::DatabaseError(e.to_string()))?;
            let amount_str = line.amount.units().to_string();
            let asset_str = line.amount.asset().code().to_string();

            sqlx::query(
                "INSERT INTO journal_lines (id, journal_entry_id, account_id, amount_units, asset, entry_type, sequence_num, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            )
            .bind(line_id.to_string())
            .bind(&entry_id_str)
            .bind(line.account_id.to_string())
            .bind(&amount_str)
            .bind(&asset_str)
            .bind(line.entry_type.as_str())
            .bind(i64::from(seq))
            .bind(&posted_at)
            .execute(&mut *tx)
            .await?;

            lines.push(JournalLine {
                id: line_id,
                journal_entry_id: entry_id,
                account_id: line.account_id,
                amount: line.amount,
                entry_type: line.entry_type,
                sequence_num: seq,
                created_at: posted_at.clone(),
            });
        }

        tx.commit().await?;

        Ok(JournalEntry {
            id: entry_id,
            reference_id: new_entry.reference_id.clone(),
            description: new_entry.description.clone(),
            posted_at,
            lines,
        })
    }

    /// Fetches a journal entry and its lines by ID.
    pub async fn get_entry(&self, entry_id: Uuid) -> Result<JournalEntry, StorageError> {
        let entry_id_str = entry_id.to_string();
        let header_row = sqlx::query(
            "SELECT id, reference_id, description, posted_at
             FROM journal_entries WHERE id = $1",
        )
        .bind(&entry_id_str)
        .fetch_optional(self.db.pool())
        .await?
        .ok_or_else(|| LedgerError::EntryNotFound(entry_id_str.clone()))?;

        let lines_rows = sqlx::query(
            "SELECT id, journal_entry_id, account_id, amount_units, asset, entry_type, sequence_num, created_at
             FROM journal_lines WHERE journal_entry_id = $1 ORDER BY sequence_num ASC",
        )
        .bind(&entry_id_str)
        .fetch_all(self.db.pool())
        .await?;

        let mut lines = Vec::new();
        for row in lines_rows {
            let id: String = row.try_get("id")?;
            let journal_entry_id: String = row.try_get("journal_entry_id")?;
            let account_id: String = row.try_get("account_id")?;
            let amount_units_str: String = row.try_get("amount_units")?;
            let asset_str: String = row.try_get("asset")?;
            let entry_type_str: String = row.try_get("entry_type")?;
            let sequence_num: i64 = row.try_get("sequence_num")?;
            let created_at: String = row.try_get("created_at")?;

            let units =
                amount_units_str
                    .parse::<u128>()
                    .map_err(|e| LedgerError::InvalidAmountString {
                        value: amount_units_str,
                        reason: e.to_string(),
                    })?;
            let asset = Asset::from_str(&asset_str).map_err(StorageError::Domain)?;
            let amount = Amount::from_raw_parts(units, asset);
            let entry_type =
                EntryType::from_str(&entry_type_str).map_err(LedgerError::DatabaseError)?;

            lines.push(JournalLine {
                id: Uuid::parse_str(&id).map_err(|e| LedgerError::DatabaseError(e.to_string()))?,
                journal_entry_id: Uuid::parse_str(&journal_entry_id)
                    .map_err(|e| LedgerError::DatabaseError(e.to_string()))?,
                account_id: Uuid::parse_str(&account_id)
                    .map_err(|e| LedgerError::DatabaseError(e.to_string()))?,
                amount,
                entry_type,
                sequence_num: u32::try_from(sequence_num)
                    .map_err(|e| LedgerError::DatabaseError(e.to_string()))?,
                created_at,
            });
        }

        Ok(JournalEntry {
            id: entry_id,
            reference_id: header_row.try_get("reference_id")?,
            description: header_row.try_get("description")?,
            posted_at: header_row.try_get("posted_at")?,
            lines,
        })
    }

    /// Reverses an existing journal entry using a compensating entry (LED-05).
    pub async fn reverse_entry(
        &self,
        original_entry_id: Uuid,
        reason: &str,
    ) -> Result<JournalEntry, StorageError> {
        let original_entry = self.get_entry(original_entry_id).await?;

        // Check if already reversed
        let already_reversed = sqlx::query("SELECT id FROM reversals WHERE original_entry_id = $1")
            .bind(original_entry_id.to_string())
            .fetch_optional(self.db.pool())
            .await?;

        if already_reversed.is_some() {
            return Err(LedgerError::AlreadyReversed(original_entry_id.to_string()).into());
        }

        let reversal_candidate = LedgerEngine::create_reversal(&original_entry, reason);
        let reversal_entry = self.post_entry(&reversal_candidate).await?;

        // Link in reversals table
        let reversal_link_id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO reversals (id, original_entry_id, reversal_entry_id, reason, created_at)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(reversal_link_id)
        .bind(original_entry_id.to_string())
        .bind(reversal_entry.id.to_string())
        .bind(reason)
        .bind(now)
        .execute(self.db.pool())
        .await?;

        Ok(reversal_entry)
    }

    /// Calculates net balance for an account (LED-07, LED-08).
    pub async fn get_account_balance(&self, account_id: Uuid) -> Result<i128, StorageError> {
        let account_id_str = account_id.to_string();
        let acc_row = sqlx::query("SELECT classification FROM ledger_accounts WHERE id = $1")
            .bind(&account_id_str)
            .fetch_optional(self.db.pool())
            .await?
            .ok_or_else(|| LedgerError::AccountNotFound(account_id_str.clone()))?;

        let classification_str: String = acc_row.try_get("classification")?;
        let classification = AccountClassification::from_str(&classification_str)
            .map_err(LedgerError::DatabaseError)?;

        let lines_rows = sqlx::query(
            "SELECT id, journal_entry_id, account_id, amount_units, asset, entry_type, sequence_num, created_at
             FROM journal_lines WHERE account_id = $1",
        )
        .bind(&account_id_str)
        .fetch_all(self.db.pool())
        .await?;

        let mut lines = Vec::new();
        for row in lines_rows {
            let id: String = row.try_get("id")?;
            let journal_entry_id: String = row.try_get("journal_entry_id")?;
            let amount_units_str: String = row.try_get("amount_units")?;
            let asset_str: String = row.try_get("asset")?;
            let entry_type_str: String = row.try_get("entry_type")?;
            let sequence_num: i64 = row.try_get("sequence_num")?;
            let created_at: String = row.try_get("created_at")?;

            let units =
                amount_units_str
                    .parse::<u128>()
                    .map_err(|e| LedgerError::InvalidAmountString {
                        value: amount_units_str,
                        reason: e.to_string(),
                    })?;
            let asset = Asset::from_str(&asset_str).map_err(StorageError::Domain)?;
            let amount = Amount::from_raw_parts(units, asset);
            let entry_type =
                EntryType::from_str(&entry_type_str).map_err(LedgerError::DatabaseError)?;

            lines.push(JournalLine {
                id: Uuid::parse_str(&id).map_err(|e| LedgerError::DatabaseError(e.to_string()))?,
                journal_entry_id: Uuid::parse_str(&journal_entry_id)
                    .map_err(|e| LedgerError::DatabaseError(e.to_string()))?,
                account_id,
                amount,
                entry_type,
                sequence_num: u32::try_from(sequence_num)
                    .map_err(|e| LedgerError::DatabaseError(e.to_string()))?,
                created_at,
            });
        }

        Ok(LedgerEngine::calculate_balance(classification, &lines)?)
    }

    /// Attempts direct UPDATE on a posted journal entry to verify SQLite trigger (T-LED-05).
    pub async fn attempt_direct_update_entry(&self, entry_id: Uuid) -> Result<(), StorageError> {
        sqlx::query("UPDATE journal_entries SET description = 'tampered' WHERE id = $1")
            .bind(entry_id.to_string())
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// Attempts direct DELETE on a posted journal entry to verify SQLite trigger (T-LED-05).
    pub async fn attempt_direct_delete_entry(&self, entry_id: Uuid) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM journal_entries WHERE id = $1")
            .bind(entry_id.to_string())
            .execute(self.db.pool())
            .await?;
        Ok(())
    }
}
