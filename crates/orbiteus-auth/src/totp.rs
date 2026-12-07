//! TOTP (SHA1, 6 digits, 30 s, ±1 step) and recovery codes.

use orbiteus_core::Config;
use sqlx::PgPool;
use totp_rs::{Algorithm, Builder, Secret};
use uuid::Uuid;

use crate::crypto;
use crate::error::AuthError;
use crate::password::{VerifyOutcome, hash_sync, verify_sync};

/// Generate a new TOTP secret (base32) and otpauth URL.
pub fn new_secret(issuer: &str, email: &str) -> Result<(String, String), AuthError> {
    let mut raw = [0u8; 20];
    rand::fill(&mut raw);
    let secret = Secret::new_stack(raw);
    let encoded = secret.to_base32();
    let totp = totp_from_secret(secret, issuer, email)?;
    let url = totp
        .to_url()
        .map_err(|e| AuthError::Hasher(e.to_string()))?;
    Ok((encoded, url))
}

fn totp_from_secret(secret: Secret, issuer: &str, email: &str) -> Result<totp_rs::Totp, AuthError> {
    Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_step_duration(30)
        .with_secret(secret)
        .with_account_name(email)
        .with_issuer(Some(issuer))
        .build()
        .map_err(|e| AuthError::Hasher(e.to_string()))
}

fn totp_from_base32(b32: &str, issuer: &str, email: &str) -> Result<totp_rs::Totp, AuthError> {
    let secret = Secret::try_from_base32(b32).map_err(|e| AuthError::Hasher(format!("{e:?}")))?;
    totp_from_secret(secret, issuer, email)
}

/// Current TOTP digits (tests and confirm).
pub fn current_code(b32: &str, issuer: &str, email: &str) -> Result<String, AuthError> {
    Ok(totp_from_base32(b32, issuer, email)?
        .generate_current()
        .to_string())
}

/// Current code ±1 step.
pub fn verify_code(b32: &str, issuer: &str, email: &str, code: &str) -> Result<bool, AuthError> {
    let totp = totp_from_base32(b32, issuer, email)?;
    Ok(totp.check_current(code.trim()).is_some())
}

/// Encrypt a base32 secret for `totp_secret_enc`.
pub fn seal_secret(cfg: &Config, base32: &str) -> Result<Vec<u8>, AuthError> {
    crypto::encrypt(cfg, base32.as_bytes())
}

/// Decrypt stored secret.
pub fn open_secret(cfg: &Config, blob: &[u8]) -> Result<String, AuthError> {
    let plain = crypto::decrypt(cfg, blob)?;
    String::from_utf8(plain).map_err(|e| AuthError::Hasher(e.to_string()))
}

/// `xxxx-xxxx` recovery code (hex).
pub fn new_recovery_code() -> String {
    let mut b = [0u8; 4];
    rand::fill(&mut b);
    format!("{:02x}{:02x}-{:02x}{:02x}", b[0], b[1], b[2], b[3])
}

/// Ten recovery codes, hashed for storage.
pub fn generate_recovery_codes() -> Result<(Vec<String>, Vec<String>), AuthError> {
    let mut plain = Vec::with_capacity(10);
    let mut hashes = Vec::with_capacity(10);
    for _ in 0..10 {
        let p = new_recovery_code();
        hashes.push(hash_sync(&p)?);
        plain.push(p);
    }
    Ok((plain, hashes))
}

/// True if `code` is a valid TOTP or an unused recovery code (then mark used).
pub async fn consume_second_factor(
    pool: &PgPool,
    cfg: &Config,
    user_id: Uuid,
    email: &str,
    issuer: &str,
    code: &str,
) -> Result<bool, AuthError> {
    let code = code.trim();
    let blob: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT totp_secret_enc FROM kernel_users WHERE id = $1")
            .bind(user_id)
            .fetch_one(pool)
            .await?;
    if let Some(blob) = blob {
        let b32 = open_secret(cfg, &blob)?;
        if verify_code(&b32, issuer, email, code)? {
            return Ok(true);
        }
    }
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, code_hash FROM kernel_recovery_codes WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    for (id, hash) in rows {
        if verify_sync(code, &hash) == VerifyOutcome::Ok {
            sqlx::query(
                "UPDATE kernel_recovery_codes SET used_at = now() WHERE id = $1 AND used_at IS NULL",
            )
            .bind(id)
            .execute(pool)
            .await?;
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totp_round_trip_current() {
        let (b32, url) = new_secret("Acme Ops", "anna@acme.test").expect("secret");
        assert!(!b32.is_empty());
        assert!(url.starts_with("otpauth://totp/"));
        let code = current_code(&b32, "Acme Ops", "anna@acme.test").expect("code");
        assert!(verify_code(&b32, "Acme Ops", "anna@acme.test", &code).expect("ok"));
        assert!(!verify_code(&b32, "Acme Ops", "anna@acme.test", "000000").expect("bad"));
    }
}
