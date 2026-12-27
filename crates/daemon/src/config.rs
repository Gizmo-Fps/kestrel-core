use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonConfig {
    pub node_id: Uuid,
    pub secret: String,
    #[serde(default = "default_bind")]
    pub bind: String,
    #[serde(default = "default_sftp_port")]
    pub sftp_port: u16,
    #[serde(default = "default_data_dir")]
    pub data_dir: PathBuf,
    #[serde(default = "default_docker_network")]
    pub docker_network: String,
}

fn default_bind() -> String {
    "0.0.0.0:8443".to_string()
}

fn default_sftp_port() -> u16 {
    2022
}

fn default_data_dir() -> PathBuf {
    PathBuf::from("./data/volumes")
}

fn default_docker_network() -> String {
    "kestrel_net".to_string()
}

impl DaemonConfig {
    /// Loads configuration from `kestreld.toml` (or path in `KESTREL_DAEMON_CONFIG`),
    /// with optional overrides from environment variables.
    pub fn load() -> Result<Self> {
        let config_path = std::env::var("KESTREL_DAEMON_CONFIG")
            .unwrap_or_else(|_| "kestreld.toml".to_string());

        let mut cfg = if Path::new(&config_path).exists() {
            let raw = std::fs::read_to_string(&config_path)
                .with_context(|| format!("failed to read {}", config_path))?;
            toml::from_str::<DaemonConfig>(&raw)
                .with_context(|| format!("failed to parse {}", config_path))?
        } else {
            let node_id = std::env::var("KESTREL_NODE_ID")
                .ok()
                .and_then(|v| Uuid::parse_str(&v).ok())
                .unwrap_or_else(Uuid::new_v4);
            let secret = std::env::var("KESTREL_SECRET")
                .unwrap_or_else(|_| kestrel_shared::auth::generate_secret_hex());

            DaemonConfig {
                node_id,
                secret,
                bind: default_bind(),
                sftp_port: default_sftp_port(),
                data_dir: default_data_dir(),
                docker_network: default_docker_network(),
            }
        };

        if let Ok(bind) = std::env::var("KESTREL_BIND") {
            cfg.bind = bind;
        }
        if let Ok(secret) = std::env::var("KESTREL_SECRET") {
            cfg.secret = secret;
        }
        if let Ok(node_id) = std::env::var("KESTREL_NODE_ID") {
            cfg.node_id = Uuid::parse_str(&node_id).context("invalid KESTREL_NODE_ID UUID")?;
        }
        if let Ok(data_dir) = std::env::var("KESTREL_DATA_DIR") {
            cfg.data_dir = PathBuf::from(data_dir);
        }

        std::fs::create_dir_all(&cfg.data_dir)
            .with_context(|| format!("failed to create data_dir {:?}", cfg.data_dir))?;

        Ok(cfg)
    }
}
