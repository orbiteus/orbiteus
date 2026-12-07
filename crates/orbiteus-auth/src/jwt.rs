//! Access JWT HS256 (D21). Previous secret is verify-only.

use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use orbiteus_core::{Actor, Config};
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::AuthError;

/// JWT body from chapter 20.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessClaims {
    /// Issuer = `ORB_PUBLIC_URL`.
    pub iss: String,
    /// User id.
    pub sub: Uuid,
    /// Tenant id.
    pub tid: Uuid,
    /// Session id; null for non-session credentials later.
    pub sid: Option<Uuid>,
    /// `user` / `ai` / `system`.
    pub act: String,
    /// Issued at (unix).
    pub iat: i64,
    /// Expiry (unix).
    pub exp: i64,
    /// Unique id.
    pub jti: Uuid,
    /// OAuth client id (`cid`) when this JWT is an MCP access token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cid: Option<String>,
}

/// Sign an access token with the current `ORB_JWT_SECRET`.
pub fn encode_access(cfg: &Config, claims: &AccessClaims) -> Result<String, AuthError> {
    let key = EncodingKey::from_secret(cfg.jwt_secret.expose_secret().as_bytes())
        .map_err(|e| AuthError::Jwt(e.to_string()))?;
    jsonwebtoken::encode(&Header::new(Algorithm::HS256), claims, &key)
        .map_err(|e| AuthError::Jwt(e.to_string()))
}

/// Verify with current secret, then previous if set.
pub fn decode_access(cfg: &Config, token: &str) -> Result<AccessClaims, AuthError> {
    match decode_with(cfg, token, cfg.jwt_secret.expose_secret().as_bytes()) {
        Ok(c) => Ok(c),
        Err(first) => match &cfg.jwt_secret_previous {
            Some(prev) => decode_with(cfg, token, prev.expose_secret().as_bytes()),
            None => Err(first),
        },
    }
}

fn decode_with(cfg: &Config, token: &str, secret: &[u8]) -> Result<AccessClaims, AuthError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[cfg.public_url.as_str()]);
    validation.validate_aud = false;
    let key = DecodingKey::from_secret(secret).map_err(|e| AuthError::Jwt(e.to_string()))?;
    jsonwebtoken::decode::<AccessClaims>(token, &key, &validation)
        .map(|d| d.claims)
        .map_err(|e| AuthError::Jwt(e.to_string()))
}

/// `act` claim → [`Actor`].
pub fn actor_from_claim(act: &str) -> Actor {
    match act {
        "ai" => Actor::Ai,
        "system" => Actor::System,
        "portal" => Actor::Portal,
        _ => Actor::User,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbiteus_core::{Config, new_id};
    use std::collections::HashMap;

    fn cfg_with_secrets(current: &str, previous: Option<&str>) -> Config {
        let mut vars = HashMap::from([
            ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
            (
                "ORB_DATABASE_URL".into(),
                "postgres://orbiteus:orbiteus@127.0.0.1:5433/orbiteus_test".into(),
            ),
            ("ORB_REDIS_URL".into(), "redis://127.0.0.1:6380/0".into()),
            ("ORB_JWT_SECRET".into(), current.into()),
            (
                "ORB_SECRETS_KEY".into(),
                "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into(),
            ),
            ("ORB_APP_NAME".into(), "Acme Ops".into()),
            ("ORB_ENV".into(), "test".into()),
        ]);
        if let Some(p) = previous {
            vars.insert("ORB_JWT_SECRET_PREVIOUS".into(), p.into());
        }
        Config::from_map(vars).expect("cfg")
    }

    fn claims() -> AccessClaims {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        AccessClaims {
            iss: "http://localhost:8080".into(),
            sub: new_id(),
            tid: new_id(),
            sid: Some(new_id()),
            act: "user".into(),
            iat: now,
            exp: now + 900,
            jti: new_id(),
            cid: None,
        }
    }

    const CUR: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    const PREV: &str = "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";

    #[test]
    fn previous_secret_verifies_until_removed() {
        let signing = cfg_with_secrets(PREV, None);
        let token = encode_access(&signing, &claims()).expect("encode");
        let with_prev = cfg_with_secrets(CUR, Some(PREV));
        decode_access(&with_prev, &token).expect("previous accepted");
        let current_only = cfg_with_secrets(CUR, None);
        decode_access(&current_only, &token).expect_err("previous gone");
        let current_token = encode_access(&current_only, &claims()).expect("cur");
        decode_access(&current_only, &current_token).expect("current");
    }
}
