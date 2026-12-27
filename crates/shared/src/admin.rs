use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::server::PowerAction;

/// Granular per-server RBAC permissions for sub-users.
pub const ALL_PERMISSIONS: &[&str] = &[
    "console.read",
    "console.write",
    "power.control",
    "files.read",
    "files.write",
    "backups.manage",
    "schedules.manage",
    "allocations.manage",
    "subusers.manage",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerSubuser {
    pub id: Uuid,
    pub server_id: Uuid,
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub permissions: Vec<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddSubuserRequest {
    pub username: String,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerBackup {
    pub id: Uuid,
    pub server_id: Uuid,
    pub name: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateBackupRequest {
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonBackupRequest {
    pub backup_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonBackupResponse {
    pub backup_id: Uuid,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScheduleAction {
    Power { action: PowerAction },
    Command { command: String },
    Backup { name: Option<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerSchedule {
    pub id: Uuid,
    pub server_id: Uuid,
    pub name: String,
    /// Interval in minutes (e.g. 60 = every hour, 1440 = daily).
    pub interval_minutes: u32,
    pub action: ScheduleAction,
    pub enabled: bool,
    pub last_run_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateScheduleRequest {
    pub name: String,
    pub interval_minutes: u32,
    pub action: ScheduleAction,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeAllocation {
    pub id: Uuid,
    pub node_id: Uuid,
    pub server_id: Option<Uuid>,
    pub ip: String,
    pub port: u16,
    pub is_primary: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAllocationsRequest {
    pub ip: String,
    pub start_port: u16,
    #[serde(default)]
    pub end_port: Option<u16>,
    #[serde(default)]
    pub notes: String,
}
