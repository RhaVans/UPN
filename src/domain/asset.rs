use crate::domain::error::DomainError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Asset {
    #[serde(rename = "IDR")]
    Idr,
    #[serde(rename = "USD")]
    Usd,
    #[serde(rename = "TEST_TOKEN")]
    TestToken,
}

impl Asset {
    /// Returns the standard ISO 4217 or token decimal exponent (DOM-05, OD-05).
    /// - IDR: 0 decimals (ISO 4217, 1 unit = 1 IDR).
    /// - USD: 2 decimals (1 unit = 0.01 USD / 1 cent).
    /// - TEST_TOKEN: 18 decimals (1 unit = 1 wei).
    pub fn exponent(&self) -> u32 {
        match self {
            Asset::Idr => 0,
            Asset::Usd => 2,
            Asset::TestToken => 18,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Asset::Idr => "IDR",
            Asset::Usd => "USD",
            Asset::TestToken => "TEST_TOKEN",
        }
    }
}

impl fmt::Display for Asset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code())
    }
}

impl FromStr for Asset {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_uppercase().as_str() {
            "IDR" => Ok(Asset::Idr),
            "USD" => Ok(Asset::Usd),
            "TEST_TOKEN" => Ok(Asset::TestToken),
            other => Err(DomainError::ValidationError(format!(
                "Unsupported asset or currency: {other}"
            ))),
        }
    }
}
