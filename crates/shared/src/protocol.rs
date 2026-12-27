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
