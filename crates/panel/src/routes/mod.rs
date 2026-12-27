pub mod admin;
pub mod auth;
pub mod ecosystem;
pub mod eggs;
pub mod files;
pub mod nodes;
pub mod servers;

use axum::{http::StatusCode, middleware, response::IntoResponse, routing::get, Json, Router};
use kestrel_shared::protocol::ApiErrorResponse;
use serde_json::json;
use std::sync::Arc;

use crate::{
    auth::require_panel_auth,
    ratelimit::{rate_limit_auth, AuthRateLimiter},
    state::PanelState,
};

pub fn build_router(state: Arc<PanelState>) -> Router {
    let limiter = AuthRateLimiter::default();
    let public_auth = auth::public_router().layer(middleware::from_fn_with_state(
        limiter,
        rate_limit_auth,
    ));

    let protected = Router::new()
        .merge(auth::protected_router())
        .merge(nodes::router())
        .merge(servers::router())
        .merge(eggs::router())
        .merge(files::router())
        .merge(admin::router())
        .merge(ecosystem::router())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_panel_auth,
        ));

    Router::new()
        .route("/health", get(health))
        .merge(public_auth)
        .merge(protected)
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
