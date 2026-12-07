//! `orb_at` / `orb_rt` / `orb_csrf` cookies (chapter 20).

use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use cookie::time::Duration as CookieDuration;
use orbiteus_core::Config;

const AT: &str = "orb_at";
const RT: &str = "orb_rt";
const CSRF: &str = "orb_csrf";
const OIDC: &str = "orb_oidc";
const OIDC_PATH: &str = "/api/v2/auth/oidc";

/// Attach the three session cookies.
pub fn set_session(
    jar: CookieJar,
    cfg: &Config,
    access_jwt: &str,
    refresh_plain: &str,
    csrf: &str,
) -> CookieJar {
    let secure = cfg.cookie_secure;
    let at_age = CookieDuration::seconds(cfg.access_ttl_secs as i64);
    let rt_age = CookieDuration::seconds(cfg.refresh_ttl_secs as i64);
    jar.add(build(AT, access_jwt.to_string(), "/", true, at_age, secure))
        .add(build(
            RT,
            refresh_plain.to_string(),
            "/api/v2/auth",
            true,
            rt_age,
            secure,
        ))
        .add(build(CSRF, csrf.to_string(), "/", false, rt_age, secure))
}

/// Pending OIDC login (HttpOnly, 10 minutes).
pub fn set_oidc(jar: CookieJar, cfg: &Config, value: String) -> CookieJar {
    jar.add(build(
        OIDC,
        value,
        OIDC_PATH,
        true,
        CookieDuration::seconds(600),
        cfg.cookie_secure,
    ))
}

/// Expire the OIDC pending cookie.
pub fn clear_oidc(jar: CookieJar, cfg: &Config) -> CookieJar {
    jar.add(build(
        OIDC,
        String::new(),
        OIDC_PATH,
        true,
        CookieDuration::ZERO,
        cfg.cookie_secure,
    ))
}

/// Expire the three cookies.
pub fn clear_session(jar: CookieJar, cfg: &Config) -> CookieJar {
    let secure = cfg.cookie_secure;
    let zero = CookieDuration::ZERO;
    jar.add(build(AT, String::new(), "/", true, zero, secure))
        .add(build(RT, String::new(), "/api/v2/auth", true, zero, secure))
        .add(build(CSRF, String::new(), "/", false, zero, secure))
}

fn build(
    name: &'static str,
    value: String,
    path: &'static str,
    http_only: bool,
    max_age: CookieDuration,
    secure: bool,
) -> Cookie<'static> {
    Cookie::build((name, value))
        .path(path)
        .http_only(http_only)
        .same_site(SameSite::Lax)
        .max_age(max_age)
        .secure(secure)
        .build()
}
