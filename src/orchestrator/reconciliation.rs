use crate::domain::{Amount, Asset, PaymentState};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderBatchRecord {
    pub reference_id: String,
    pub payment_intent_id: Uuid,
    pub amount_units: u128,
    pub asset: Asset,
    pub status: String,
    pub settled_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InternalRecord {
    pub payment_intent_id: Uuid,
    pub amount: Amount,
    pub state: PaymentState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscrepancyType {
    Matched,
    MissingInInternal,
    MissingInProvider,
    AmountMismatch {
        internal_units: u128,
        provider_units: u128,
    },
    StatusMismatch {
        internal_state: PaymentState,
        provider_status: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationItem {
    pub payment_intent_id: Uuid,
    pub discrepancy: DiscrepancyType,
    pub requires_review: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationReport {
    pub total_internal_records: usize,
    pub total_provider_records: usize,
    pub matched_count: usize,
    pub discrepancy_count: usize,
    pub items: Vec<ReconciliationItem>,
}

pub struct ReconciliationEngine;

impl ReconciliationEngine {
    /// Compares internal database records against provider settlement files (REC-01, REC-02, REC-03, REC-04).
    pub fn reconcile(
        internal_records: &[InternalRecord],
        provider_records: &[ProviderBatchRecord],
    ) -> ReconciliationReport {
        let mut internal_map: HashMap<Uuid, &InternalRecord> = HashMap::new();
        for rec in internal_records {
            internal_map.insert(rec.payment_intent_id, rec);
        }

        let mut provider_map: HashMap<Uuid, &ProviderBatchRecord> = HashMap::new();
        for prov in provider_records {
            provider_map.insert(prov.payment_intent_id, prov);
        }

        let mut items = Vec::new();
        let mut matched_count: usize = 0;
        let mut discrepancy_count: usize = 0;

        // 1. Check all internal records against provider records
        for (id, internal) in &internal_map {
            match provider_map.get(id) {
                Some(prov) => {
                    // Check amount match
                    if internal.amount.units() != prov.amount_units {
                        discrepancy_count = discrepancy_count.saturating_add(1);
                        items.push(ReconciliationItem {
                            payment_intent_id: *id,
                            discrepancy: DiscrepancyType::AmountMismatch {
                                internal_units: internal.amount.units(),
                                provider_units: prov.amount_units,
                            },
                            requires_review: true,
                        });
                        continue;
                    }

                    // Check status alignment
                    let is_status_aligned = matches!(
                        (internal.state, prov.status.as_str()),
                        (PaymentState::PaymentConfirmed, "CONFIRMED")
                            | (PaymentState::Settled, "SETTLED")
                            | (PaymentState::Failed, "FAILED")
                    );

                    if is_status_aligned {
                        matched_count = matched_count.saturating_add(1);
                        items.push(ReconciliationItem {
                            payment_intent_id: *id,
                            discrepancy: DiscrepancyType::Matched,
                            requires_review: false,
                        });
                    } else {
                        discrepancy_count = discrepancy_count.saturating_add(1);
                        items.push(ReconciliationItem {
                            payment_intent_id: *id,
                            discrepancy: DiscrepancyType::StatusMismatch {
                                internal_state: internal.state,
                                provider_status: prov.status.clone(),
                            },
                            requires_review: true,
                        });
                    }
                }
                None => {
                    // Present in internal, missing in provider report
                    discrepancy_count = discrepancy_count.saturating_add(1);
                    items.push(ReconciliationItem {
                        payment_intent_id: *id,
                        discrepancy: DiscrepancyType::MissingInProvider,
                        requires_review: true,
                    });
                }
            }
        }

        // 2. Check for records in provider that do not exist internally
        for id in provider_map.keys() {
            if !internal_map.contains_key(id) {
                discrepancy_count = discrepancy_count.saturating_add(1);
                items.push(ReconciliationItem {
                    payment_intent_id: *id,
                    discrepancy: DiscrepancyType::MissingInInternal,
                    requires_review: true,
                });
            }
        }

        ReconciliationReport {
            total_internal_records: internal_records.len(),
            total_provider_records: provider_records.len(),
            matched_count,
            discrepancy_count,
            items,
        }
    }
}
