//! Refresh tokens in `kernel_sessions`.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orbiteus_core::new_id;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::error::AuthError;

/// Opaque refresh token + row ids.
pub struct NewSession {
    /// `kernel_sessions.id`.
    pub id: Uuid,
    /// Rotation family.
    pub family_id: Uuid,
    /// Cookie value (not stored).
    pub refresh_plain: String,
}

/// SHA-256 hex of a refresh token.
pub fn refresh_hash(plain: &str) -> String {
    let digest = Sha256::digest(plain.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn random_token() -> String {
    let mut bytes = [0u8; 32];
    rand::fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Insert a new family (login).
pub async fn create_session(
    pool: &PgPool,
    tenant_id: Uuid,
    user_id: Uuid,
    refresh_ttl_secs: u64,
    ip: Option<&str>,
    user_agent: Option<&str>,
) -> Result<NewSession, AuthError> {
    let id = new_id();
    let family_id = new_id();
    let refresh_plain = random_token();
    let hash = refresh_hash(&refresh_plain);
    let expires = OffsetDateTime::now_utc() + Duration::seconds(refresh_ttl_secs as i64);
    sqlx::query(
        r#"
        INSERT INTO kernel_sessions (
            id, family_id, tenant_id, user_id, refresh_hash, expires_at, ip, user_agent
        ) VALUES ($1,$2,$3,$4,$5,$6,$7::inet,$8)
        "#,
    )
    .bind(id)
    .bind(family_id)
    .bind(tenant_id)
    .bind(user_id)
    .bind(&hash)
    .bind(expires)
    .bind(ip)
    .bind(user_agent)
    .execute(pool)
    .await?;
    Ok(NewSession {
        id,
        family_id,
        refresh_plain,
    })
}

/// Revoke every row in the family (logout).
pub async fn revoke_family(pool: &PgPool, family_id: Uuid) -> Result<(), AuthError> {
    sqlx::query(
        "UPDATE kernel_sessions SET revoked_at = now() WHERE family_id = $1 AND revoked_at IS NULL",
    )
    .bind(family_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Family id for a live session row.
pub async fn family_of(pool: &PgPool, session_id: Uuid) -> Result<Option<Uuid>, AuthError> {
    let id: Option<Uuid> = sqlx::query_scalar(
        "SELECT family_id FROM kernel_sessions WHERE id = $1 AND revoked_at IS NULL",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await?;
    Ok(id)
}

/// 32 random bytes, base64url (CSRF cookie).
pub fn random_csrf() -> String {
    random_token()
}

/// Constant-time equality for CSRF strings.
pub fn constant_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes()
        .zip(b.bytes())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}
