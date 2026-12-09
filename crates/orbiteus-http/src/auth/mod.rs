//! HTTP auth: login, me, logout, password, CSRF, rate limit.

pub(crate) mod cookies;
mod csrf;
pub(crate) mod extract;
pub(crate) mod handlers;
pub(crate) mod login;
pub(crate) mod meta;
pub(crate) mod pat_cache;
pub(crate) mod ratelimit;
pub(crate) mod refresh;
pub(crate) mod tokens;
pub(crate) mod totp;

pub use csrf::csrf_middleware;
