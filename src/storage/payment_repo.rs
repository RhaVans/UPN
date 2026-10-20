use crate::domain::{Amount, Asset, PaymentIntent, PaymentState};
use crate::storage::db::Database;
use crate::storage::error::StorageError;
use chrono::{DateTime, Utc};
use sqlx::Row;
use std::str::FromStr;
use uuid::Uuid;

#[derive(Clone)]
pub struct PaymentRepository {
    db: Database,
}

impl PaymentRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Persists a new payment intent (DOM-10, DOM-11).
    pub async fn save_intent(&self, intent: &PaymentIntent) -> Result<(), StorageError> {
        let amount_units = intent.amount.units().to_string();
        let asset = intent.amount.asset().code();
        let settlement_asset = intent.settlement_asset.code();
        let status = intent.state.as_str();
        let created_at_str = intent.created_at.to_rfc3339();
        let updated_at_str = intent.updated_at.to_rfc3339();

        sqlx::query(
            "INSERT INTO payment_intents (id, amount_units, asset, description, payment_method, settlement_asset, status, idempotency_key, mode, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(intent.id.to_string())
        .bind(amount_units)
        .bind(asset)
        .bind(&intent.description)
        .bind(&intent.payment_method)
        .bind(settlement_asset)
        .bind(status)
        .bind(&intent.idempotency_key)
        .bind(&intent.mode)
        .bind(created_at_str)
        .bind(updated_at_str)
        .execute(self.db.pool())
        .await?;

        Ok(())
    }

    /// Retrieves a payment intent by ID.
    pub async fn get_intent(&self, id: Uuid) -> Result<PaymentIntent, StorageError> {
        let id_str = id.to_string();
        let row = sqlx::query(
            "SELECT id, amount_units, asset, description, payment_method, settlement_asset, status, idempotency_key, mode, created_at, updated_at
             FROM payment_intents WHERE id = $1",
        )
        .bind(&id_str)
        .fetch_optional(self.db.pool())
        .await?
        .ok_or_else(|| StorageError::NotFound(id_str.clone()))?;

        let amount_units_str: String = row.try_get("amount_units")?;
        let asset_str: String = row.try_get("asset")?;
        let units = amount_units_str.parse::<u128>().map_err(|e| {
            StorageError::ConstraintViolation(format!("Invalid amount integer string: {e}"))
        })?;
        let asset = Asset::from_str(&asset_str).map_err(StorageError::Domain)?;
        let amount = Amount::new(units, asset).map_err(StorageError::Domain)?;

        let settlement_asset_str: String = row.try_get("settlement_asset")?;
        let settlement_asset =
            Asset::from_str(&settlement_asset_str).map_err(StorageError::Domain)?;

        let status_str: String = row.try_get("status")?;
        let state = PaymentState::from_str(&status_str).map_err(StorageError::Domain)?;

        let created_at_str: String = row.try_get("created_at")?;
        let created_at = DateTime::parse_from_rfc3339(&created_at_str)
            .map(|dt| dt.with_timezone(&Utc))
            .map_err(|e| StorageError::ConstraintViolation(format!("Invalid timestamp: {e}")))?;

        let updated_at_str: String = row.try_get("updated_at")?;
        let updated_at = DateTime::parse_from_rfc3339(&updated_at_str)
            .map(|dt| dt.with_timezone(&Utc))
            .map_err(|e| StorageError::ConstraintViolation(format!("Invalid timestamp: {e}")))?;

        Ok(PaymentIntent {
            id,
            amount,
            description: row.try_get("description")?,
            payment_method: row.try_get("payment_method")?,
            settlement_asset,
            mode: row.try_get("mode")?,
            state,
            created_at,
            updated_at,
            idempotency_key: row.try_get("idempotency_key")?,
        })
    }

    /// Updates intent state atomically.
    pub async fn update_status(
        &self,
        id: Uuid,
        new_state: PaymentState,
    ) -> Result<(), StorageError> {
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query("UPDATE payment_intents SET status = $1, updated_at = $2 WHERE id = $3")
            .bind(new_state.as_str())
            .bind(now)
            .bind(id.to_string())
            .execute(self.db.pool())
            .await?;

        Ok(())
    }

    /// Records an immutable audit log event (SEC-05).
    pub async fn record_audit_event(
        &self,
        entity_type: &str,
        entity_id: &str,
        action: &str,
        payload: &str,
    ) -> Result<(), StorageError> {
        let id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO audit_events (id, entity_type, entity_id, action, payload, created_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(entity_type)
        .bind(entity_id)
        .bind(action)
        .bind(payload)
        .bind(now)
        .execute(self.db.pool())
        .await?;

        Ok(())
    }
}
