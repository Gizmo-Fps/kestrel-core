use axum::{
    extract::{Extension, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, patch, post},
    Json, Router,
};
use kestrel_shared::protocol::{
    ChangePasswordRequest, LoginRequest, LoginResponse, RegisterRequest, SetupStatusResponse,
    TotpCodeRequest, TotpSetupResponse, UpdateProfileRequest,
};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    auth::{
        generate_totp_secret, hash_password, issue_panel_jwt, verify_password, verify_totp_code,
        AuthenticatedUser,
    },
    routes::api_error,
    state::PanelState,
};

pub fn public_router() -> Router<Arc<PanelState>> {
    Router::new()
        .route("/api/auth/setup-status", get(setup_status))
        .route("/api/auth/register", post(register))
        .route("/api/auth/login", post(login))
}

pub fn protected_router() -> Router<Arc<PanelState>> {
    Router::new()
        .route("/api/auth/me", get(me))
        .route("/api/auth/profile", patch(update_profile))
        .route("/api/auth/password", patch(change_password))
        .route("/api/auth/2fa/setup", post(setup_2fa))
        .route("/api/auth/2fa/enable", post(enable_2fa))
        .route("/api/auth/2fa/disable", post(disable_2fa))
}

async fn setup_status(State(state): State<Arc<PanelState>>) -> impl IntoResponse {
    match state.db.count_users().await {
        Ok(cnt) => (
            StatusCode::OK,
            Json(SetupStatusResponse {
                needs_setup: cnt == 0,
            }),
        )
            .into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn register(
    State(state): State<Arc<PanelState>>,
    Json(payload): Json<RegisterRequest>,
) -> impl IntoResponse {
    let username = payload.username.trim();
    let email = payload.email.trim();

    if username.len() < 3 || payload.password.len() < 8 || !email.contains('@') {
        return api_error(
            StatusCode::BAD_REQUEST,
            "username (>=3 chars), valid email, and password (>=8 chars) are required",
        );
    }

    let user_count = match state.db.count_users().await {
        Ok(c) => c,
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let role = if user_count == 0 { "admin" } else { "user" };
    let password_hash = match hash_password(&payload.password) {
        Ok(h) => h,
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let user_id = Uuid::new_v4();
    if let Err(err) = state
        .db
        .insert_user(user_id, username, email, &password_hash, role)
        .await
    {
        return api_error(
            StatusCode::CONFLICT,
            format!("could not create user (username or email already exists): {}", err),
        );
    }

    let token = match issue_panel_jwt(&state.jwt_secret, user_id, username, role) {
        Ok(t) => t,
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let user = match state.db.get_user_by_id(user_id).await {
        Ok(Some(u)) => u.to_public(),
        _ => return api_error(StatusCode::INTERNAL_SERVER_ERROR, "user lookup failed"),
    };

    (StatusCode::CREATED, Json(LoginResponse { token, user })).into_response()
}

async fn login(
    State(state): State<Arc<PanelState>>,
    Json(payload): Json<LoginRequest>,
) -> impl IntoResponse {
    let user = match state.db.get_user_by_username(payload.username.trim()).await {
        Ok(Some(u)) => u,
        Ok(None) => return api_error(StatusCode::UNAUTHORIZED, "invalid credentials"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    if !verify_password(&payload.password, &user.password_hash) {
        return api_error(StatusCode::UNAUTHORIZED, "invalid credentials");
    }

    if user.totp_enabled {
        let Some(ref secret) = user.totp_secret else {
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, "2FA misconfigured");
        };
        let Some(ref code) = payload.totp_code else {
            return api_error(StatusCode::UNAUTHORIZED, "2FA_REQUIRED");
        };
        if !verify_totp_code(secret, &user.username, code) {
            return api_error(StatusCode::UNAUTHORIZED, "invalid 2FA code");
        }
    }

    let token = match issue_panel_jwt(&state.jwt_secret, user.id, &user.username, &user.role) {
        Ok(t) => t,
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    (
        StatusCode::OK,
        Json(LoginResponse {
            token,
            user: user.to_public(),
        }),
    )
        .into_response()
}

async fn me(
    State(state): State<Arc<PanelState>>,
    Extension(auth_user): Extension<AuthenticatedUser>,
) -> impl IntoResponse {
    match state.db.get_user_by_id(auth_user.user_id).await {
        Ok(Some(u)) => (StatusCode::OK, Json(u.to_public())).into_response(),
        Ok(None) => api_error(StatusCode::NOT_FOUND, "user not found"),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn update_profile(
    State(state): State<Arc<PanelState>>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    Json(payload): Json<UpdateProfileRequest>,
) -> impl IntoResponse {
    let clean_name = payload
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(name) = clean_name {
        if name.len() < 3 {
            return api_error(StatusCode::BAD_REQUEST, "username must be at least 3 chars");
        }
    }

    if let Some(ref avatar) = payload.avatar_url {
        if avatar.len() > 1_500_000 {
            return api_error(StatusCode::BAD_REQUEST, "avatar image is too large (max ~1 MB)");
        }
    }

    if let Err(err) = state
        .db
        .update_user_profile(auth_user.user_id, clean_name, payload.avatar_url.as_deref())
        .await
    {
        return api_error(
            StatusCode::CONFLICT,
            format!("could not update profile: {}", err),
        );
    }

    match state.db.get_user_by_id(auth_user.user_id).await {
        Ok(Some(u)) => (StatusCode::OK, Json(u.to_public())).into_response(),
        _ => api_error(StatusCode::INTERNAL_SERVER_ERROR, "user lookup failed"),
    }
}

async fn change_password(
    State(state): State<Arc<PanelState>>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    Json(payload): Json<ChangePasswordRequest>,
) -> impl IntoResponse {
    if payload.new_password.len() < 8 {
        return api_error(
            StatusCode::BAD_REQUEST,
            "new password must be at least 8 characters",
        );
    }

    let user = match state.db.get_user_by_id(auth_user.user_id).await {
        Ok(Some(u)) => u,
        _ => return api_error(StatusCode::NOT_FOUND, "user not found"),
    };

    if !verify_password(&payload.current_password, &user.password_hash) {
        return api_error(StatusCode::UNAUTHORIZED, "current password is incorrect");
    }

    let new_hash = match hash_password(&payload.new_password) {
        Ok(h) => h,
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    if let Err(err) = state.db.update_user_password(user.id, &new_hash).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    StatusCode::NO_CONTENT.into_response()
}

async fn setup_2fa(
    State(state): State<Arc<PanelState>>,
    Extension(auth_user): Extension<AuthenticatedUser>,
) -> impl IntoResponse {
    let (secret_base32, otpauth_url) = match generate_totp_secret(&auth_user.username) {
        Ok(pair) => pair,
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    if let Err(err) = state
        .db
        .set_totp_secret(auth_user.user_id, &secret_base32)
        .await
    {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    (
        StatusCode::OK,
        Json(TotpSetupResponse {
            secret_base32,
            otpauth_url,
        }),
    )
        .into_response()
}

async fn enable_2fa(
    State(state): State<Arc<PanelState>>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    Json(payload): Json<TotpCodeRequest>,
) -> impl IntoResponse {
    let user = match state.db.get_user_by_id(auth_user.user_id).await {
        Ok(Some(u)) => u,
        _ => return api_error(StatusCode::NOT_FOUND, "user not found"),
    };

    let Some(ref secret) = user.totp_secret else {
        return api_error(StatusCode::BAD_REQUEST, "run 2FA setup first");
    };

    if !verify_totp_code(secret, &user.username, &payload.code) {
        return api_error(StatusCode::BAD_REQUEST, "invalid 2FA code");
    }

    if let Err(err) = state.db.set_totp_enabled(user.id, true).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    (StatusCode::OK, Json(json!({ "totp_enabled": true }))).into_response()
}

async fn disable_2fa(
    State(state): State<Arc<PanelState>>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    Json(payload): Json<TotpCodeRequest>,
) -> impl IntoResponse {
    let user = match state.db.get_user_by_id(auth_user.user_id).await {
        Ok(Some(u)) => u,
        _ => return api_error(StatusCode::NOT_FOUND, "user not found"),
    };

    let Some(ref secret) = user.totp_secret else {
        return api_error(StatusCode::BAD_REQUEST, "2FA is not configured");
    };

    if !verify_totp_code(secret, &user.username, &payload.code) {
        return api_error(StatusCode::BAD_REQUEST, "invalid 2FA code");
    }

    if let Err(err) = state.db.set_totp_enabled(user.id, false).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    (StatusCode::OK, Json(json!({ "totp_enabled": false }))).into_response()
}
