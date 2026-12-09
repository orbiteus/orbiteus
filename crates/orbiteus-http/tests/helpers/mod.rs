#![allow(dead_code)]

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis};
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

fn jwt() -> String {
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into()
}
fn secrets() -> String {
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into()
}
pub fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .or_else(|_| std::env::var("ORB_DATABASE_URL"))
        .expect("DATABASE_URL")
}
pub fn redis_url() -> String {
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

pub async fn state_with() -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    migrate::run(&sqlx, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    AppState::with_pools(
        Arc::new(test_vars()),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
    )
}

pub async fn state_modules() -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let fixtures = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../orbiteus-modules/tests/fixtures/valid");
    let registry = orbiteus_modules::ModuleRegistry::load(&fixtures, None).expect("reg");
    migrate::run(
        &sqlx,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let mut vars = std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), database_url()),
        ("ORB_REDIS_URL".into(), redis_url()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_ENV".into(), "test".into()),
        ("ORB_RATE_LIMIT_ENABLED".into(), "false".into()),
    ]);
    vars.insert(
        "ORB_MODULES_PATH".into(),
        fixtures.to_string_lossy().into_owned(),
    );
    AppState::with_registry(
        Arc::new(Config::from_map(vars).expect("cfg")),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    )
}

pub struct Seed {
    pub tenant: Uuid,
    pub user: Uuid,
    pub email: String,
}

pub async fn seed_user(
    pool: &PgPool,
    tenant: Option<Uuid>,
    superadmin: bool,
    role: Option<&str>,
) -> Seed {
    let tenant = match tenant {
        Some(t) => t,
        None => {
            let t = new_id();
            sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
                .bind(t)
                .bind(format!("t{}", t.as_simple()))
                .bind("Acme")
                .execute(pool)
                .await
                .expect("tenant");
            t
        }
    };
    let uid = new_id();
    let email = format!("{uid}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin) VALUES ($1,$2,$3,'Ada',$4,$5)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").expect("hash"))
    .bind(superadmin)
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
    Seed {
        tenant,
        user: uid,
        email,
    }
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

pub async fn login_cookies(app: axum::Router, email: &str) -> (String, String, axum::Router) {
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
    (
        cookie_header(&cookies),
        cookie_value(&cookies, "orb_csrf"),
        app,
    )
}

pub async fn req(
    app: axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    cookie: &str,
    csrf: Option<&str>,
) -> (StatusCode, Value, axum::Router) {
    let mut b = Request::builder().method(method).uri(uri);
    if !cookie.is_empty() {
        b = b.header(header::COOKIE, cookie);
    }
    if let Some(t) = csrf {
        b = b.header("x-csrf-token", t);
    }
    let body = if let Some(j) = body {
        b = b.header(header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&j).expect("body"))
    } else {
        Body::empty()
    };
    let res = app
        .clone()
        .oneshot(b.body(body).expect("req"))
        .await
        .expect("oneshot");
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1024 * 1024)
        .await
        .expect("bytes");
    let json: Value = if bytes.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&bytes).unwrap_or(json!({ "raw": String::from_utf8_lossy(&bytes) }))
    };
    (status, json, app)
}

pub async fn req_text(
    app: axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    cookie: &str,
    csrf: Option<&str>,
) -> (StatusCode, String, axum::Router) {
    let mut b = Request::builder().method(method).uri(uri);
    if !cookie.is_empty() {
        b = b.header(header::COOKIE, cookie);
    }
    if let Some(t) = csrf {
        b = b.header("x-csrf-token", t);
    }
    let body = if let Some(j) = body {
        b = b.header(header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&j).expect("body"))
    } else {
        Body::empty()
    };
    let res = app
        .clone()
        .oneshot(b.body(body).expect("req"))
        .await
        .expect("oneshot");
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1024 * 1024)
        .await
        .expect("bytes");
    (status, String::from_utf8_lossy(&bytes).into_owned(), app)
}

pub async fn wait_run(mut app: axum::Router, cookie: &str, rid: &str) -> (Value, axum::Router) {
    for _ in 0..150 {
        let (st, json, next) = req(
            app,
            "GET",
            &format!("/api/v2/agent-runs/{rid}"),
            None,
            cookie,
            None,
        )
        .await;
        app = next;
        if st == StatusCode::OK {
            let s = json["status"].as_str().unwrap_or("");
            if s == "succeeded" || s == "failed" {
                return (json, app);
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("run {rid} did not finish");
}
