use crate::domain::Asset;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AccountClassification {
    Asset,
    Liability,
    Equity,
    Revenue,
    Expense,
}

impl AccountClassification {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountClassification::Asset => "ASSET",
            AccountClassification::Liability => "LIABILITY",
            AccountClassification::Equity => "EQUITY",
            AccountClassification::Revenue => "REVENUE",
            AccountClassification::Expense => "EXPENSE",
        }
    }

    /// Returns true if the normal balance for this classification is Debit.
    pub fn is_normal_debit(&self) -> bool {
        matches!(
            self,
            AccountClassification::Asset | AccountClassification::Expense
        )
    }
}

impl FromStr for AccountClassification {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "ASSET" => Ok(AccountClassification::Asset),
            "LIABILITY" => Ok(AccountClassification::Liability),
            "EQUITY" => Ok(AccountClassification::Equity),
            "REVENUE" => Ok(AccountClassification::Revenue),
            "EXPENSE" => Ok(AccountClassification::Expense),
            other => Err(format!("Unknown account classification: {other}")),
        }
    }
}

impl fmt::Display for AccountClassification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub classification: AccountClassification,
    pub asset: Asset,
    pub is_active: bool,
    pub created_at: String,
}
