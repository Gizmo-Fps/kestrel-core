use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerState {
    Installing,
    Offline,
    Starting,
    Running,
    Stopping,
    Crashed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerAction {
    Start,
    Stop,
    Restart,
    Kill,
}

/// Strict container resource & isolation limits enforced via Docker / cgroups.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceLimits {
    /// Memory limit in MiB (e.g. 2048 = 2 GiB).
    pub memory_mb: u64,
    /// Swap limit in MiB (0 disables swap, default 0 for predictable performance).
    #[serde(default)]
    pub swap_mb: u64,
    /// CPU limit in percent of a single core (100 = 1 vCPU, 200 = 2 vCPUs, 0 = unlimited).
    pub cpu_percent: u64,
    /// Optional CPU pinning (e.g. "0-1" or "0,2").
    #[serde(default)]
    pub cpu_pinning: Option<String>,
    /// Disk quota in MiB.
    pub disk_mb: u64,
    /// Maximum number of processes/threads (fork-bomb protection).
    #[serde(default = "default_pids_limit")]
    pub pids_limit: i64,
    /// Block I/O weight (10..=1000).
    #[serde(default = "default_io_weight")]
    pub io_weight: u16,
    /// Enforce read-only root filesystem (writable data stays mounted under `/home/container`).
    #[serde(default = "default_readonly_rootfs")]
    pub readonly_rootfs: bool,
}

fn default_pids_limit() -> i64 {
    512
}

fn default_io_weight() -> u16 {
    500
}

fn default_readonly_rootfs() -> bool {
    false
}

impl ResourceLimits {
    pub fn validate(&self) -> Result<(), String> {
        if self.memory_mb < 64 {
            return Err("memory_mb must be at least 64 MiB".into());
        }
        if self.disk_mb < 128 {
            return Err("disk_mb must be at least 128 MiB".into());
        }
        if self.pids_limit < 32 {
            return Err("pids_limit must be at least 32".into());
        }
        if !(10..=1000).contains(&self.io_weight) {
            return Err("io_weight must be between 10 and 1000".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortMapping {
    pub host_ip: String,
    pub host_port: u16,
    pub container_port: u16,
    #[serde(default = "default_protocol")]
    pub protocol: String,
}

fn default_protocol() -> String {
    "tcp".to_string()
}

/// Complete specification sent to `kestreld` to provision a container.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerSpec {
    pub id: Uuid,
    pub name: String,
    pub image: String,
    #[serde(default)]
    pub startup_command: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub limits: ResourceLimits,
    #[serde(default)]
    pub ports: Vec<PortMapping>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Server {
    pub id: Uuid,
    pub node_id: Uuid,
    pub name: String,
    pub image: String,
    pub startup_command: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub limits: ResourceLimits,
    pub ports: Vec<PortMapping>,
    pub state: ServerState,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateServerRequest {
    pub node_id: Uuid,
    pub name: String,
    pub image: String,
    #[serde(default)]
    pub startup_command: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub limits: ResourceLimits,
    #[serde(default)]
    pub ports: Vec<PortMapping>,
}
