use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get},
    Json, Router,
};
use chrono::Utc;
use kestrel_shared::{
    auth::generate_secret_hex,
    node::{CreateNodeRequest, Node, NodeEnrollmentResponse, NodeStatus},
};
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    auth::{require_admin, AuthenticatedUser},
    routes::api_error,
    state::PanelState,
};

pub fn router() -> Router<Arc<PanelState>> {
    Router::new()
        .route("/api/nodes", get(list_nodes).post(create_node))
        .route("/api/nodes/{id}", delete(delete_node))
        .route("/api/nodes/{id}/system", get(check_node_system))
}

async fn list_nodes(State(state): State<Arc<PanelState>>) -> impl IntoResponse {
    match state.db.list_nodes().await {
        Ok(nodes) => (StatusCode::OK, Json(nodes)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn create_node(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(payload): Json<CreateNodeRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    if payload.name.trim().is_empty() || payload.fqdn.trim().is_empty() {
        return api_error(StatusCode::BAD_REQUEST, "name and fqdn are required");
    }

    let node = Node {
        id: Uuid::new_v4(),
        name: payload.name,
        fqdn: payload.fqdn,
        scheme: payload.scheme,
        daemon_port: payload.daemon_port,
        memory_mb: payload.memory_mb,
        disk_mb: payload.disk_mb,
        status: NodeStatus::Offline,
        last_seen_at: None,
        created_at: Utc::now(),
    };

    let secret = generate_secret_hex();
    if let Err(err) = state.db.insert_node(&node, &secret).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    let sample_daemon_config = format!(
        "node_id = \"{}\"\nsecret = \"{}\"\nbind = \"0.0.0.0:{}\"\ndata_dir = \"./data/volumes\"\ndocker_network = \"kestrel_net\"\n",
        node.id, secret, node.daemon_port
    );

    (
        StatusCode::CREATED,
        Json(NodeEnrollmentResponse {
            node,
            daemon_secret: secret,
            sample_daemon_config,
        }),
    )
        .into_response()
}

async fn check_node_system(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    let record = match state.db.get_node_with_secret(id).await {
        Ok(Some(r)) => r,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "node not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    match state
        .node_client
        .get_system_info(&record.node, &record.secret)
        .await
    {
        Ok(sys) => {
            let new_status = if sys.system.docker_connected {
                NodeStatus::Online
            } else {
                NodeStatus::Degraded
            };
            let _ = state.db.update_node_status(id, new_status).await;
            (StatusCode::OK, Json(sys)).into_response()
        }
        Err(err) => {
            let _ = state.db.update_node_status(id, NodeStatus::Offline).await;
            api_error(
                StatusCode::BAD_GATEWAY,
                format!("node unreachable: {}", err),
            )
        }
    }
}

async fn delete_node(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    match state.db.delete_node(id).await {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "node not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::CONFLICT, err.to_string()),
    }
}
