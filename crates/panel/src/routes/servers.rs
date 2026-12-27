use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use chrono::Utc;
use kestrel_shared::{
    auth::{issue_daemon_jwt, DaemonClientClaims},
    protocol::{ConsoleTokenResponse, DaemonPowerRequest},
    server::{CreateServerRequest, Server, ServerSpec, ServerState},
};
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    auth::{require_admin, require_server_permission, AuthenticatedUser},
    routes::api_error,
    state::PanelState,
};

pub fn router() -> Router<Arc<PanelState>> {
    Router::new()
        .route("/api/servers", get(list_servers).post(create_server))
        .route("/api/servers/{id}", delete(delete_server))
        .route("/api/servers/{id}/power", post(power_server))
        .route(
            "/api/servers/{id}/console-token",
            post(issue_console_token),
        )
}

async fn list_servers(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
) -> impl IntoResponse {
    let result = if user.role == "admin" {
        state.db.list_servers().await
    } else {
        state.db.list_servers_for_user(user.user_id).await
    };
    match result {
        Ok(servers) => (StatusCode::OK, Json(servers)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn create_server(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(payload): Json<CreateServerRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    if let Err(msg) = payload.limits.validate() {
        return api_error(StatusCode::BAD_REQUEST, msg);
    }

    let node_rec = match state.db.get_node_with_secret(payload.node_id).await {
        Ok(Some(r)) => r,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "target node not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let server_id = Uuid::new_v4();
    let spec = ServerSpec {
        id: server_id,
        name: payload.name.clone(),
        image: payload.image.clone(),
        startup_command: payload.startup_command.clone(),
        env: payload.env.clone(),
        limits: payload.limits.clone(),
        ports: payload.ports.clone(),
    };

    if let Err(err) = state
        .node_client
        .create_server(&node_rec.node, &node_rec.secret, spec)
        .await
    {
        return api_error(
            StatusCode::BAD_GATEWAY,
            format!("failed to provision server on node: {}", err),
        );
    }

    let server = Server {
        id: server_id,
        node_id: payload.node_id,
        name: payload.name,
        image: payload.image,
        startup_command: payload.startup_command,
        env: payload.env,
        limits: payload.limits,
        ports: payload.ports,
        state: ServerState::Offline,
        created_at: Utc::now(),
    };

    if let Err(err) = state.db.insert_server(&server).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    (StatusCode::CREATED, Json(server)).into_response()
}

async fn power_server(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Json(payload): Json<DaemonPowerRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "power.control").await {
        return resp;
    }
    let server = match state.db.get_server(id).await {
        Ok(Some(s)) => s,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "server not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let node_rec = match state.db.get_node_with_secret(server.node_id).await {
        Ok(Some(r)) => r,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "node not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    match state
        .node_client
        .power_action(&node_rec.node, &node_rec.secret, id, payload.action)
        .await
    {
        Ok(status) => {
            let _ = state.db.update_server_state(id, status.state).await;
            (StatusCode::OK, Json(status)).into_response()
        }
        Err(err) => api_error(
            StatusCode::BAD_GATEWAY,
            format!("daemon power action failed: {}", err),
        ),
    }
}

async fn delete_server(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    let server = match state.db.get_server(id).await {
        Ok(Some(s)) => s,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "server not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    if let Ok(Some(node_rec)) = state.db.get_node_with_secret(server.node_id).await {
        let _ = state
            .node_client
            .delete_server(&node_rec.node, &node_rec.secret, id)
            .await;
    }

    match state.db.delete_server(id).await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn issue_console_token(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "console.read").await {
        return resp;
    }
    let server = match state.db.get_server(id).await {
        Ok(Some(s)) => s,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "server not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let node_rec = match state.db.get_node_with_secret(server.node_id).await {
        Ok(Some(r)) => r,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "node not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let ttl = 300;
    let claims = DaemonClientClaims::new(
        "admin",
        server.id,
        node_rec.node.id,
        vec![
            "console.read".into(),
            "console.write".into(),
            "power.control".into(),
        ],
        ttl,
    );

    let token = match issue_daemon_jwt(&node_rec.secret, &claims) {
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
        Json(ConsoleTokenResponse {
            token,
            ws_url,
            expires_in_secs: ttl,
        }),
    )
        .into_response()
}
