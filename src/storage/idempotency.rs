use crate::storage::db::Database;
use crate::storage::error::StorageError;
use sha2::{Digest, Sha256};
use sqlx::Row;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdempotencyOutcome {
    Acquired,
    Completed(String),
}

#[derive(Clone)]
pub struct IdempotencyStore {
    db: Database,
}

impl IdempotencyStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Computes deterministic SHA-256 hex hash of request payload (DOM-12, DB-05).
    pub fn hash_payload(payload: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(payload);
        hex::encode(hasher.finalize())
    }

    /// Acquires an idempotency lock or returns the cached response (IDEM-01, IDEM-02, IDEM-03).
    pub async fn acquire(
        &self,
        key: &str,
        request_hash: &str,
    ) -> Result<IdempotencyOutcome, StorageError> {
        let existing = sqlx::query(
            "SELECT key, request_hash, response_body, status, locked_until
             FROM idempotency_records WHERE key = $1",
        )
        .bind(key)
        .fetch_optional(self.db.pool())
        .await?;

        if let Some(row) = existing {
            let stored_hash: String = row.try_get("request_hash")?;
            let status: String = row.try_get("status")?;

            if stored_hash != request_hash {
                return Err(StorageError::IdempotencyPayloadMismatch {
                    key: key.to_string(),
                });
            }

            if status == "COMPLETED" {
                let body: Option<String> = row.try_get("response_body")?;
                return Ok(IdempotencyOutcome::Completed(body.unwrap_or_default()));
            }

            if status == "IN_FLIGHT" {
                return Err(StorageError::IdempotencyInFlight {
                    key: key.to_string(),
                });
            }
        }

        // Key does not exist: insert IN_FLIGHT
        let now = chrono::Utc::now();
        let locked_until = now
            .checked_add_signed(chrono::Duration::seconds(60))
            .ok_or_else(|| {
                StorageError::ConstraintViolation(
                    "Timestamp arithmetic overflow when calculating lock expiration".to_string(),
                )
            })?;
        let now_str = now.to_rfc3339();
        let locked_until_str = locked_until.to_rfc3339();

        sqlx::query(
            "INSERT INTO idempotency_records (key, request_hash, response_body, status, created_at, locked_until)
             VALUES ($1, $2, NULL, 'IN_FLIGHT', $3, $4)",
        )
        .bind(key)
        .bind(request_hash)
        .bind(now_str)
        .bind(locked_until_str)
        .execute(self.db.pool())
        .await?;

        Ok(IdempotencyOutcome::Acquired)
    }

    /// Marks the idempotency record as COMPLETED with the resulting response body.
    pub async fn complete(&self, key: &str, response_body: &str) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE idempotency_records
             SET status = 'COMPLETED', response_body = $1
             WHERE key = $2",
        )
        .bind(response_body)
        .bind(key)
        .execute(self.db.pool())
        .await?;

        Ok(())
    }
}
