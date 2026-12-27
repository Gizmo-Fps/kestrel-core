use axum::{
    body::Bytes,
    extract::{Extension, Path, Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use kestrel_shared::files::{
    CompressRequest, DecompressRequest, MkdirRequest, RenameFileRequest, SftpDetailsResponse,
    WriteFileRequest,
};
use serde::Deserialize;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    auth::{require_server_permission, AuthenticatedUser},
    db::NodeRecord,
    routes::api_error,
    state::PanelState,
};

pub fn router() -> Router<Arc<PanelState>> {
    Router::new()
        .route(
            "/api/servers/{id}/files",
            get(list_files).delete(delete_file),
        )
        .route(
            "/api/servers/{id}/files/content",
            get(read_file).put(write_file),
        )
        .route("/api/servers/{id}/files/mkdir", post(mkdir_file))
        .route("/api/servers/{id}/files/rename", post(rename_file))
        .route("/api/servers/{id}/files/compress", post(compress_files))
        .route("/api/servers/{id}/files/decompress", post(decompress_files))
        .route("/api/servers/{id}/files/download", get(download_file))
        .route("/api/servers/{id}/files/upload", post(upload_file))
        .route("/api/servers/{id}/sftp", get(sftp_details))
}

#[derive(Debug, Deserialize)]
struct PathQuery {
    #[serde(default)]
    path: String,
}

async fn resolve_server_node(
    state: &PanelState,
    server_id: Uuid,
) -> Result<NodeRecord, axum::response::Response> {
    let server = match state.db.get_server(server_id).await {
        Ok(Some(s)) => s,
        Ok(None) => return Err(api_error(StatusCode::NOT_FOUND, "server not found")),
        Err(err) => return Err(api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string())),
    };

    match state.db.get_node_with_secret(server.node_id).await {
        Ok(Some(rec)) => Ok(rec),
        Ok(None) => Err(api_error(StatusCode::NOT_FOUND, "target node not found")),
        Err(err) => Err(api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string())),
    }
}

async fn list_files(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "files.read").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    match state
        .node_client
        .list_files(&rec.node, &rec.secret, id, &q.path)
        .await
    {
        Ok(entries) => (StatusCode::OK, Json(entries)).into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn read_file(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "files.read").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    match state
        .node_client
        .read_file(&rec.node, &rec.secret, id, &q.path)
        .await
    {
        Ok(content) => (
            StatusCode::OK,
            Json(serde_json::json!({ "content": content })),
        )
            .into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn write_file(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Json(payload): Json<WriteFileRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "files.write").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    match state
        .node_client
        .write_file(&rec.node, &rec.secret, id, &payload)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn mkdir_file(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Json(payload): Json<MkdirRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "files.write").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    match state
        .node_client
        .mkdir_file(&rec.node, &rec.secret, id, &payload)
        .await
    {
        Ok(()) => StatusCode::CREATED.into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn rename_file(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Json(payload): Json<RenameFileRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "files.write").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    match state
        .node_client
        .rename_file(&rec.node, &rec.secret, id, &payload)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn delete_file(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "files.write").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    match state
        .node_client
        .delete_file(&rec.node, &rec.secret, id, &q.path)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn compress_files(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Json(payload): Json<CompressRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "files.write").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    match state
        .node_client
        .compress_files(&rec.node, &rec.secret, id, &payload)
        .await
    {
        Ok(archive) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "archive": archive })),
        )
            .into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn decompress_files(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Json(payload): Json<DecompressRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "files.write").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    match state
        .node_client
        .decompress_files(&rec.node, &rec.secret, id, &payload)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn sftp_details(
    State(state): State<Arc<PanelState>>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &auth_user, id, "files.read").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    let short_id = &id.to_string()[..8];
    let username = format!("{}.{}", auth_user.username, short_id);
    let port = 2022_u16;
    let sftp_url = format!("sftp://{}@{}:{}", username, rec.node.fqdn, port);

    (
        StatusCode::OK,
        Json(SftpDetailsResponse {
            host: rec.node.fqdn,
            port,
            username,
            sftp_url,
        }),
    )
        .into_response()
}

async fn download_file(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "files.read").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    match state
        .node_client
        .download_file(&rec.node, &rec.secret, id, &q.path)
        .await
    {
        Ok(bytes) => {
            let filename = q.path.rsplit('/').next().unwrap_or("file.bin").replace('"', "");
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "application/octet-stream".to_string()),
                    (
                        header::CONTENT_DISPOSITION,
                        format!("attachment; filename=\"{}\"", filename),
                    ),
                ],
                bytes,
            )
                .into_response()
        }
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn upload_file(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
    body: Bytes,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, id, "files.write").await {
        return resp;
    }
    let rec = match resolve_server_node(&state, id).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    match state
        .node_client
        .upload_file(&rec.node, &rec.secret, id, &q.path, body.to_vec())
        .await
    {
        Ok(()) => StatusCode::CREATED.into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}
