use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use kestrel_shared::{
    security::validate_safe_slug,
    server::{Server, ServerSpec, ServerState},
};
use serde::Deserialize;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    auth::{require_admin, require_server_permission, AuthenticatedUser},
    routes::api_error,
    state::PanelState,
};

pub fn router() -> Router<Arc<PanelState>> {
    Router::new()
        // 1-Click Clone / Staging Server
        .route("/api/servers/{id}/clone", post(clone_server_staging))
        // Cloudflare DNS / SRV Automatic Subdomains
        .route(
            "/api/admin/cloudflare",
            get(get_cloudflare_config).put(save_cloudflare_config),
        )
        .route(
            "/api/servers/{id}/subdomain",
            get(get_subdomain).post(create_subdomain),
        )
        // Live Players Moderation & Console Command Dispatch
        .route("/api/servers/{id}/players/action", post(player_moderation))
}

// =========================================================================
// 1-Click Clone / Staging Server
// =========================================================================

#[derive(Debug, Deserialize)]
struct CloneServerRequest {
    #[serde(default)]
    name: Option<String>,
}

async fn clone_server_staging(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<CloneServerRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }

    let source = match state.db.get_server(server_id).await {
        Ok(Some(s)) => s,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "source server not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let node_rec = match state.db.get_node_with_secret(source.node_id).await {
        Ok(Some(r)) => r,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "target node not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let clone_id = Uuid::new_v4();
    let clone_name = payload
        .name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{} [Staging]", source.name));

    let spec = ServerSpec {
        id: clone_id,
        name: clone_name.clone(),
        image: source.image.clone(),
        startup_command: source.startup_command.clone(),
        env: source.env.clone(),
        limits: source.limits.clone(),
        ports: Vec::new(), // Avoid host port collision with production server
    };

    if let Err(err) = state
        .node_client
        .create_server(&node_rec.node, &node_rec.secret, spec)
        .await
    {
        return api_error(
            StatusCode::BAD_GATEWAY,
            format!("failed to provision staging clone on node: {}", err),
        );
    }

    let cloned = Server {
        id: clone_id,
        node_id: source.node_id,
        name: clone_name.clone(),
        image: source.image,
        startup_command: source.startup_command,
        env: source.env,
        limits: source.limits,
        ports: Vec::new(),
        state: ServerState::Offline,
        created_at: Utc::now(),
    };

    if let Err(err) = state.db.insert_server(&cloned).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    let _ = state
        .db
        .insert_audit_log(
            &user.username,
            "server.clone_staging",
            &clone_name,
            &format!("Cloned from {}", source.name),
        )
        .await;

    (StatusCode::CREATED, Json(cloned)).into_response()
}

// =========================================================================
// Cloudflare DNS / SRV Automatic Subdomains
// =========================================================================

async fn get_cloudflare_config(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    let val = state
        .db
        .get_setting("cloudflare_dns")
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| {
            serde_json::json!({
                "enabled": false,
                "zone_id": "",
                "base_domain": "",
                "api_token": ""
            })
        });
    (StatusCode::OK, Json(val)).into_response()
}

async fn save_cloudflare_config(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(payload): Json<serde_json::Value>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    if let Err(err) = state.db.set_setting("cloudflare_dns", &payload).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }
    let _ = state
        .db
        .insert_audit_log(
            &user.username,
            "cloudflare.config_update",
            "cloudflare_dns",
            "Updated Cloudflare SRV DNS settings",
        )
        .await;
    (StatusCode::OK, Json(payload)).into_response()
}

async fn get_subdomain(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(server_id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, server_id, "allocations.manage").await {
        return resp;
    }
    match state.db.get_server_subdomain(server_id).await {
        Ok(Some(v)) => (StatusCode::OK, Json(v)).into_response(),
        Ok(None) => (StatusCode::OK, Json(serde_json::json!(null))).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct CreateSubdomainRequest {
    subdomain: String,
    #[serde(default = "default_game_port")]
    port: u16,
}

fn default_game_port() -> u16 {
    25565
}

async fn create_subdomain(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<CreateSubdomainRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, server_id, "allocations.manage").await {
        return resp;
    }
    let sub = match validate_safe_slug(&payload.subdomain.to_lowercase()) {
        Ok(s) => s.to_string(),
        Err(msg) => return api_error(StatusCode::BAD_REQUEST, msg),
    };

    let server = match state.db.get_server(server_id).await {
        Ok(Some(s)) => s,
        _ => return api_error(StatusCode::NOT_FOUND, "server not found"),
    };
    let node_rec = match state.db.get_node_with_secret(server.node_id).await {
        Ok(Some(n)) => n,
        _ => return api_error(StatusCode::NOT_FOUND, "node not found"),
    };

    let cf = state.db.get_setting("cloudflare_dns").await.ok().flatten();
    let base_domain = cf
        .as_ref()
        .and_then(|v| v.get("base_domain"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("kestrel.local")
        .to_string();

    // If Cloudflare API is enabled & configured, create the SRV record live
    if let Some(ref cfg) = cf {
        let enabled = cfg.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
        let zone_id = cfg.get("zone_id").and_then(|v| v.as_str()).unwrap_or("");
        let token = cfg.get("api_token").and_then(|v| v.as_str()).unwrap_or("");
        if enabled && !zone_id.is_empty() && !token.is_empty() {
            let client = reqwest::Client::new();
            let url = format!(
                "https://api.cloudflare.com/client/v4/zones/{}/dns_records",
                zone_id
            );
            let srv_body = serde_json::json!({
                "type": "SRV",
                "name": format!("_minecraft._tcp.{}.{}", sub, base_domain),
                "data": {
                    "service": "_minecraft",
                    "proto": "_tcp",
                    "name": format!("{}.{}", sub, base_domain),
                    "priority": 0,
                    "weight": 5,
                    "port": payload.port,
                    "target": node_rec.node.fqdn
                }
            });
            let _ = client.post(&url).bearer_auth(token).json(&srv_body).send().await;
        }
    }

    match state
        .db
        .upsert_server_subdomain(server_id, &sub, &base_domain, &node_rec.node.fqdn, payload.port)
        .await
    {
        Ok(record) => {
            let _ = state
                .db
                .insert_audit_log(
                    &user.username,
                    "subdomain.create",
                    &server.name,
                    &format!("{}.{} -> :{}", sub, base_domain, payload.port),
                )
                .await;
            (StatusCode::CREATED, Json(record)).into_response()
        }
        Err(err) => api_error(StatusCode::CONFLICT, err.to_string()),
    }
}

// =========================================================================
// Live Players Moderation (Kick / Whitelist / Say via STDIN)
// =========================================================================

#[derive(Debug, Deserialize)]
struct PlayerActionRequest {
    /// `kick`, `ban`, `whitelist_add`, `whitelist_remove`, or `say`
    action: String,
    target: String,
    #[serde(default)]
    reason: Option<String>,
}

async fn player_moderation(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<PlayerActionRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, server_id, "console.write").await {
        return resp;
    }

    let target = payload.target.trim();
    if target.is_empty() || target.contains(['\n', '\r']) {
        return api_error(StatusCode::BAD_REQUEST, "invalid target value");
    }

    let cmd = match payload.action.as_str() {
        "kick" => {
            let reason = payload.reason.as_deref().unwrap_or("Expulsé via Kestrel Core");
            format!("kick {} {}", target, reason.replace(['\n', '\r'], " "))
        }
        "ban" => {
            let reason = payload.reason.as_deref().unwrap_or("Banni via Kestrel Core");
            format!("ban {} {}", target, reason.replace(['\n', '\r'], " "))
        }
        "whitelist_add" => format!("whitelist add {}", target),
        "whitelist_remove" => format!("whitelist remove {}", target),
        "say" => format!("say {}", target),
        _ => return api_error(StatusCode::BAD_REQUEST, "unsupported player action"),
    };

    let server = match state.db.get_server(server_id).await {
        Ok(Some(s)) => s,
        _ => return api_error(StatusCode::NOT_FOUND, "server not found"),
    };
    let node_rec = match state.db.get_node_with_secret(server.node_id).await {
        Ok(Some(n)) => n,
        _ => return api_error(StatusCode::NOT_FOUND, "node not found"),
    };

    match state
        .node_client
        .send_command(&node_rec.node, &node_rec.secret, server_id, &cmd)
        .await
    {
        Ok(()) => {
            let _ = state
                .db
                .insert_audit_log(&user.username, "player.action", &server.name, &cmd)
                .await;
            (
                StatusCode::OK,
                Json(serde_json::json!({ "dispatched": true, "command": cmd })),
            )
                .into_response()
        }
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}
