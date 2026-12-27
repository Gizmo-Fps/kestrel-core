use axum::{
    extract::Request,
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use kestrel_shared::protocol::ApiErrorResponse;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_TRACKED_KEYS: usize = 2048;

#[derive(Clone, Default)]
pub struct AuthRateLimiter {
    buckets: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
}

impl AuthRateLimiter {
    pub fn check(&self, key: &str, max_per_minute: usize) -> bool {
        let mut map = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let window = Duration::from_secs(60);

        // Prevent unbounded memory growth under header-spoofing floods
        if map.len() >= MAX_TRACKED_KEYS {
            map.retain(|_, times| {
                times.retain(|t| now.duration_since(*t) < window);
                !times.is_empty()
            });
            if map.len() >= MAX_TRACKED_KEYS {
                map.clear();
            }
        }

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
        .get("x-real-ip")
        .or_else(|| req.headers().get("x-forwarded-for"))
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

/// Adds standard HTTP security headers to every Panel response.
pub async fn security_headers(req: Request, next: Next) -> Response {
    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limiter_blocks_after_threshold() {
        let limiter = AuthRateLimiter::default();
        for _ in 0..5 {
            assert!(limiter.check("1.2.3.4", 5));
        }
        assert!(!limiter.check("1.2.3.4", 5));
        assert!(limiter.check("5.6.7.8", 5));
    }
}
