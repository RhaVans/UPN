use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainConfig {
    pub chain_id: u64,
    pub network_name: String,
    pub token_contract: String,
    pub required_confirmations: u64,
    pub rpc_timeout_ms: u64,
}

impl Default for ChainConfig {
    fn default() -> Self {
        Self {
            chain_id: 11155111, // Ethereum Sepolia testnet
            network_name: "Sepolia Testnet".to_string(),
            token_contract: "0x1234567890123456789012345678901234567890".to_string(),
            required_confirmations: 2, // Configured confirmation depth (DEL-14)
            rpc_timeout_ms: 5000,
        }
    }
}
