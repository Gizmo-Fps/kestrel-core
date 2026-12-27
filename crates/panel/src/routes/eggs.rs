use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use chrono::Utc;
use kestrel_shared::egg::{CreateEggRequest, EggTemplate, PterodactylEggJson};
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    auth::{require_admin, AuthenticatedUser},
    routes::api_error,
    state::PanelState,
};

pub fn router() -> Router<Arc<PanelState>> {
    Router::new()
        .route("/api/eggs", get(list_eggs).post(create_egg))
        .route("/api/eggs/import", post(import_pterodactyl_egg))
        .route("/api/eggs/{id}", delete(delete_egg))
}

async fn list_eggs(State(state): State<Arc<PanelState>>) -> impl IntoResponse {
    match state.db.list_eggs().await {
        Ok(eggs) => (StatusCode::OK, Json(eggs)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn create_egg(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(payload): Json<CreateEggRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    if payload.name.trim().is_empty() || payload.docker_image.trim().is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "name and docker_image are required",
        );
    }

    let egg = EggTemplate {
        id: Uuid::new_v4(),
        name: payload.name,
        author: payload.author,
        description: payload.description,
        docker_image: payload.docker_image,
        startup_command: payload.startup_command,
        stop_command: payload.stop_command,
        variables: payload.variables,
        created_at: Utc::now(),
    };

    if let Err(err) = state.db.insert_egg(&egg).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    (StatusCode::CREATED, Json(egg)).into_response()
}

async fn import_pterodactyl_egg(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(payload): Json<PterodactylEggJson>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    let egg = match payload.into_template() {
        Ok(e) => e,
        Err(msg) => return api_error(StatusCode::BAD_REQUEST, msg),
    };

    if let Err(err) = state.db.insert_egg(&egg).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    (StatusCode::CREATED, Json(egg)).into_response()
}

async fn delete_egg(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    match state.db.delete_egg(id).await {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "template not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}
