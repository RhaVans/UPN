use crate::domain::Asset;
use crate::ledger::account::AccountClassification;
use crate::storage::error::StorageError;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Pool, Row, Sqlite};
use std::str::FromStr;
use std::time::Duration;
use uuid::Uuid;

#[derive(Clone)]
pub struct Database {
    pool: Pool<Sqlite>,
}

impl Database {
    /// Creates or connects to an SQLite database with WAL mode, foreign keys, and synchronous NORMAL (DB-02, DB-03).
    pub async fn new(database_url: &str) -> Result<Self, StorageError> {
        let options = SqliteConnectOptions::from_str(database_url)?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;

        let db = Self { pool };
        db.run_migrations().await?;
        db.seed_standard_accounts().await?;
        Ok(db)
    }

    /// Creates an in-memory SQLite database for fast unit testing.
    pub async fn in_memory() -> Result<Self, StorageError> {
        // Shared in-memory database URI so multiple connections in pool share memory
        let options = SqliteConnectOptions::from_str("sqlite::memory:")?
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;

        let db = Self { pool };
        db.run_migrations().await?;
        db.seed_standard_accounts().await?;
        Ok(db)
    }

    pub fn pool(&self) -> &Pool<Sqlite> {
        &self.pool
    }

    /// Runs the schema migrations (DEL-12).
    pub async fn run_migrations(&self) -> Result<(), StorageError> {
        let schema_sql = include_str!("../../migrations/001_initial_schema.sql");
        sqlx::raw_sql(schema_sql).execute(&self.pool).await?;
        Ok(())
    }

    /// Seeds standard chart of accounts (LED-08).
    pub async fn seed_standard_accounts(&self) -> Result<(), StorageError> {
        let assets = [Asset::Idr, Asset::Usd, Asset::TestToken];
        let now = chrono::Utc::now().to_rfc3339();

        for asset in assets {
            let asset_code = asset.code();
            let standard_accounts = [
                (
                    format!("clearing_{}", asset_code.to_lowercase()),
                    format!("Clearing Account ({})", asset_code),
                    AccountClassification::Asset,
                ),
                (
                    format!("settlement_{}", asset_code.to_lowercase()),
                    format!("Settlement Account ({})", asset_code),
                    AccountClassification::Asset,
                ),
                (
                    format!("user_funds_{}", asset_code.to_lowercase()),
                    format!("Merchant User Funds ({})", asset_code),
                    AccountClassification::Liability,
                ),
                (
                    format!("fee_expense_{}", asset_code.to_lowercase()),
                    format!("Processing Fee Expense ({})", asset_code),
                    AccountClassification::Expense,
                ),
                (
                    format!("fee_revenue_{}", asset_code.to_lowercase()),
                    format!("Network Fee Revenue ({})", asset_code),
                    AccountClassification::Revenue,
                ),
            ];

            for (code, name, classification) in standard_accounts {
                let id = Uuid::new_v4().to_string();
                sqlx::query(
                    "INSERT INTO ledger_accounts (id, code, name, classification, asset, is_active, created_at)
                     VALUES ($1, $2, $3, $4, $5, 1, $6)
                     ON CONFLICT(code) DO NOTHING",
                )
                .bind(id)
                .bind(code)
                .bind(name)
                .bind(classification.as_str())
                .bind(asset_code)
                .bind(&now)
                .execute(&self.pool)
                .await?;
            }
        }

        // Also seed default un-suffixed accounts for IDR
        let default_idr_accounts = [
            (
                "clearing",
                "Clearing Account (IDR)",
                AccountClassification::Asset,
            ),
            (
                "settlement",
                "Settlement Account (IDR)",
                AccountClassification::Asset,
            ),
            (
                "user_funds",
                "Merchant User Funds (IDR)",
                AccountClassification::Liability,
            ),
            (
                "fee_expense",
                "Processing Fee Expense (IDR)",
                AccountClassification::Expense,
            ),
            (
                "fee_revenue",
                "Network Fee Revenue (IDR)",
                AccountClassification::Revenue,
            ),
        ];

        for (code, name, classification) in default_idr_accounts {
            let id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO ledger_accounts (id, code, name, classification, asset, is_active, created_at)
                 VALUES ($1, $2, $3, $4, 'IDR', 1, $5)
                 ON CONFLICT(code) DO NOTHING",
            )
            .bind(id)
            .bind(code)
            .bind(name)
            .bind(classification.as_str())
            .bind(&now)
            .execute(&self.pool)
            .await?;
        }

        Ok(())
    }

    /// Verifies current journal mode in SQLite (for T-PER-04).
    pub async fn query_journal_mode(&self) -> Result<String, StorageError> {
        let row = sqlx::query("PRAGMA journal_mode")
            .fetch_one(&self.pool)
            .await?;
        let mode: String = row.try_get(0)?;
        Ok(mode.to_lowercase())
    }
}
