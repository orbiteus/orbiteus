//! T06: TOTP second step and one-shot recovery codes.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_auth::totp::current_code;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_store::migrate::{self, MigrationDirs};
use sqlx::PgPool;
use tower::ServiceExt;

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

async fn seed_user(pool: &PgPool, email: &str) {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("tenant");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'Anna',$4)",
    )
    .bind(new_id())
    .bind(tenant)
    .bind(email)
    .bind(hash_sync("correct-horse").expect("hash"))
    .execute(pool)
    .await
    .expect("user");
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

async fn login_pw(app: axum::Router, email: &str) -> (String, String, axum::Router) {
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
        app,
    )
}

#[tokio::test]
async fn totp_login_requires_code_then_succeeds() {
    let state = state_with().await;
    let email = format!("totp-{}@acme.test", new_id());
    seed_user(&state.sqlx, &email).await;
    let app = router(state);
    let (cookies, csrf, app) = login_pw(app, &email).await;
    let (status, _, enroll, app) = json_post(
        app,
        "/api/v2/auth/totp/enroll",
        serde_json::json!({}),
        &cookies,
        Some(&csrf),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{enroll}");
    let secret = enroll["secret_base32"].as_str().expect("secret");
    assert!(
        enroll["otpauth_url"]
            .as_str()
            .unwrap_or("")
            .contains("otpauth://totp/")
    );
    let code = current_code(secret, "Acme Ops", &email).expect("code");
    let (status, _, confirm, app) = json_post(
        app,
        "/api/v2/auth/totp/confirm",
        serde_json::json!({"code": code}),
        &cookies,
        Some(&csrf),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{confirm}");
    let recovery = confirm["recovery_codes"].as_array().expect("codes");
    assert_eq!(recovery.len(), 10);

    let (status, set, json, app) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "correct-horse"}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["requires_totp"], true);
    assert!(!set.iter().any(|c| c.starts_with("orb_at=")));

    let code = current_code(secret, "Acme Ops", &email).expect("code2");
    let (status, set, json, _) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "correct-horse", "totp_code": code}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["requires_totp"], false);
    assert!(set.iter().any(|c| c.starts_with("orb_at=")));
}

#[tokio::test]
async fn recovery_code_works_once() {
    let state = state_with().await;
    let email = format!("rec-{}@acme.test", new_id());
    seed_user(&state.sqlx, &email).await;
    let app = router(state);
    let (cookies, csrf, app) = login_pw(app, &email).await;
    let (status, _, enroll, app) = json_post(
        app,
        "/api/v2/auth/totp/enroll",
        serde_json::json!({}),
        &cookies,
        Some(&csrf),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{enroll}");
    let secret = enroll["secret_base32"].as_str().expect("secret");
    let code = current_code(secret, "Acme Ops", &email).expect("code");
    let (status, _, confirm, app) = json_post(
        app,
        "/api/v2/auth/totp/confirm",
        serde_json::json!({"code": code}),
        &cookies,
        Some(&csrf),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{confirm}");
    let rec = confirm["recovery_codes"][0]
        .as_str()
        .expect("rec")
        .to_string();

    let (status, set, json, app) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "correct-horse", "totp_code": rec}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert!(set.iter().any(|c| c.starts_with("orb_at=")));

    let (status, _, json, _) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "correct-horse", "totp_code": rec}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(json["code"], "auth.invalid_credentials");
}
