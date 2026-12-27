use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeStatus {
    Online,
    Offline,
    Degraded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: Uuid,
    pub name: String,
    pub fqdn: String,
    pub scheme: String,
    pub daemon_port: u16,
    pub memory_mb: u64,
    pub disk_mb: u64,
    pub status: NodeStatus,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl Node {
    pub fn base_url(&self) -> String {
        format!("{}://{}:{}", self.scheme, self.fqdn, self.daemon_port)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateNodeRequest {
    pub name: String,
    pub fqdn: String,
    #[serde(default = "default_scheme")]
    pub scheme: String,
    #[serde(default = "default_daemon_port")]
    pub daemon_port: u16,
    pub memory_mb: u64,
    pub disk_mb: u64,
}

fn default_scheme() -> String {
    "https".to_string()
}

fn default_daemon_port() -> u16 {
    8443
}

/// Returned once when a node is created so the administrator can configure `kestreld`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeEnrollmentResponse {
    pub node: Node,
    pub daemon_secret: String,
    pub sample_daemon_config: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeSystemInfo {
    pub hostname: String,
    pub os_name: String,
    pub kernel_version: String,
    pub cpu_cores: usize,
    pub total_memory_mb: u64,
    pub used_memory_mb: u64,
    pub docker_connected: bool,
    pub docker_version: Option<String>,
    pub daemon_version: String,
}
