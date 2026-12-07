//! Passwords, JWT, sessions. HTTP glue lives in `orbiteus-http`.

#![forbid(unsafe_code)]

pub mod crypto;
pub mod error;
pub mod jwt;
pub mod password;
pub mod session;
pub mod totp;

pub use error::AuthError;
pub use jwt::{AccessClaims, decode_access, encode_access};
pub use password::{
    MIN_PASSWORD_LEN, VerifyOutcome, dummy_verify, hash_password, hash_sync, verify_password,
    verify_sync,
};
pub use session::{
    NewSession, RotateResult, constant_eq, create_session, family_of, random_csrf, refresh_hash,
    revoke_family, rotate_refresh,
};
