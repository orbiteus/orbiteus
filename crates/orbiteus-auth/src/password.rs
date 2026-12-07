//! argon2id hashing; bcrypt verify + rehash (D20).

use std::sync::OnceLock;

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use tokio::task::spawn_blocking;

use crate::error::AuthError;

/// Minimum password length (chapter 20).
pub const MIN_PASSWORD_LEN: usize = 12;

/// SSO-only accounts (chapter 20).
pub const SSO_HASH: &str = "!sso";

/// Hash with crate-default argon2id (blocking).
pub fn hash_sync(plain: &str) -> Result<String, AuthError> {
    Argon2::default()
        .hash_password(plain.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| AuthError::Hasher(e.to_string()))
}

/// Hash on the blocking pool (HTTP / CLI).
pub async fn hash_password(plain: String) -> Result<String, AuthError> {
    spawn_blocking(move || hash_sync(&plain)).await?
}

/// Result of verifying a stored hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyOutcome {
    /// Match; hash is already argon2id.
    Ok,
    /// Match; caller must write a new argon2id hash.
    OkRehash,
    /// No match (or SSO-only / unknown scheme).
    Invalid,
}

/// Verify `plain` against `stored` (blocking).
pub fn verify_sync(plain: &str, stored: &str) -> VerifyOutcome {
    if stored == SSO_HASH {
        let _ = verify_argon2(plain, dummy_hash());
        return VerifyOutcome::Invalid;
    }
    if stored.starts_with("$argon2") {
        if verify_argon2(plain, stored) {
            VerifyOutcome::Ok
        } else {
            VerifyOutcome::Invalid
        }
    } else if stored.starts_with("$2a$") || stored.starts_with("$2b$") || stored.starts_with("$2y$")
    {
        match bcrypt::verify(plain, stored) {
            Ok(true) => VerifyOutcome::OkRehash,
            _ => VerifyOutcome::Invalid,
        }
    } else {
        let _ = verify_argon2(plain, dummy_hash());
        VerifyOutcome::Invalid
    }
}

/// Verify on the blocking pool.
pub async fn verify_password(plain: String, stored: String) -> Result<VerifyOutcome, AuthError> {
    spawn_blocking(move || verify_sync(&plain, &stored))
        .await
        .map_err(AuthError::from)
}

/// Dummy argon2 verify so missing users take the same time as a real miss.
pub fn dummy_verify_sync(plain: &str) {
    let _ = verify_argon2(plain, dummy_hash());
}

/// Dummy verify on the blocking pool.
pub async fn dummy_verify(plain: String) -> Result<(), AuthError> {
    spawn_blocking(move || dummy_verify_sync(&plain)).await?;
    Ok(())
}

fn verify_argon2(plain: &str, stored: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored) else {
        return false;
    };
    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .is_ok()
}

fn dummy_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| hash_sync("orbiteus-timing-dummy").unwrap_or_else(|_| SSO_HASH.into()))
        .as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2_round_trip() {
        let h = hash_sync("correct-horse-battery").expect("hash");
        assert!(h.starts_with("$argon2id$"));
        assert_eq!(verify_sync("correct-horse-battery", &h), VerifyOutcome::Ok);
        assert_eq!(verify_sync("wrong-password-12", &h), VerifyOutcome::Invalid);
    }

    #[test]
    fn bcrypt_verifies_and_asks_rehash() {
        let h = bcrypt::hash("legacy-pass-12", 4).expect("bcrypt");
        assert!(h.starts_with("$2"));
        assert_eq!(verify_sync("legacy-pass-12", &h), VerifyOutcome::OkRehash);
        assert_eq!(verify_sync("nope-nope-nope", &h), VerifyOutcome::Invalid);
    }

    #[test]
    fn sso_hash_never_matches() {
        assert_eq!(
            verify_sync("anything-long", SSO_HASH),
            VerifyOutcome::Invalid
        );
    }
}
