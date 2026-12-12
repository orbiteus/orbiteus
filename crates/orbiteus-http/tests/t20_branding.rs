//! T20: public branding JSON uses instance identity, not a hardcoded engine name.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_store::migrate::{self, MigrationDirs};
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

fn cfg(name: &str) -> Config {
    Config::from_map(std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), database_url()),
        ("ORB_REDIS_URL".into(), redis_url()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_NAME".into(), name.into()),
        ("ORB_ENV".into(), "test".into()),
        ("ORB_RATE_LIMIT_ENABLED".into(), "false".into()),
    ]))
    .expect("config")
}

async fn state(name: &str) -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    migrate::run(&sqlx, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    AppState::with_pools(
        Arc::new(cfg(name)),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
    )
}

#[tokio::test]
async fn branding_uses_instance_name_not_engine_default() {
    let app = router(state("Acme Ops").await);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v2/branding")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("bytes");
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(json["name"], "Acme Ops");
    assert_eq!(json["slug"], "acme-ops");
    assert_eq!(json["logo_url"], "/api/v2/branding/logo");
    assert_eq!(json["mark_url"], "/api/v2/branding/logo?kind=mark");
    assert_eq!(json["mcp_url"], "http://localhost:8080/mcp");
    assert!(json["accent"].is_string());
    assert!(json["show_engine_badge"].is_boolean());
    assert!(json.get("demo_email").is_none());
    assert!(json.get("demo_password").is_none());
}

#[tokio::test]
async fn branding_shows_demo_hint_when_enabled() {
    let sqlx = orbiteus_store::connect_sqlx(&database_url(), 5)
        .await
        .expect("sqlx");
    migrate::run(&sqlx, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    let cfg = Config::from_map(std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), database_url()),
        ("ORB_REDIS_URL".into(), redis_url()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_NAME".into(), "Demo".into()),
        ("ORB_ENV".into(), "test".into()),
        ("ORB_RATE_LIMIT_ENABLED".into(), "false".into()),
        ("ORB_DEMO_HINT".into(), "true".into()),
        (
            "ORB_BOOTSTRAP_EMAIL".into(),
            "admin@demo.example.com".into(),
        ),
        (
            "ORB_BOOTSTRAP_PASSWORD".into(),
            "change-me-in-dev-16chars".into(),
        ),
    ]))
    .expect("config");
    let state = AppState::with_pools(
        Arc::new(cfg),
        orbiteus_store::connect_sea(&database_url(), 5)
            .await
            .expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
    );
    let app = router(state);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v2/branding")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("bytes");
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(json["demo_email"], "admin@demo.example.com");
    assert_eq!(json["demo_password"], "change-me-in-dev-16chars");
}

#[tokio::test]
async fn oidc_config_disabled_without_idp() {
    let app = router(state("Acme Ops").await);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v2/auth/oidc/config")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("bytes");
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(json["enabled"], false);
}

#[tokio::test]
async fn patch_user_stale_if_match_is_412() {
    let state = state("Acme Ops").await;
    let pool = state.sqlx.clone();
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&pool)
        .await
        .expect("tenant");
    let email = format!("ada-{}@acme.test", new_id());
    let uid = new_id();
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin) VALUES ($1,$2,$3,'Ada',$4,true)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").expect("hash"))
    .execute(&pool)
    .await
    .expect("user");
    let app = router(state);
    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "email": email,
                        "password": "correct-horse"
                    }))
                    .expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("login");
    assert_eq!(login.status(), StatusCode::OK);
    let cookies: Vec<String> = login
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let cookie = cookies
        .iter()
        .filter_map(|c| c.split(';').next())
        .collect::<Vec<_>>()
        .join("; ");
    let csrf = cookies
        .iter()
        .find_map(|c| {
            c.split(';')
                .next()?
                .strip_prefix("orb_csrf=")
                .map(str::to_string)
        })
        .expect("csrf");

    let get = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v2/admin/users/{uid}"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("get");
    assert_eq!(get.status(), StatusCode::OK);
    let etag = get
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .expect("etag")
        .to_string();
    let bytes = axum::body::to_bytes(get.into_body(), 64 * 1024)
        .await
        .expect("bytes");
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(json["etag"], etag);

    let stale = app
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v2/admin/users/{uid}"))
                .header(header::COOKIE, cookie)
                .header("x-csrf-token", csrf)
                .header(header::IF_MATCH, "\"1\"")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({ "name": "Ada Two" })).expect("body"),
                ))
                .expect("req"),
        )
        .await
        .expect("patch");
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);
}

#[tokio::test]
async fn patch_me_language() {
    let state = state("Acme Ops").await;
    let pool = state.sqlx.clone();
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&pool)
        .await
        .expect("tenant");
    let email = format!("ada-{}@acme.test", new_id());
    let uid = new_id();
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin) VALUES ($1,$2,$3,'Ada',$4,true)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").expect("hash"))
    .execute(&pool)
    .await
    .expect("user");
    let app = router(state);
    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "email": email,
                        "password": "correct-horse"
                    }))
                    .expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("login");
    let cookies: Vec<String> = login
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let cookie = cookies
        .iter()
        .filter_map(|c| c.split(';').next())
        .collect::<Vec<_>>()
        .join("; ");
    let csrf = cookies
        .iter()
        .find_map(|c| {
            c.split(';')
                .next()?
                .strip_prefix("orb_csrf=")
                .map(str::to_string)
        })
        .expect("csrf");
    let res = app
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v2/auth/me")
                .header(header::COOKIE, cookie)
                .header("x-csrf-token", csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({ "language": "pl" })).expect("body"),
                ))
                .expect("req"),
        )
        .await
        .expect("patch");
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("bytes");
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(json["language"], "pl");
}
