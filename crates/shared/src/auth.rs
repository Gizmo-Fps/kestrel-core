use chrono::Utc;
use hmac::{Hmac, Mac};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use thiserror::Error;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

/// Header names for Panel <-> Daemon signed requests.
pub const HEADER_NODE_ID: &str = "x-kestrel-node-id";
pub const HEADER_TIMESTAMP: &str = "x-kestrel-timestamp";
pub const HEADER_SIGNATURE: &str = "x-kestrel-signature";

/// Maximum allowed clock skew / replay window in seconds.
pub const MAX_TIMESTAMP_DRIFT_SECS: i64 = 30;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("missing or malformed authentication header")]
    MalformedHeader,
    #[error("request timestamp expired or outside allowed drift")]
    ExpiredTimestamp,
    #[error("invalid HMAC signature")]
    InvalidSignature,
    #[error("invalid JWT token: {0}")]
    InvalidJwt(String),
}

/// Generates a cryptographically secure 32-byte hex secret (64 hex chars).
pub fn generate_secret_hex() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Computes an HMAC-SHA256 signature over `timestamp\nmethod\npath\nbody`.
pub fn sign_request(
    secret: &str,
    timestamp: i64,
    method: &str,
    path: &str,
    body: &[u8],
) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .expect("HMAC accepts keys of any length");

    mac.update(timestamp.to_string().as_bytes());
    mac.update(b"\n");
    mac.update(method.to_uppercase().as_bytes());
    mac.update(b"\n");
    mac.update(path.as_bytes());
    mac.update(b"\n");
    mac.update(body);

    hex::encode(mac.finalize().into_bytes())
}

/// Verifies an HMAC-SHA256 request signature in constant time and enforces the replay window.
pub fn verify_request(
    secret: &str,
    timestamp: i64,
    method: &str,
    path: &str,
    body: &[u8],
    provided_signature_hex: &str,
) -> Result<(), AuthError> {
    let now = Utc::now().timestamp();
    if (now - timestamp).abs() > MAX_TIMESTAMP_DRIFT_SECS {
        return Err(AuthError::ExpiredTimestamp);
    }

    let expected_hex = sign_request(secret, timestamp, method, path, body);
    let expected_bytes = hex::decode(expected_hex).map_err(|_| AuthError::InvalidSignature)?;
    let provided_bytes =
        hex::decode(provided_signature_hex).map_err(|_| AuthError::InvalidSignature)?;

    if expected_bytes.len() != provided_bytes.len() {
        return Err(AuthError::InvalidSignature);
    }

    if bool::from(expected_bytes.ct_eq(&provided_bytes)) {
        Ok(())
    } else {
        Err(AuthError::InvalidSignature)
    }
}

/// Short-lived JWT issued by the Panel so a browser client can connect directly to a Daemon.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonClientClaims {
    /// Subject (user ID or "admin").
    pub sub: String,
    /// Target server UUID.
    pub server_id: Uuid,
    /// Target node UUID.
    pub node_id: Uuid,
    /// Scoped permissions (e.g. `console.read`, `console.write`, `power.control`).
    pub permissions: Vec<String>,
    /// Issued-at Unix timestamp.
    pub iat: usize,
    /// Expiration Unix timestamp.
    pub exp: usize,
}

impl DaemonClientClaims {
    pub fn new(
        subject: impl Into<String>,
        server_id: Uuid,
        node_id: Uuid,
        permissions: Vec<String>,
        ttl_secs: i64,
    ) -> Self {
        let now = Utc::now().timestamp();
        Self {
            sub: subject.into(),
            server_id,
            node_id,
            permissions,
            iat: now as usize,
            exp: (now + ttl_secs) as usize,
        }
    }
}

pub fn issue_daemon_jwt(secret: &str, claims: &DaemonClientClaims) -> Result<String, AuthError> {
    encode(
        &Header::new(Algorithm::HS256),
        claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AuthError::InvalidJwt(e.to_string()))
}

pub fn verify_daemon_jwt(secret: &str, token: &str) -> Result<DaemonClientClaims, AuthError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    decode::<DaemonClientClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map(|data| data.claims)
    .map_err(|e| AuthError::InvalidJwt(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_roundtrip_and_tamper_detection() {
        let secret = generate_secret_hex();
        let ts = Utc::now().timestamp();
        let body = br#"{"action":"start"}"#;
        let sig = sign_request(&secret, ts, "POST", "/api/servers/1/power", body);

        assert!(verify_request(&secret, ts, "POST", "/api/servers/1/power", body, &sig).is_ok());
        assert!(verify_request(&secret, ts, "POST", "/api/servers/2/power", body, &sig).is_err());
        assert!(verify_request(&secret, ts, "POST", "/api/servers/1/power", b"{}", &sig).is_err());
        assert!(
            verify_request(&secret, ts - 120, "POST", "/api/servers/1/power", body, &sig).is_err()
        );
    }

    #[test]
    fn jwt_roundtrip() {
        let secret = generate_secret_hex();
        let claims = DaemonClientClaims::new(
            "user-1",
            Uuid::new_v4(),
            Uuid::new_v4(),
            vec!["console.read".into(), "power.control".into()],
            300,
        );
        let token = issue_daemon_jwt(&secret, &claims).unwrap();
        let decoded = verify_daemon_jwt(&secret, &token).unwrap();
        assert_eq!(decoded.server_id, claims.server_id);
        assert_eq!(decoded.permissions, claims.permissions);
    }
}
