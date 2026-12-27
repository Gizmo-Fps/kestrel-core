use axum::{
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use kestrel_shared::protocol::ApiErrorResponse;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct AuthRateLimiter {
    buckets: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
}

impl AuthRateLimiter {
    pub fn check(&self, key: &str, max_per_minute: usize) -> bool {
        let mut map = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let window = Duration::from_secs(60);
        let entry = map.entry(key.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < window);
        if entry.len() >= max_per_minute {
            return false;
        }
        entry.push(now);
        true
    }
}

pub async fn rate_limit_auth(
    axum::extract::State(limiter): axum::extract::State<AuthRateLimiter>,
    req: Request,
    next: Next,
) -> Response {
    let client_key = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(',').next().unwrap_or("local").trim().to_string())
        .unwrap_or_else(|| "local".to_string());

    if !limiter.check(&client_key, 20) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(ApiErrorResponse {
                error: "Too many authentication attempts. Please wait a minute.".to_string(),
            }),
        )
            .into_response();
    }

    next.run(req).await
}
