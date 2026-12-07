//! AES-256-GCM for secrets at rest (`ORB_SECRETS_KEY`).

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};
use orbiteus_core::Config;
use secrecy::ExposeSecret;

use crate::error::AuthError;

const NONCE_LEN: usize = 12;

fn decode_key(raw: &str) -> Result<[u8; 32], AuthError> {
    let bytes = STANDARD
        .decode(raw.trim())
        .or_else(|_| URL_SAFE.decode(raw.trim()))
        .map_err(|e| AuthError::Hasher(format!("secrets key: {e}")))?;
    bytes
        .try_into()
        .map_err(|_| AuthError::Hasher("secrets key must be 32 bytes".into()))
}

fn nonce_from(bytes: &[u8]) -> Result<Nonce<aes_gcm::aes::cipher::consts::U12>, AuthError> {
    let arr: [u8; NONCE_LEN] = bytes
        .try_into()
        .map_err(|_| AuthError::Hasher("nonce".into()))?;
    Ok(Nonce::from(arr))
}

/// Encrypt `plain`; output is nonce || ciphertext.
pub fn encrypt(cfg: &Config, plain: &[u8]) -> Result<Vec<u8>, AuthError> {
    let key = decode_key(cfg.secrets_key.expose_secret())?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| AuthError::Hasher(e.to_string()))?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::fill(&mut nonce_bytes);
    let nonce = Nonce::from(nonce_bytes);
    let mut out = nonce_bytes.to_vec();
    let ct = cipher
        .encrypt(&nonce, plain)
        .map_err(|e| AuthError::Hasher(e.to_string()))?;
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypt with current key, then previous.
pub fn decrypt(cfg: &Config, blob: &[u8]) -> Result<Vec<u8>, AuthError> {
    if blob.len() < NONCE_LEN + 1 {
        return Err(AuthError::Hasher("ciphertext too short".into()));
    }
    let current = cfg.secrets_key.expose_secret().to_string();
    let mut keys = vec![current];
    if let Some(prev) = &cfg.secrets_key_previous {
        keys.push(prev.expose_secret().to_string());
    }
    let mut last = AuthError::Hasher("decrypt failed".into());
    for raw in keys {
        match try_decrypt(&raw, blob) {
            Ok(p) => return Ok(p),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn try_decrypt(raw_key: &str, blob: &[u8]) -> Result<Vec<u8>, AuthError> {
    let key = decode_key(raw_key)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| AuthError::Hasher(e.to_string()))?;
    let nonce = nonce_from(&blob[..NONCE_LEN])?;
    cipher
        .decrypt(&nonce, &blob[NONCE_LEN..])
        .map_err(|e| AuthError::Hasher(e.to_string()))
}
