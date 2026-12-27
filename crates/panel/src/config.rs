use anyhow::Result;
use kestrel_shared::auth::generate_secret_hex;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanelConfig {
    pub bind: String,
    pub database_url: String,
    pub jwt_secret: String,
}

impl PanelConfig {
    pub fn load() -> Result<Self> {
        let bind = std::env::var("KESTREL_PANEL_BIND").unwrap_or_else(|_| "0.0.0.0:3000".into());
        let database_url = std::env::var("KESTREL_DATABASE_URL")
            .unwrap_or_else(|_| "sqlite://kestrel.db?mode=rwc".into());

        let jwt_secret = if let Ok(s) = std::env::var("KESTREL_JWT_SECRET") {
            s
        } else {
            // Persist a generated secret locally so sessions survive restarts
            let secret_path = Path::new(".kestrel_jwt_secret");
            if secret_path.exists() {
                std::fs::read_to_string(secret_path)?.trim().to_string()
            } else {
                let s = generate_secret_hex();
                let _ = std::fs::write(secret_path, &s);
                s
            }
        };

        Ok(Self {
            bind,
            database_url,
            jwt_secret,
        })
    }
}
