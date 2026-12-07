//! argon2id password hashes.

use anyhow::anyhow;
use argon2::Argon2;
use argon2::password_hash::PasswordHasher;

/// Hash a password for `kernel_users.password_hash`.
pub fn hash_password(plain: &str) -> anyhow::Result<String> {
    if plain.is_empty() {
        anyhow::bail!("password must be non-empty");
    }
    Argon2::default()
        .hash_password(plain.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| anyhow!("argon2: {e}"))
}
