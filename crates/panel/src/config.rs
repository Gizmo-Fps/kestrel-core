use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanelConfig {
    pub bind: String,
    pub database_url: String,
}

impl PanelConfig {
    pub fn load() -> Result<Self> {
        let bind = std::env::var("KESTREL_PANEL_BIND").unwrap_or_else(|_| "0.0.0.0:3000".into());
        let database_url = std::env::var("KESTREL_DATABASE_URL")
            .unwrap_or_else(|_| "sqlite://kestrel.db?mode=rwc".into());

        Ok(Self { bind, database_url })
    }
}
