use crate::domain::error::DomainError;
use serde::{Deserialize, Serialize};

/// Exact rational conversion rate (DOM-08, DEL-11, ADR-003).
/// Stores an exact integer ratio (numerator / denominator), entirely eliminating
/// floating-point IEEE 754 precision loss.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rate {
    pub numerator: u64,
    pub denominator: u64,
}

impl Rate {
    pub fn new(numerator: u64, denominator: u64) -> Result<Self, DomainError> {
        if denominator == 0 {
            return Err(DomainError::InvalidRate(
                "Rate denominator must be strictly greater than zero".to_string(),
            ));
        }
        if numerator == 0 {
            return Err(DomainError::InvalidRate(
                "Rate numerator must be strictly greater than zero".to_string(),
            ));
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    /// Multiply an amount by this rate using checked 128-bit integer math:
    /// `(amount * numerator) / denominator`
    pub fn apply(&self, amount_units: u128) -> Result<u128, DomainError> {
        let num_128 = u128::from(self.numerator);
        let den_128 = u128::from(self.denominator);

        let multiplied = amount_units
            .checked_mul(num_128)
            .ok_or(DomainError::Overflow)?;

        let result = multiplied
            .checked_div(den_128)
            .ok_or(DomainError::Overflow)?;

        Ok(result)
    }
}
