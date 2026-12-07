//! T05: refresh rotation and reuse detection.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_store::migrate::{self, MigrationDirs};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn jwt() -> String {
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into()
}

fn secrets() -> String {
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into()
}

fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .or_else(|_| std::env::var("ORB_DATABASE_URL"))
        .expect("DATABASE_URL")
}

fn redis_url() -> String {
    std::env::var("ORB_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6380/0".into())
}

fn test_vars() -> Config {
    Config::from_map(std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), database_url()),
        ("ORB_REDIS_URL".into(), redis_url()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_ENV".into(), "test".into()),
        ("ORB_RATE_LIMIT_ENABLED".into(), "false".into()),
    ]))
    .expect("config")
}

async fn state_with() -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    migrate::run(&sqlx, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    AppState {
        cfg: Arc::new(test_vars()),
        db: orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        redis: connect_redis(&redis_url()).await.expect("redis"),
    }
}

async fn seed_user(pool: &PgPool, email: &str, password_hash: &str) -> Uuid {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("tenant");
    let uid = new_id();
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'Anna',$4)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(email)
    .bind(password_hash)
    .execute(pool)
    .await
    .expect("user");
    uid
}

fn cookie_header(set_cookies: &[String]) -> String {
    set_cookies
        .iter()
        .filter_map(|c| c.split(';').next())
        .collect::<Vec<_>>()
        .join("; ")
}

fn cookie_value(set_cookies: &[String], name: &str) -> String {
    for c in set_cookies {
        let part = c.split(';').next().unwrap_or("");
        if let Some(rest) = part.strip_prefix(&format!("{name}=")) {
            return rest.to_string();
        }
    }
    String::new()
}

fn replace_cookie(header: &str, name: &str, value: &str) -> String {
    let mut parts: Vec<String> = header
        .split("; ")
        .filter(|p| !p.starts_with(&format!("{name}=")))
        .map(str::to_string)
        .collect();
    parts.push(format!("{name}={value}"));
    parts.join("; ")
}

async fn json_post(
    app: axum::Router,
    uri: &str,
    body: serde_json::Value,
    cookie: &str,
    csrf: Option<&str>,
) -> (StatusCode, Vec<String>, serde_json::Value, axum::Router) {
    let mut b = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    if !cookie.is_empty() {
        b = b.header(header::COOKIE, cookie);
    }
    if let Some(t) = csrf {
        b = b.header("x-csrf-token", t);
    }
    let req = b
        .body(Body::from(serde_json::to_vec(&body).expect("body")))
        .expect("req");
    let res = app.clone().oneshot(req).await.expect("oneshot");
    let status = res.status();
    let cookies: Vec<String> = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("bytes");
    let json = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
    };
    (status, cookies, json, app)
}

async fn login(app: axum::Router, email: &str) -> (String, String, String, axum::Router) {
    let (status, cookies, json, app) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "correct-horse"}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    (
        cookie_header(&cookies),
        cookie_value(&cookies, "orb_csrf"),
        cookie_value(&cookies, "orb_rt"),
        app,
    )
}

#[tokio::test]
async fn refresh_rotates_and_old_token_kills_family() {
    let state = state_with().await;
    let hash = hash_sync("correct-horse").expect("hash");
    let email = format!("ref-{}@acme.test", new_id());
    let uid = seed_user(&state.sqlx, &email, &hash).await;
    let pool = state.sqlx.clone();
    let app = router(state);
    let (cookies, csrf, old_rt, app) = login(app, &email).await;

    let (status, new_set, json, app) = json_post(
        app,
        "/api/v2/auth/refresh",
        serde_json::json!({}),
        &cookies,
        Some(&csrf),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{json}");
    let new_rt = cookie_value(&new_set, "orb_rt");
    assert!(!new_rt.is_empty());
    assert_ne!(new_rt, old_rt);
    let new_at = cookie_value(&new_set, "orb_at");
    assert!(!new_at.is_empty());

    let family_before: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel_sessions WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(uid)
    .fetch_one(&pool)
    .await
    .expect("count");
    assert!(family_before >= 1);

    let reuse_cookies = replace_cookie(&cookies, "orb_rt", &old_rt);
    let (status, _, json, _) = json_post(
        app,
        "/api/v2/auth/refresh",
        serde_json::json!({}),
        &reuse_cookies,
        Some(&csrf),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{json}");
    assert_eq!(json["code"], "auth.unauthenticated");
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel_audit_log WHERE operation = 'auth.refresh_reuse' AND user_id = $1",
    )
    .bind(uid)
    .fetch_one(&pool)
    .await
    .expect("audit");
    assert_eq!(n, 1);
    let live: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel_sessions WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(uid)
    .fetch_one(&pool)
    .await
    .expect("revoked");
    assert_eq!(live, 0);
}

#[tokio::test]
async fn unknown_refresh_is_session_expired() {
    let state = state_with().await;
    let app = router(state);
    let (status, cookies, json, _) = json_post(
        app,
        "/api/v2/auth/refresh",
        serde_json::json!({}),
        "orb_rt=not-a-real-token; orb_csrf=abc",
        Some("abc"),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{json}");
    assert_eq!(json["code"], "auth.session_expired");
    assert!(cookies.iter().any(|c| c.starts_with("orb_rt=")));
}

#[tokio::test]
async fn refresh_without_csrf_is_403() {
    let state = state_with().await;
    let hash = hash_sync("correct-horse").expect("hash");
    let email = format!("csrf-ref-{}@acme.test", new_id());
    seed_user(&state.sqlx, &email, &hash).await;
    let app = router(state);
    let (cookies, _, _, app) = login(app, &email).await;
    let (status, _, json, _) = json_post(
        app,
        "/api/v2/auth/refresh",
        serde_json::json!({}),
        &cookies,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json["code"], "auth.csrf");
}
