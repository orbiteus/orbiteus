//! Parse helpers for `ORB_*` values.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};
use secrecy::SecretString;

use crate::error::ConfigError;

pub(crate) enum SecretKind {
    Jwt,
    Aes,
}

pub(crate) fn decode_secret(
    raw: &str,
    name: &'static str,
    kind: SecretKind,
) -> Result<SecretString, ConfigError> {
    let bytes = decode_b64(raw).map_err(|reason| ConfigError::InvalidValue { name, reason })?;
    match kind {
        SecretKind::Jwt if bytes.len() < 32 => Err(ConfigError::JwtSecretLength {
            name,
            got: bytes.len(),
        }),
        SecretKind::Aes if bytes.len() != 32 => Err(ConfigError::SecretsKeyLength {
            name,
            got: bytes.len(),
        }),
        _ => Ok(SecretString::from(raw.trim().to_string())),
    }
}

fn decode_b64(raw: &str) -> Result<Vec<u8>, String> {
    let s = raw.trim();
    STANDARD
        .decode(s)
        .or_else(|_| URL_SAFE.decode(s))
        .map_err(|e| format!("invalid base64: {e}"))
}

pub(crate) fn parse_bool(name: &'static str, s: &str) -> Result<bool, ConfigError> {
    match s {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        other => Err(ConfigError::InvalidValue {
            name,
            reason: format!("expected true/false, got {other}"),
        }),
    }
}

pub(crate) fn parse_positive_u32(
    name: &'static str,
    raw: Option<&str>,
    default: u32,
) -> Result<u32, ConfigError> {
    let n = parse_u32(name, raw, default)?;
    if n == 0 {
        return Err(ConfigError::InvalidValue {
            name,
            reason: "must be ≥ 1".into(),
        });
    }
    Ok(n)
}

pub(crate) fn parse_u32(
    name: &'static str,
    raw: Option<&str>,
    default: u32,
) -> Result<u32, ConfigError> {
    match raw {
        None => Ok(default),
        Some(s) => s.parse().map_err(|_| ConfigError::InvalidValue {
            name,
            reason: format!("expected u32, got {s}"),
        }),
    }
}

pub(crate) fn parse_u64(
    name: &'static str,
    raw: Option<&str>,
    default: u64,
) -> Result<u64, ConfigError> {
    match raw {
        None => Ok(default),
        Some(s) => s.parse().map_err(|_| ConfigError::InvalidValue {
            name,
            reason: format!("expected u64, got {s}"),
        }),
    }
}

pub(crate) fn split_csv(raw: Option<String>) -> Vec<String> {
    raw.map(|s| {
        s.split(',')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect()
    })
    .unwrap_or_default()
}
