use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use chrono::Utc;
use kestrel_shared::admin::{
    AddSubuserRequest, CreateAllocationsRequest, CreateBackupRequest, CreateScheduleRequest,
    NodeAllocation, ServerBackup, ServerSchedule, ALL_PERMISSIONS,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::{routes::api_error, scheduler::execute_schedule, state::PanelState};

pub fn router() -> Router<Arc<PanelState>> {
    Router::new()
        // Subusers (RBAC)
        .route(
            "/api/servers/{id}/subusers",
            get(list_subusers).post(add_subuser),
        )
        .route(
            "/api/servers/{id}/subusers/{subuser_id}",
            delete(delete_subuser),
        )
        // Backups
        .route(
            "/api/servers/{id}/backups",
            get(list_backups).post(create_backup),
        )
        .route(
            "/api/servers/{id}/backups/{backup_id}/restore",
            post(restore_backup),
        )
        .route(
            "/api/servers/{id}/backups/{backup_id}",
            delete(delete_backup),
        )
        // Schedules
        .route(
            "/api/servers/{id}/schedules",
            get(list_schedules).post(create_schedule),
        )
        .route(
            "/api/servers/{id}/schedules/{schedule_id}/run",
            post(run_schedule_now),
        )
        .route(
            "/api/servers/{id}/schedules/{schedule_id}",
            delete(delete_schedule),
        )
        // Network Allocations
        .route(
            "/api/nodes/{id}/allocations",
            get(list_node_allocations).post(create_node_allocations),
        )
        .route(
            "/api/nodes/{id}/allocations/{alloc_id}",
            delete(delete_node_allocation),
        )
        .route("/api/servers/{id}/allocations", get(list_server_allocations))
        .route(
            "/api/servers/{id}/allocations/{alloc_id}/assign",
            post(assign_server_allocation),
        )
        .route(
            "/api/servers/{id}/allocations/{alloc_id}/unassign",
            post(unassign_server_allocation),
        )
}

// ---- Subusers ----

async fn list_subusers(
    State(state): State<Arc<PanelState>>,
    Path(server_id): Path<Uuid>,
) -> impl IntoResponse {
    match state.db.list_subusers(server_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn add_subuser(
    State(state): State<Arc<PanelState>>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<AddSubuserRequest>,
) -> impl IntoResponse {
    let user = match state.db.get_user_by_username(payload.username.trim()).await {
        Ok(Some(u)) => u,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "user not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let valid_perms: Vec<String> = payload
        .permissions
        .into_iter()
        .filter(|p| ALL_PERMISSIONS.contains(&p.as_str()))
        .collect();

    let id = Uuid::new_v4();
    if let Err(err) = state
        .db
        .insert_subuser(id, server_id, user.id, &valid_perms)
        .await
    {
        return api_error(
            StatusCode::CONFLICT,
            format!("user already assigned to this server: {}", err),
        );
    }

    match state.db.list_subusers(server_id).await {
        Ok(list) => (StatusCode::CREATED, Json(list)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn delete_subuser(
    State(state): State<Arc<PanelState>>,
    Path((server_id, subuser_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    match state.db.delete_subuser(server_id, subuser_id).await {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "subuser not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

// ---- Backups ----

async fn list_backups(
    State(state): State<Arc<PanelState>>,
    Path(server_id): Path<Uuid>,
) -> impl IntoResponse {
    match state.db.list_backups(server_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn create_backup(
    State(state): State<Arc<PanelState>>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<CreateBackupRequest>,
) -> impl IntoResponse {
    let server = match state.db.get_server(server_id).await {
        Ok(Some(s)) => s,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "server not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };
    let node_rec = match state.db.get_node_with_secret(server.node_id).await {
        Ok(Some(r)) => r,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "node not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let backup_id = Uuid::new_v4();
    let daemon_resp = match state
        .node_client
        .create_backup(&node_rec.node, &node_rec.secret, server_id, backup_id)
        .await
    {
        Ok(r) => r,
        Err(err) => return api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    };

    let backup = ServerBackup {
        id: backup_id,
        server_id,
        name: payload
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Backup-{}", Utc::now().format("%Y%m%d-%H%M"))),
        size_bytes: daemon_resp.size_bytes,
        sha256: daemon_resp.sha256,
        created_at: Utc::now(),
    };

    if let Err(err) = state.db.insert_backup(&backup).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    (StatusCode::CREATED, Json(backup)).into_response()
}

async fn restore_backup(
    State(state): State<Arc<PanelState>>,
    Path((server_id, backup_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    let server = match state.db.get_server(server_id).await {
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
        .restore_backup(&node_rec.node, &node_rec.secret, server_id, backup_id)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn delete_backup(
    State(state): State<Arc<PanelState>>,
    Path((server_id, backup_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    if let Ok(Some(server)) = state.db.get_server(server_id).await {
        if let Ok(Some(node_rec)) = state.db.get_node_with_secret(server.node_id).await {
            let _ = state
                .node_client
                .delete_backup(&node_rec.node, &node_rec.secret, server_id, backup_id)
                .await;
        }
    }

    match state.db.delete_backup(server_id, backup_id).await {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "backup not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

// ---- Schedules ----

async fn list_schedules(
    State(state): State<Arc<PanelState>>,
    Path(server_id): Path<Uuid>,
) -> impl IntoResponse {
    match state.db.list_schedules(server_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn create_schedule(
    State(state): State<Arc<PanelState>>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<CreateScheduleRequest>,
) -> impl IntoResponse {
    if payload.name.trim().is_empty() || payload.interval_minutes == 0 {
        return api_error(
            StatusCode::BAD_REQUEST,
            "name and interval_minutes (>0) are required",
        );
    }

    let sched = ServerSchedule {
        id: Uuid::new_v4(),
        server_id,
        name: payload.name,
        interval_minutes: payload.interval_minutes,
        action: payload.action,
        enabled: payload.enabled,
        last_run_at: None,
        created_at: Utc::now(),
    };

    if let Err(err) = state.db.insert_schedule(&sched).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    (StatusCode::CREATED, Json(sched)).into_response()
}

async fn run_schedule_now(
    State(state): State<Arc<PanelState>>,
    Path((_server_id, schedule_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    let sched = match state.db.get_schedule(schedule_id).await {
        Ok(Some(s)) => s,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "schedule not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    match execute_schedule(&state, &sched).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn delete_schedule(
    State(state): State<Arc<PanelState>>,
    Path((server_id, schedule_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    match state.db.delete_schedule(server_id, schedule_id).await {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "schedule not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

// ---- Network Allocations ----

async fn list_node_allocations(
    State(state): State<Arc<PanelState>>,
    Path(node_id): Path<Uuid>,
) -> impl IntoResponse {
    match state.db.list_node_allocations(node_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn create_node_allocations(
    State(state): State<Arc<PanelState>>,
    Path(node_id): Path<Uuid>,
    Json(payload): Json<CreateAllocationsRequest>,
) -> impl IntoResponse {
    let end = payload.end_port.unwrap_or(payload.start_port);
    if end < payload.start_port || (end - payload.start_port) > 500 {
        return api_error(
            StatusCode::BAD_REQUEST,
            "invalid port range (max 500 ports per batch)",
        );
    }

    for port in payload.start_port..=end {
        let alloc = NodeAllocation {
            id: Uuid::new_v4(),
            node_id,
            server_id: None,
            ip: payload.ip.clone(),
            port,
            is_primary: false,
            notes: payload.notes.clone(),
        };
        if let Err(err) = state.db.insert_allocation(&alloc).await {
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
        }
    }

    match state.db.list_node_allocations(node_id).await {
        Ok(list) => (StatusCode::CREATED, Json(list)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn delete_node_allocation(
    State(state): State<Arc<PanelState>>,
    Path((node_id, alloc_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    match state.db.delete_allocation(node_id, alloc_id).await {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "allocation not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn list_server_allocations(
    State(state): State<Arc<PanelState>>,
    Path(server_id): Path<Uuid>,
) -> impl IntoResponse {
    match state.db.list_server_allocations(server_id).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn assign_server_allocation(
    State(state): State<Arc<PanelState>>,
    Path((server_id, alloc_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    match state.db.assign_allocation(alloc_id, server_id).await {
        Ok(0) => api_error(StatusCode::CONFLICT, "allocation unavailable or not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn unassign_server_allocation(
    State(state): State<Arc<PanelState>>,
    Path((server_id, alloc_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    match state.db.unassign_allocation(alloc_id, server_id).await {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "allocation not assigned to server"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}
