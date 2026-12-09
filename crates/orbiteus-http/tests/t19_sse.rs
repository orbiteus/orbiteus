//! T19: SSE object.updated after PATCH; RBAC filter; keep-alive.

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::json;
use sqlx::PgPool;
use tokio::time::timeout;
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
fn fixtures() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../orbiteus-modules/tests/fixtures/valid")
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
        (
            "ORB_MODULES_PATH".into(),
            fixtures().to_string_lossy().into_owned(),
        ),
    ]))
    .expect("config")
}

async fn state_with() -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&fixtures(), None).expect("registry");
    migrate::run(
        &sqlx,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let mut state = AppState::with_registry(
        Arc::new(test_vars()),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    );
    state.sse_keepalive = Duration::from_millis(80);
    wait_ready(&state).await;
    state
}

async fn wait_ready(state: &AppState) {
    for _ in 0..50 {
        if state.realtime.is_ready() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    panic!("realtime redis subscriber not ready");
}

struct UserSeed {
    tenant: Uuid,
    email: String,
}

async fn seed_user(pool: &PgPool, role: Option<&str>) -> UserSeed {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("tenant");
    seed_user_in(pool, tenant, role).await
}

async fn seed_user_in(pool: &PgPool, tenant: Uuid, role: Option<&str>) -> UserSeed {
    let uid = new_id();
    let email = format!("{uid}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'Ada',$4)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").expect("hash"))
    .execute(pool)
    .await
    .expect("user");
    if let Some(role) = role {
        sqlx::query(
            "INSERT INTO kernel_user_roles (tenant_id, user_id, role_code) VALUES ($1,$2,$3)",
        )
        .bind(tenant)
        .bind(uid)
        .bind(role)
        .execute(pool)
        .await
        .expect("role");
    }
    UserSeed { tenant, email }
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

async fn login(app: axum::Router, email: &str) -> (String, String, axum::Router) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "email": email,
                        "password": "correct-horse"
                    }))
                    .expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("login");
    assert_eq!(res.status(), StatusCode::OK);
    let cookies: Vec<String> = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let csrf = cookie_value(&cookies, "orb_csrf");
    (cookie_header(&cookies), csrf, app)
}

async fn open_sse(
    app: axum::Router,
    cookies: &str,
    topics: &str,
) -> (axum::http::Response<Body>, axum::Router) {
    let res = timeout(
        Duration::from_secs(3),
        app.clone().oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v2/realtime/sse?topics={topics}"))
                .header(header::COOKIE, cookies)
                .header(header::ACCEPT, "text/event-stream")
                .body(Body::empty())
                .expect("req"),
        ),
    )
    .await
    .expect("sse timeout")
    .expect("sse");
    (res, app)
}

async fn read_until(body: &mut Body, needle: &str, max: Duration) -> String {
    let deadline = tokio::time::Instant::now() + max;
    let mut acc = String::new();
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            return acc;
        }
        match timeout(left, body.frame()).await {
            Ok(Some(Ok(frame))) => {
                if let Some(data) = frame.data_ref() {
                    acc.push_str(&String::from_utf8_lossy(data));
                    if acc.contains(needle) {
                        return acc;
                    }
                }
            }
            Ok(Some(Err(e))) => panic!("sse body {e}"),
            Ok(None) => return acc,
            Err(_) => return acc,
        }
    }
}

#[tokio::test]
async fn sse_receives_object_updated_after_patch() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let clerk = seed_user(&pool, Some("okmod.clerk")).await;
    let app = router(state);
    let (cookies, csrf, app) = login(app, &clerk.email).await;

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/objects/okmod/item")
                .header(header::COOKIE, &cookies)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "number": "SSE-1" })).expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("create");
    assert_eq!(res.status(), StatusCode::CREATED);
    let created: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(res.into_body(), 1_000_000)
            .await
            .expect("b"),
    )
    .expect("json");
    let id = created["id"].as_str().expect("id");
    let etag = created["etag"].as_str().expect("etag");

    let (sse_res, app) = open_sse(app, &cookies, "object:okmod.item").await;
    assert_eq!(sse_res.status(), StatusCode::OK);
    let ctype = sse_res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ctype.contains("text/event-stream"), "{ctype}");
    let mut body = sse_res.into_body();

    let patch = app
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v2/objects/okmod/item/{id}"))
                .header(header::COOKIE, &cookies)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::IF_MATCH, etag)
                .body(Body::from(
                    serde_json::to_vec(&json!({ "number": "SSE-1b" })).expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("patch");
    assert_eq!(patch.status(), StatusCode::OK, "patch");

    let buf = read_until(&mut body, "object.updated", Duration::from_secs(3)).await;
    assert!(buf.contains("event: object.updated"), "{buf}");
    assert!(buf.contains("\"op\":\"update\""), "{buf}");
    assert!(buf.contains(id), "{buf}");
}

#[tokio::test]
async fn sse_object_star_receives_object_updated() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let clerk = seed_user(&pool, Some("okmod.clerk")).await;
    let app = router(state);
    let (cookies, csrf, app) = login(app, &clerk.email).await;

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/objects/okmod/item")
                .header(header::COOKIE, &cookies)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "number": "SSE-STAR" })).expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("create");
    assert_eq!(res.status(), StatusCode::CREATED);
    let created: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(res.into_body(), 1_000_000)
            .await
            .expect("b"),
    )
    .expect("json");
    let id = created["id"].as_str().expect("id");
    let etag = created["etag"].as_str().expect("etag");

    let (sse_res, app) = open_sse(app, &cookies, "object:*").await;
    assert_eq!(sse_res.status(), StatusCode::OK);
    let mut body = sse_res.into_body();

    let patch = app
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v2/objects/okmod/item/{id}"))
                .header(header::COOKIE, &cookies)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::IF_MATCH, etag)
                .body(Body::from(
                    serde_json::to_vec(&json!({ "number": "SSE-STAR-2" })).expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("patch");
    assert_eq!(patch.status(), StatusCode::OK, "patch");

    let buf = read_until(&mut body, "object.updated", Duration::from_secs(3)).await;
    assert!(buf.contains("event: object.updated"), "{buf}");
    assert!(buf.contains("okmod.item"), "{buf}");
}

#[tokio::test]
async fn sse_hides_object_without_read() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let clerk = seed_user(&pool, Some("okmod.clerk")).await;
    let none = seed_user_in(&pool, clerk.tenant, None).await;
    let app = router(state);
    let (c_clerk, csrf, app) = login(app, &clerk.email).await;
    let (c_none, _, app) = login(app, &none.email).await;

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/objects/okmod/item")
                .header(header::COOKIE, &c_clerk)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "number": "SSE-HID" })).expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("create");
    let created: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(res.into_body(), 1_000_000)
            .await
            .expect("b"),
    )
    .expect("json");
    let id = created["id"].as_str().expect("id");
    let etag = created["etag"].as_str().expect("etag");

    let (sse_res, app) = open_sse(app, &c_none, "object:okmod.item").await;
    assert_eq!(sse_res.status(), StatusCode::OK);
    let mut body = sse_res.into_body();

    let patch = app
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v2/objects/okmod/item/{id}"))
                .header(header::COOKIE, &c_clerk)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::IF_MATCH, etag)
                .body(Body::from(
                    serde_json::to_vec(&json!({ "number": "SSE-HID-2" })).expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("patch");
    assert_eq!(patch.status(), StatusCode::OK);

    let buf = read_until(&mut body, "object.updated", Duration::from_millis(400)).await;
    assert!(
        !buf.contains("object.updated"),
        "unprivileged user saw event: {buf}"
    );
}

#[tokio::test]
async fn sse_keepalive_comment_ping() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let u = seed_user(&pool, Some("okmod.clerk")).await;
    let app = router(state);
    let (cookies, _, app) = login(app, &u.email).await;
    let (sse_res, _) = open_sse(app, &cookies, "").await;
    assert_eq!(sse_res.status(), StatusCode::OK);
    let mut body = sse_res.into_body();
    let buf = read_until(&mut body, ": ping", Duration::from_secs(2)).await;
    assert!(buf.contains(": ping"), "{buf}");
}
