use crate::domain::Asset;
use crate::ledger::account::AccountClassification;
use crate::ledger::entry::{EntryType, JournalEntry, JournalLine, NewJournalEntry, NewJournalLine};
use crate::ledger::error::LedgerError;
use std::collections::BTreeMap;

pub struct LedgerEngine;

impl LedgerEngine {
    /// Validates all mathematical and accounting invariants for a journal entry (LED-01, LED-02, LED-03, LED-06).
    pub fn validate_entry(entry: &NewJournalEntry) -> Result<(), LedgerError> {
        if entry.lines.len() < 2 {
            return Err(LedgerError::TooFewLines(entry.lines.len()));
        }

        // Group lines by Asset
        let mut totals_by_asset: BTreeMap<Asset, (u128, u128)> = BTreeMap::new();

        for line in &entry.lines {
            if line.amount.units() == 0 {
                return Err(LedgerError::ZeroAmountLine);
            }

            let asset = line.amount.asset();
            let (debits, credits) = totals_by_asset.entry(asset).or_insert((0, 0));

            match line.entry_type {
                EntryType::Debit => {
                    *debits = debits.checked_add(line.amount.units()).ok_or_else(|| {
                        LedgerError::DatabaseError("Debits overflowed".to_string())
                    })?;
                }
                EntryType::Credit => {
                    *credits = credits.checked_add(line.amount.units()).ok_or_else(|| {
                        LedgerError::DatabaseError("Credits overflowed".to_string())
                    })?;
                }
            }
        }

        // If multiple assets are involved in a single entry without conversion, reject (LED-03)
        if totals_by_asset.len() > 1 {
            return Err(LedgerError::MixedAssetsWithoutConversion);
        }

        // Verify balance for each asset: Debits == Credits (LED-02)
        for (asset, (debits, credits)) in totals_by_asset {
            if debits != credits {
                return Err(LedgerError::UnbalancedLines {
                    asset,
                    debits,
                    credits,
                });
            }
        }

        Ok(())
    }

    /// Constructs a compensating reversal entry for an existing posted entry (LED-05).
    /// Swaps Debit <-> Credit for every line, keeping accounts and amounts identical.
    pub fn create_reversal(original: &JournalEntry, reason: &str) -> NewJournalEntry {
        let reversed_lines: Vec<NewJournalLine> = original
            .lines
            .iter()
            .map(|line| NewJournalLine {
                account_id: line.account_id,
                amount: line.amount,
                entry_type: line.entry_type.opposite(),
            })
            .collect();

        NewJournalEntry {
            reference_id: format!("rev-{}", original.id),
            description: format!("Reversal of {}: {}", original.id, reason),
            lines: reversed_lines,
        }
    }

    /// Calculates net balance for an account according to its classification normal balance (LED-07, LED-08).
    /// - Normal Debit (Asset, Expense): `balance = debits - credits`
    /// - Normal Credit (Liability, Equity, Revenue): `balance = credits - debits`
    pub fn calculate_balance(
        classification: AccountClassification,
        lines: &[JournalLine],
    ) -> Result<i128, LedgerError> {
        let mut total_debits: u128 = 0;
        let mut total_credits: u128 = 0;

        for line in lines {
            match line.entry_type {
                EntryType::Debit => {
                    total_debits = total_debits
                        .checked_add(line.amount.units())
                        .ok_or_else(|| LedgerError::DatabaseError("Debits overflow".to_string()))?;
                }
                EntryType::Credit => {
                    total_credits =
                        total_credits
                            .checked_add(line.amount.units())
                            .ok_or_else(|| {
                                LedgerError::DatabaseError("Credits overflow".to_string())
                            })?;
                }
            }
        }

        let debits_i128 =
            i128::try_from(total_debits).map_err(|e| LedgerError::DatabaseError(e.to_string()))?;
        let credits_i128 =
            i128::try_from(total_credits).map_err(|e| LedgerError::DatabaseError(e.to_string()))?;

        if classification.is_normal_debit() {
            debits_i128
                .checked_sub(credits_i128)
                .ok_or_else(|| LedgerError::DatabaseError("Balance underflow".to_string()))
        } else {
            credits_i128
                .checked_sub(debits_i128)
                .ok_or_else(|| LedgerError::DatabaseError("Balance underflow".to_string()))
        }
    }
}
