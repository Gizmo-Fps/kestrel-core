pub mod nodes;
pub mod servers;

use axum::{http::StatusCode, response::IntoResponse, routing::get, Json, Router};
use kestrel_shared::protocol::ApiErrorResponse;
use serde_json::json;
use std::sync::Arc;

use crate::state::PanelState;

pub fn build_router(state: Arc<PanelState>) -> Router {
    Router::new()
        .route("/health", get(health))
        .merge(nodes::router())
        .merge(servers::router())
        .with_state(state)
}

async fn health() -> impl IntoResponse {
    Json(json!({
        "ok": true,
        "service": "kestrel-panel",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

pub fn api_error(status: StatusCode, msg: impl Into<String>) -> axum::response::Response {
    (status, Json(ApiErrorResponse { error: msg.into() })).into_response()
}
