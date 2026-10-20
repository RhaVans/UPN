use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReversalRecord {
    pub id: Uuid,
    pub original_entry_id: Uuid,
    pub reversal_entry_id: Uuid,
    pub reason: String,
    pub created_at: String,
}
