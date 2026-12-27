use anyhow::{anyhow, Result};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use kestrel_shared::protocol::ApiErrorResponse;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use totp_rs::{Algorithm as TotpAlgorithm, Secret, TOTP};
use uuid::Uuid;

use crate::state::PanelState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanelClaims {
    pub sub: Uuid,
    pub username: String,
    pub role: String,
    pub iat: usize,
    pub exp: usize,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct AuthenticatedUser {
    pub user_id: Uuid,
    pub username: String,
    pub role: String,
}

pub fn hash_password(password: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow!("password hashing failed: {}", e))?;
    Ok(hash.to_string())
}

pub fn verify_password(password: &str, password_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(password_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn issue_panel_jwt(
    jwt_secret: &str,
    user_id: Uuid,
    username: &str,
    role: &str,
) -> Result<String> {
    let now = Utc::now().timestamp();
    let claims = PanelClaims {
        sub: user_id,
        username: username.to_string(),
        role: role.to_string(),
        iat: now as usize,
        exp: (now + 60 * 60 * 24) as usize, // 24h
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(jwt_secret.as_bytes()),
    )
    .map_err(|e| anyhow!("failed to encode JWT: {}", e))
}

pub fn verify_panel_jwt(jwt_secret: &str, token: &str) -> Result<PanelClaims> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    decode::<PanelClaims>(
        token,
        &DecodingKey::from_secret(jwt_secret.as_bytes()),
        &validation,
    )
    .map(|d| d.claims)
    .map_err(|e| anyhow!("invalid token: {}", e))
}

pub fn generate_totp_secret(username: &str) -> Result<(String, String)> {
    let secret = Secret::generate_secret();
    let base32 = secret.to_encoded().to_string();
    let bytes = secret
        .to_bytes()
        .map_err(|e| anyhow!("failed to build TOTP secret bytes: {}", e))?;
    let totp = TOTP::new(
        TotpAlgorithm::SHA1,
        6,
        1,
        30,
        bytes,
        Some("Kestrel Core".to_string()),
        username.to_string(),
    )?;
    let url = totp.get_url();
    Ok((base32, url))
}

pub fn verify_totp_code(secret_base32: &str, username: &str, code: &str) -> bool {
    let Ok(bytes) = Secret::Encoded(secret_base32.to_string()).to_bytes() else {
        return false;
    };
    let Ok(totp) = TOTP::new(
        TotpAlgorithm::SHA1,
        6,
        1,
        30,
        bytes,
        Some("Kestrel Core".to_string()),
        username.to_string(),
    ) else {
        return false;
    };
    totp.check_current(code.trim()).unwrap_or(false)
}

pub async fn require_panel_auth(
    State(state): State<Arc<PanelState>>,
    mut req: Request,
    next: Next,
) -> Response {
    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());

    let Some(token) = auth_header.and_then(|h| h.strip_prefix("Bearer ")) else {
        return unauthorized("missing or invalid Authorization header");
    };

    // Support both Personal API Keys (`kc_...`) and standard Session JWTs
    if token.starts_with("kc_") {
        let key_hash = hex::encode(Sha256::digest(token.as_bytes()));
        match state.db.find_user_by_api_key_hash(&key_hash).await {
            Ok(Some(u)) => {
                req.extensions_mut().insert(AuthenticatedUser {
                    user_id: u.id,
                    username: u.username,
                    role: u.role,
                });
                return next.run(req).await;
            }
            _ => return unauthorized("invalid API key"),
        }
    }

    let Ok(claims) = verify_panel_jwt(&state.jwt_secret, token) else {
        return unauthorized("invalid or expired session token");
    };

    req.extensions_mut().insert(AuthenticatedUser {
        user_id: claims.sub,
        username: claims.username,
        role: claims.role,
    });

    next.run(req).await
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

/// Ensures the caller has global `admin` privileges.
pub fn require_admin(user: &AuthenticatedUser) -> Result<(), Response> {
    if user.role != "admin" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ApiErrorResponse {
                error: "admin privileges required".to_string(),
            }),
        )
            .into_response());
    }
    Ok(())
}

/// Ensures the caller is either `admin` OR an assigned subuser with `permission` on `server_id`.
pub async fn require_server_permission(
    state: &PanelState,
    user: &AuthenticatedUser,
    server_id: Uuid,
    permission: &str,
) -> Result<(), Response> {
    if user.role == "admin" {
        return Ok(());
    }
    match state
        .db
        .user_has_server_permission(user.user_id, server_id, permission)
        .await
    {
        Ok(true) => Ok(()),
        _ => Err((
            StatusCode::FORBIDDEN,
            Json(ApiErrorResponse {
                error: format!("missing required server permission: {}", permission),
            }),
        )
            .into_response()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2_password_roundtrip() {
        let hash = hash_password("SuperSecret123!").unwrap();
        assert!(verify_password("SuperSecret123!", &hash));
        assert!(!verify_password("WrongPassword", &hash));
    }

    #[test]
    fn totp_secret_and_verification() {
        let (secret, url) = generate_totp_secret("gizmo").unwrap();
        assert!(url.starts_with("otpauth://totp/"));
        let bytes = Secret::Encoded(secret.clone()).to_bytes().unwrap();
        let totp = TOTP::new(
            TotpAlgorithm::SHA1,
            6,
            1,
            30,
            bytes,
            Some("Kestrel Core".to_string()),
            "gizmo".to_string(),
        )
        .unwrap();
        let current = totp.generate_current().unwrap();
        assert!(verify_totp_code(&secret, "gizmo", &current));
        assert!(!verify_totp_code(&secret, "gizmo", "000000"));
    }
}
