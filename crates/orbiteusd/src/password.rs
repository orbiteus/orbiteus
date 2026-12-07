//! Password hashing for CLI (argon2id).

use anyhow::anyhow;

/// Hash a password for `kernel_users.password_hash`.
pub fn hash_password(plain: &str) -> anyhow::Result<String> {
    if plain.is_empty() {
        anyhow::bail!("password must be non-empty");
    }
    orbiteus_auth::hash_sync(plain).map_err(|e| anyhow!("{e}"))
}
