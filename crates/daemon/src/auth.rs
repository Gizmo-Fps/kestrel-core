use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use kestrel_shared::{
    auth::{verify_request, HEADER_NODE_ID, HEADER_SIGNATURE, HEADER_TIMESTAMP},
    protocol::ApiErrorResponse,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::state::DaemonState;

/// Maximum signed request body size (100 MiB) to allow binary uploads while preventing DoS.
const MAX_SIGNED_BODY_BYTES: usize = 100 * 1024 * 1024;

pub async fn require_panel_hmac(
    State(state): State<Arc<DaemonState>>,
    req: Request,
    next: Next,
) -> Response {
    let (parts, body) = req.into_parts();

    let node_id_header = parts
        .headers
        .get(HEADER_NODE_ID)
        .and_then(|v| v.to_str().ok());
    let timestamp_header = parts
        .headers
        .get(HEADER_TIMESTAMP)
        .and_then(|v| v.to_str().ok());
    let signature_header = parts
        .headers
        .get(HEADER_SIGNATURE)
        .and_then(|v| v.to_str().ok());

    let (Some(node_id_str), Some(ts_str), Some(sig_hex)) =
        (node_id_header, timestamp_header, signature_header)
    else {
        return unauthorized("missing authentication headers");
    };

    let Ok(provided_node_id) = Uuid::parse_str(node_id_str) else {
        return unauthorized("invalid node id header");
    };

    if provided_node_id != state.config.node_id {
        return unauthorized("node id mismatch");
    }

    let Ok(timestamp) = ts_str.parse::<i64>() else {
        return unauthorized("invalid timestamp header");
    };

    let Ok(body_bytes) = to_bytes(body, MAX_SIGNED_BODY_BYTES).await else {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(ApiErrorResponse {
                error: "request body too large".to_string(),
            }),
        )
            .into_response();
    };

    let path = parts
        .uri
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or_else(|| parts.uri.path());

    if let Err(err) = verify_request(
        &state.config.secret,
        timestamp,
        parts.method.as_str(),
        path,
        &body_bytes,
        sig_hex,
    ) {
        return unauthorized(&err.to_string());
    }

    let rebuilt = Request::from_parts(parts, Body::from(body_bytes));
    next.run(rebuilt).await
}

fn unauthorized(msg: &str) -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(ApiErrorResponse {
            error: msg.to_string(),
        }),
    )
        .into_response()
}
