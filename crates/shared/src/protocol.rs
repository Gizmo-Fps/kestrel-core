use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::node::NodeSystemInfo;
use crate::server::{PowerAction, ServerSpec, ServerState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonHealthResponse {
    pub ok: bool,
    pub node_id: Uuid,
    pub version: String,
    pub docker_connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonSystemResponse {
    pub node_id: Uuid,
    pub system: NodeSystemInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonServerCreateRequest {
    pub spec: ServerSpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonPowerRequest {
    pub action: PowerAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonServerStatusResponse {
    pub server_id: Uuid,
    pub state: ServerState,
    pub container_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsoleTokenResponse {
    pub token: String,
    pub ws_url: String,
    pub expires_in_secs: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiErrorResponse {
    pub error: String,
}

/// Real-time resource telemetry for a single server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStats {
    pub cpu_percent: f64,
    pub memory_bytes: u64,
    pub memory_limit_bytes: u64,
    pub network_rx_bytes: u64,
    pub network_tx_bytes: u64,
    pub disk_bytes: u64,
    pub uptime_secs: u64,
    pub state: ServerState,
}

/// Messages sent from the browser client to `kestreld` over WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsClientMessage {
    SendCommand { command: String },
    Power { action: PowerAction },
    Ping,
}

/// Messages pushed from `kestreld` to the browser client over WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsServerMessage {
    ConsoleOutput { lines: Vec<String> },
    Stats(ServerStats),
    StateChange { state: ServerState },
    Error { message: String },
    Pong,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPublic {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub role: String,
    pub totp_enabled: bool,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProfileRequest {
    pub username: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminUpdateEmailRequest {
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupStatusResponse {
    pub needs_setup: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub totp_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResponse {
    pub token: String,
    pub user: UserPublic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TotpSetupResponse {
    pub secret_base32: String,
    pub otpauth_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TotpCodeRequest {
    pub code: String,
}
