use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{Duration, Utc};
use kestrel_shared::{
    auth::{generate_secret_hex, issue_daemon_jwt, DaemonClientClaims},
    files::WriteFileRequest,
    node::NodeStatus,
    server::{PowerAction, ServerState},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    auth::{require_server_permission, AuthenticatedUser},
    db::GuestLinkRecord,
    routes::api_error,
    state::PanelState,
};

pub fn public_router() -> Router<Arc<PanelState>> {
    Router::new()
        .route("/api/public/status", get(public_status))
        .route("/api/public/guest/{token}", get(resolve_guest_link))
}

pub fn protected_router() -> Router<Arc<PanelState>> {
    Router::new()
        // Guest Links (temporary read-only sharing without account)
        .route(
            "/api/servers/{id}/guest-links",
            get(list_guest_links).post(create_guest_link),
        )
        .route(
            "/api/servers/{id}/guest-links/{link_id}",
            delete(delete_guest_link),
        )
        // Kestrel Doctor (crash diagnosis & 1-click auto-fix)
        .route("/api/servers/{id}/doctor/analyze", post(doctor_analyze))
        .route("/api/servers/{id}/doctor/fix", post(doctor_apply_fix))
        // Zero-Waste Auto-Sleep & Wake-on-Join settings
        .route(
            "/api/servers/{id}/autosleep",
            get(get_autosleep).put(save_autosleep),
        )
}

// =========================================================================
// Public Community Status Page (/api/public/status)
// =========================================================================

async fn public_status(State(state): State<Arc<PanelState>>) -> impl IntoResponse {
    let nodes = state.db.list_nodes().await.unwrap_or_default();
    let servers = state.db.list_servers().await.unwrap_or_default();

    let public_nodes: Vec<serde_json::Value> = nodes
        .iter()
        .map(|n| {
            serde_json::json!({
                "id": n.id,
                "name": n.name,
                "status": n.status,
                "last_seen_at": n.last_seen_at
            })
        })
        .collect();

    let public_servers: Vec<serde_json::Value> = servers
        .iter()
        .map(|s| {
            let node_name = nodes
                .iter()
                .find(|n| n.id == s.node_id)
                .map(|n| n.name.clone())
                .unwrap_or_else(|| "Node".into());
            serde_json::json!({
                "id": s.id,
                "name": s.name,
                "node_name": node_name,
                "state": s.state,
                "memory_mb": s.limits.memory_mb,
                "cpu_percent": s.limits.cpu_percent
            })
        })
        .collect();

    let nodes_online = nodes
        .iter()
        .filter(|n| n.status == NodeStatus::Online)
        .count();
    let servers_online = servers
        .iter()
        .filter(|s| s.state == ServerState::Running)
        .count();

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "brand": "Kestrel Core",
            "nodes_total": nodes.len(),
            "nodes_online": nodes_online,
            "servers_total": servers.len(),
            "servers_online": servers_online,
            "nodes": public_nodes,
            "servers": public_servers,
            "updated_at": Utc::now()
        })),
    )
}

// =========================================================================
// Guest Links (Share read-only console temporarily without account)
// =========================================================================

#[derive(Debug, Deserialize)]
struct CreateGuestLinkRequest {
    #[serde(default = "default_guest_label")]
    label: String,
    #[serde(default = "default_guest_minutes")]
    minutes: i64,
}

fn default_guest_label() -> String {
    "Lien invité".to_string()
}

fn default_guest_minutes() -> i64 {
    30
}

async fn list_guest_links(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(server_id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, server_id, "subusers.manage").await {
        return resp;
    }
    match state.db.list_guest_links(server_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn create_guest_link(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<CreateGuestLinkRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, server_id, "subusers.manage").await {
        return resp;
    }
    let mins = payload.minutes.clamp(5, 1440);
    let now = Utc::now();
    let link = GuestLinkRecord {
        id: Uuid::new_v4(),
        server_id,
        token: format!("kg_{}", &generate_secret_hex()[..32]),
        label: payload.label,
        created_by: user.username.clone(),
        expires_at: now + Duration::minutes(mins),
        created_at: now,
    };

    if let Err(err) = state.db.insert_guest_link(&link).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    let _ = state
        .db
        .insert_audit_log(
            &user.username,
            "guest_link.create",
            &server_id.to_string(),
            &format!("Valid for {} min", mins),
        )
        .await;

    (StatusCode::CREATED, Json(link)).into_response()
}

async fn delete_guest_link(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((server_id, link_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, server_id, "subusers.manage").await {
        return resp;
    }
    match state.db.delete_guest_link(server_id, link_id).await {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "guest link not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn resolve_guest_link(
    State(state): State<Arc<PanelState>>,
    Path(token): Path<String>,
) -> impl IntoResponse {
    let link = match state.db.get_guest_link_by_token(&token).await {
        Ok(Some(l)) => l,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "invalid guest link"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    if Utc::now() > link.expires_at {
        return api_error(StatusCode::GONE, "guest link has expired");
    }

    let server = match state.db.get_server(link.server_id).await {
        Ok(Some(s)) => s,
        _ => return api_error(StatusCode::NOT_FOUND, "server not found"),
    };
    let node_rec = match state.db.get_node_with_secret(server.node_id).await {
        Ok(Some(n)) => n,
        _ => return api_error(StatusCode::NOT_FOUND, "node not found"),
    };

    let ttl = (link.expires_at - Utc::now()).num_seconds().clamp(30, 3600);
    let claims = DaemonClientClaims::new(
        format!("guest:{}", link.label),
        server.id,
        node_rec.node.id,
        vec!["console.read".into()],
        ttl,
    );
    let ws_token = match issue_daemon_jwt(&node_rec.secret, &claims) {
        Ok(t) => t,
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let ws_scheme = if node_rec.node.scheme == "https" {
        "wss"
    } else {
        "ws"
    };
    let ws_url = format!(
        "{}://{}:{}/api/servers/{}/ws",
        ws_scheme, node_rec.node.fqdn, node_rec.node.daemon_port, server.id
    );

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "label": link.label,
            "expires_at": link.expires_at,
            "server": {
                "id": server.id,
                "name": server.name,
                "image": server.image,
                "state": server.state
            },
            "console": {
                "token": ws_token,
                "ws_url": ws_url
            }
        })),
    )
        .into_response()
}

// =========================================================================
// Kestrel Doctor — Intelligent Crash Diagnosis & 1-Click Auto-Fix
// =========================================================================

#[derive(Debug, Deserialize)]
struct DoctorAnalyzeRequest {
    log_sample: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DoctorFinding {
    code: String,
    title: String,
    explanation: String,
    fix_action: Option<String>,
    fix_label: Option<String>,
}

pub fn analyze_crash_log(log: &str) -> Vec<DoctorFinding> {
    let lower = log.to_lowercase();
    let mut findings = Vec::new();

    if lower.contains("eula") && (lower.contains("agree") || lower.contains("eula.txt")) {
        findings.push(DoctorFinding {
            code: "MINECRAFT_EULA".into(),
            title: "EULA Minecraft non acceptée".into(),
            explanation: "Le serveur s'est arrêté car le fichier eula.txt ne contient pas eula=true.".into(),
            fix_action: Some("accept_eula".into()),
            fix_label: Some("Accepter l'EULA et redémarrer".into()),
        });
    }

    if lower.contains("outofmemoryerror") || lower.contains("killed") || lower.contains("exit code 137") {
        findings.push(DoctorFinding {
            code: "OOM_MEMORY".into(),
            title: "Saturation mémoire RAM (Out Of Memory)".into(),
            explanation: "Le processus a dépassé la limite RAM allouée au conteneur et a été stoppé par cgroups.".into(),
            fix_action: Some("restart".into()),
            fix_label: Some("Redémarrer proprement".into()),
        });
    }

    if lower.contains("bindexception") || lower.contains("address already in use") || lower.contains("failed to bind to port") {
        findings.push(DoctorFinding {
            code: "PORT_CONFLICT".into(),
            title: "Conflit de port réseau".into(),
            explanation: "Un autre service utilise déjà ce port sur le nœud. Vérifiez l'onglet Réseau ou redémarrez l'instance.".into(),
            fix_action: Some("restart".into()),
            fix_label: Some("Forcer un redémarrage".into()),
        });
    }

    if lower.contains("unsupportedclassversionerror") || lower.contains("compiled by a more recent version of the java") {
        findings.push(DoctorFinding {
            code: "JAVA_VERSION_MISMATCH".into(),
            title: "Version Java incompatible".into(),
            explanation: "Un plugin ou le serveur exige une version Java plus récente (ex: Java 21). Changez l'image Docker dans le modèle.".into(),
            fix_action: None,
            fix_label: None,
        });
    }

    if lower.contains("permission denied") || lower.contains("eacces") {
        findings.push(DoctorFinding {
            code: "PERMISSION_DENIED".into(),
            title: "Droits d'accès insuffisants dans le volume".into(),
            explanation: "Un fichier ou script n'est pas lisible/exécutable par l'utilisateur isolé (UID 1000).".into(),
            fix_action: None,
            fix_label: None,
        });
    }

    findings
}

async fn doctor_analyze(
    Path(_server_id): Path<Uuid>,
    Json(payload): Json<DoctorAnalyzeRequest>,
) -> impl IntoResponse {
    let findings = analyze_crash_log(&payload.log_sample);
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "healthy": findings.is_empty(),
            "findings": findings
        })),
    )
}

#[derive(Debug, Deserialize)]
struct DoctorFixRequest {
    action: String,
}

async fn doctor_apply_fix(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<DoctorFixRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, server_id, "power.control").await {
        return resp;
    }
    let server = match state.db.get_server(server_id).await {
        Ok(Some(s)) => s,
        _ => return api_error(StatusCode::NOT_FOUND, "server not found"),
    };
    let node_rec = match state.db.get_node_with_secret(server.node_id).await {
        Ok(Some(n)) => n,
        _ => return api_error(StatusCode::NOT_FOUND, "node not found"),
    };

    match payload.action.as_str() {
        "accept_eula" => {
            let req = WriteFileRequest {
                path: "eula.txt".into(),
                content: "eula=true\n".into(),
            };
            if let Err(err) = state
                .node_client
                .write_file(&node_rec.node, &node_rec.secret, server_id, &req)
                .await
            {
                return api_error(StatusCode::BAD_GATEWAY, err.to_string());
            }
            let _ = state
                .node_client
                .power_action(&node_rec.node, &node_rec.secret, server_id, PowerAction::Restart)
                .await;
        }
        "restart" => {
            if let Err(err) = state
                .node_client
                .power_action(&node_rec.node, &node_rec.secret, server_id, PowerAction::Restart)
                .await
            {
                return api_error(StatusCode::BAD_GATEWAY, err.to_string());
            }
        }
        _ => return api_error(StatusCode::BAD_REQUEST, "unknown doctor fix action"),
    }

    let _ = state
        .db
        .insert_audit_log(&user.username, "doctor.fix", &server.name, &payload.action)
        .await;

    (
        StatusCode::OK,
        Json(serde_json::json!({ "fixed": true, "action": payload.action })),
    )
        .into_response()
}

// =========================================================================
// Zero-Waste Auto-Sleep & Wake-on-Join Settings
// =========================================================================

async fn get_autosleep(
    State(state): State<Arc<PanelState>>,
    Path(server_id): Path<Uuid>,
) -> impl IntoResponse {
    let key = format!("autosleep:{}", server_id);
    let val = state
        .db
        .get_setting(&key)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| {
            serde_json::json!({
                "enabled": false,
                "idle_minutes": 15,
                "wake_on_join": true
            })
        });
    (StatusCode::OK, Json(val))
}

async fn save_autosleep(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<serde_json::Value>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, server_id, "power.control").await {
        return resp;
    }
    let key = format!("autosleep:{}", server_id);
    if let Err(err) = state.db.set_setting(&key, &payload).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }
    (StatusCode::OK, Json(payload)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doctor_detects_eula_and_oom() {
        let findings = analyze_crash_log(
            "[Server thread/INFO]: You need to agree to the EULA in order to run the server. Go to eula.txt\njava.lang.OutOfMemoryError: Java heap space",
        );
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].code, "MINECRAFT_EULA");
        assert_eq!(findings[1].code, "OOM_MEMORY");
    }
}
