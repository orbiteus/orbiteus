//! HTTP auth: login, me, logout, password, CSRF, rate limit.

pub(crate) mod cookies;
mod csrf;
pub(crate) mod extract;
mod handlers;
mod login;
pub(crate) mod meta;
pub(crate) mod pat_cache;
pub(crate) mod ratelimit;
mod refresh;
mod tokens;
mod totp;

pub use csrf::csrf_middleware;
pub use handlers::{change_password, logout, me, patch_me};
pub use login::login;
pub use refresh::refresh;
pub use tokens::{create_token, list_tokens, revoke_token};
pub use totp::{confirm as totp_confirm, disable as totp_disable, enroll as totp_enroll};
