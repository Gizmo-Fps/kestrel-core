use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, StatusCode},
    middleware,
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use kestrel_shared::{
    admin::{DaemonBackupRequest, DaemonBackupResponse},
    files::{
        CompressRequest, DecompressRequest, MkdirRequest, RenameFileRequest, WriteFileRequest,
    },
    node::NodeSystemInfo,
    protocol::{
        ApiErrorResponse, DaemonHealthResponse, DaemonPowerRequest, DaemonServerCreateRequest,
        DaemonServerStatusResponse, DaemonSystemResponse,
    },
    server::ServerState,
};
use serde::Deserialize;
use std::sync::Arc;
use sysinfo::System;
use uuid::Uuid;

use crate::{auth::require_panel_hmac, backups, files, state::DaemonState, ws::server_ws_handler};

pub fn build_router(state: Arc<DaemonState>) -> Router {
    let protected = Router::new()
        .route("/api/system", get(get_system_info))
        .route("/api/servers", post(create_server))
        .route("/api/servers/{id}", get(get_server_status))
        .route("/api/servers/{id}", delete(delete_server))
        .route("/api/servers/{id}/power", post(power_server))
        .route("/api/servers/{id}/command", post(send_server_command))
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
        .route("/api/servers/{id}/files/fetch-url", post(fetch_url_to_file))
        .route("/api/servers/{id}/backups", post(create_backup_route))
        .route(
            "/api/servers/{id}/backups/{backup_id}/restore",
            post(restore_backup_route),
        )
        .route(
            "/api/servers/{id}/backups/{backup_id}",
            delete(delete_backup_route),
        )
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_panel_hmac,
        ));

    Router::new()
        .route("/health", get(health))
        .route("/api/servers/{id}/ws", get(server_ws_handler))
        .merge(protected)
        .with_state(state)
}

async fn health(State(state): State<Arc<DaemonState>>) -> Json<DaemonHealthResponse> {
    let (docker_connected, _) = state.docker.is_connected().await;
    Json(DaemonHealthResponse {
        ok: true,
        node_id: state.config.node_id,
        version: env!("CARGO_PKG_VERSION").to_string(),
        docker_connected,
    })
}

async fn get_system_info(State(state): State<Arc<DaemonState>>) -> Json<DaemonSystemResponse> {
    let mut sys = System::new_all();
    sys.refresh_memory();
    sys.refresh_cpu_all();

    let (docker_connected, docker_version) = state.docker.is_connected().await;

    let info = NodeSystemInfo {
        hostname: System::host_name().unwrap_or_else(|| "unknown".into()),
        os_name: System::long_os_version().unwrap_or_else(|| std::env::consts::OS.into()),
        kernel_version: System::kernel_version().unwrap_or_else(|| "unknown".into()),
        cpu_cores: sys.cpus().len(),
        total_memory_mb: sys.total_memory() / (1024 * 1024),
        used_memory_mb: sys.used_memory() / (1024 * 1024),
        docker_connected,
        docker_version,
        daemon_version: env!("CARGO_PKG_VERSION").to_string(),
    };

    Json(DaemonSystemResponse {
        node_id: state.config.node_id,
        system: info,
    })
}

async fn create_server(
    State(state): State<Arc<DaemonState>>,
    Json(payload): Json<DaemonServerCreateRequest>,
) -> impl IntoResponse {
    match state.docker.create_server(&payload.spec).await {
        Ok(container_id) => (
            StatusCode::CREATED,
            Json(DaemonServerStatusResponse {
                server_id: payload.spec.id,
                state: ServerState::Offline,
                container_id: Some(container_id),
            }),
        )
            .into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn get_server_status(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    match state.docker.inspect_state(id).await {
        Ok((server_state, container_id)) => (
            StatusCode::OK,
            Json(DaemonServerStatusResponse {
                server_id: id,
                state: server_state,
                container_id,
            }),
        )
            .into_response(),
        Err(err) => api_error(StatusCode::NOT_FOUND, err.to_string()),
    }
}

async fn power_server(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<DaemonPowerRequest>,
) -> impl IntoResponse {
    match state.docker.power_action(id, payload.action).await {
        Ok(new_state) => (
            StatusCode::OK,
            Json(DaemonServerStatusResponse {
                server_id: id,
                state: new_state,
                container_id: None,
            }),
        )
            .into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct CommandRequest {
    command: String,
}

async fn send_server_command(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<CommandRequest>,
) -> impl IntoResponse {
    let cmd = payload.command.trim();
    if cmd.is_empty() || cmd.len() > 1024 {
        return api_error(
            StatusCode::BAD_REQUEST,
            "command must be between 1 and 1024 chars".to_string(),
        );
    }
    match state.docker.send_command(id, cmd).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn delete_server(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    match state.docker.delete_server(id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

fn api_error(status: StatusCode, msg: String) -> axum::response::Response {
    (status, Json(ApiErrorResponse { error: msg })).into_response()
}

#[derive(Debug, Deserialize)]
struct PathQuery {
    #[serde(default)]
    path: String,
}

async fn list_files(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> impl IntoResponse {
    match files::list_directory(&state.config.data_dir, id, &q.path) {
        Ok(entries) => (StatusCode::OK, Json(entries)).into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn read_file(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> impl IntoResponse {
    match files::read_text_file(&state.config.data_dir, id, &q.path) {
        Ok(content) => (StatusCode::OK, Json(serde_json::json!({ "content": content }))).into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn write_file(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<WriteFileRequest>,
) -> impl IntoResponse {
    match files::write_text_file(&state.config.data_dir, id, &payload.path, &payload.content) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn mkdir_file(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<MkdirRequest>,
) -> impl IntoResponse {
    match files::create_directory(&state.config.data_dir, id, &payload.path) {
        Ok(()) => StatusCode::CREATED.into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn rename_file(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<RenameFileRequest>,
) -> impl IntoResponse {
    match files::rename_path(&state.config.data_dir, id, &payload.from, &payload.to) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn delete_file(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> impl IntoResponse {
    match files::delete_path(&state.config.data_dir, id, &q.path) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn compress_files(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<CompressRequest>,
) -> impl IntoResponse {
    match files::compress_tar_gz(
        &state.config.data_dir,
        id,
        &payload.root,
        &payload.files,
        payload.archive_name.as_deref(),
    ) {
        Ok(archive) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "archive": archive })),
        )
            .into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn decompress_files(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<DecompressRequest>,
) -> impl IntoResponse {
    match files::decompress_archive(
        &state.config.data_dir,
        id,
        &payload.file,
        payload.destination.as_deref(),
    ) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn create_backup_route(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<DaemonBackupRequest>,
) -> impl IntoResponse {
    match backups::create_backup(&state.config.data_dir, id, payload.backup_id) {
        Ok((size_bytes, sha256)) => (
            StatusCode::CREATED,
            Json(DaemonBackupResponse {
                backup_id: payload.backup_id,
                size_bytes,
                sha256,
            }),
        )
            .into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn restore_backup_route(
    State(state): State<Arc<DaemonState>>,
    Path((id, backup_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    match backups::restore_backup(&state.config.data_dir, id, backup_id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn delete_backup_route(
    State(state): State<Arc<DaemonState>>,
    Path((id, backup_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    match backups::delete_backup(&state.config.data_dir, id, backup_id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn download_file(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> impl IntoResponse {
    match files::read_binary_file(&state.config.data_dir, id, &q.path) {
        Ok((filename, bytes)) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "application/octet-stream".to_string()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{}\"", filename.replace('"', "")),
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn upload_file(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
    body: Bytes,
) -> impl IntoResponse {
    match files::write_binary_file(&state.config.data_dir, id, &q.path, &body) {
        Ok(()) => StatusCode::CREATED.into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct FetchUrlRequest {
    url: String,
    path: String,
}

async fn fetch_url_to_file(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<FetchUrlRequest>,
) -> impl IntoResponse {
    if let Err(msg) = kestrel_shared::security::validate_external_https_url(&payload.url) {
        return api_error(StatusCode::BAD_REQUEST, msg);
    }
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
    {
        Ok(c) => c,
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };
    let resp = match client.get(&payload.url).send().await {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            return api_error(
                StatusCode::BAD_GATEWAY,
                format!("remote download returned {}", r.status()),
            )
        }
        Err(err) => return api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    };
    let bytes = match resp.bytes().await {
        Ok(b) => b,
        Err(err) => return api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    };
    match files::write_binary_file(&state.config.data_dir, id, &payload.path, &bytes) {
        Ok(()) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "path": payload.path, "size_bytes": bytes.len() })),
        )
            .into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}
