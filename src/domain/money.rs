use crate::domain::asset::Asset;
use crate::domain::error::DomainError;
use crate::domain::rate::Rate;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Exact integer monetary amount explicitly bound to an Asset (DOM-01, DOM-02, DOM-03).
/// Zero floating-point representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Amount {
    units: u128,
    asset: Asset,
}

impl Amount {
    /// Creates a new positive monetary amount (DOM-09).
    pub fn new(units: u128, asset: Asset) -> Result<Self, DomainError> {
        if units == 0 {
            return Err(DomainError::InvalidAmount(
                "Amount units must be strictly positive (greater than zero)".to_string(),
            ));
        }
        Ok(Self { units, asset })
    }

    /// Internal constructor allowing zero for ledger balances or zero-sum reconciliations.
    pub fn from_raw_parts(units: u128, asset: Asset) -> Self {
        Self { units, asset }
    }

    pub fn units(&self) -> u128 {
        self.units
    }

    pub fn asset(&self) -> Asset {
        self.asset
    }

    /// Checked addition enforcing asset equivalence (DOM-04, DOM-06).
    pub fn checked_add(&self, other: &Self) -> Result<Self, DomainError> {
        if self.asset != other.asset {
            return Err(DomainError::AssetMismatch {
                expected: self.asset,
                found: other.asset,
            });
        }
        let sum = self
            .units
            .checked_add(other.units)
            .ok_or(DomainError::Overflow)?;
        Ok(Self {
            units: sum,
            asset: self.asset,
        })
    }

    /// Checked subtraction enforcing asset equivalence and non-negativity (DOM-04, DOM-06).
    pub fn checked_sub(&self, other: &Self) -> Result<Self, DomainError> {
        if self.asset != other.asset {
            return Err(DomainError::AssetMismatch {
                expected: self.asset,
                found: other.asset,
            });
        }
        let diff = self
            .units
            .checked_sub(other.units)
            .ok_or(DomainError::Overflow)?;
        Ok(Self {
            units: diff,
            asset: self.asset,
        })
    }

    /// Checked comparison enforcing asset equivalence (DOM-04, DOM-06).
    pub fn checked_cmp(&self, other: &Self) -> Result<std::cmp::Ordering, DomainError> {
        if self.asset != other.asset {
            return Err(DomainError::AssetMismatch {
                expected: self.asset,
                found: other.asset,
            });
        }
        Ok(self.units.cmp(&other.units))
    }

    /// Multi-asset conversion using an exact rational rate (DOM-07, DOM-08).
    pub fn convert_with_rate(&self, target_asset: Asset, rate: &Rate) -> Result<Self, DomainError> {
        let converted_units = rate.apply(self.units)?;
        Amount::new(converted_units, target_asset)
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.units, self.asset.code())
    }
}
