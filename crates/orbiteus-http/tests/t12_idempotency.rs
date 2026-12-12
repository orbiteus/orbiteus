//! T12: Idempotency-Key replay/conflict/in-progress; IP rate limit 429.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_modules::ModuleRegistry;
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
fn fixtures() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../orbiteus-modules/tests/fixtures/valid")
}

fn cfg(rate: bool) -> Config {
    Config::from_map(std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), database_url()),
        ("ORB_REDIS_URL".into(), redis_url()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_ENV".into(), "test".into()),
        (
            "ORB_RATE_LIMIT_ENABLED".into(),
            if rate { "true" } else { "false" }.into(),
        ),
        (
            "ORB_MODULES_PATH".into(),
            fixtures().to_string_lossy().into_owned(),
        ),
    ]))
    .expect("config")
}

async fn app(rate: bool) -> (axum::Router, sqlx::PgPool) {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&fixtures(), None).expect("registry");
    migrate::run(
        &sqlx,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let pool = sqlx.clone();
    (
        router(AppState::with_registry(
            Arc::new(cfg(rate)),
            orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
            sqlx,
            connect_redis(&redis_url()).await.expect("redis"),
            Arc::new(registry),
        )),
        pool,
    )
}

fn unique_ip() -> String {
    let id = new_id();
    let b = id.as_bytes();
    format!("10.{}.{}.{}", b[13], b[14], b[15].max(1))
}

async fn login(app: axum::Router, email: &str, ip: &str) -> (String, String, axum::Router) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-forwarded-for", ip)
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
    assert_eq!(res.status(), StatusCode::OK);
    let cookies: Vec<String> = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let header_c = cookies
        .iter()
        .filter_map(|c| c.split(';').next())
        .collect::<Vec<_>>()
        .join("; ");
    let csrf = cookies
        .iter()
        .find_map(|c| {
            let p = c.split(';').next()?;
            p.strip_prefix("orb_csrf=").map(str::to_string)
        })
        .unwrap_or_default();
    (header_c, csrf, app)
}

#[tokio::test]
async fn idempotency_replay_conflict_and_in_progress() {
    let (app, pool) = app(false).await;
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&pool)
        .await
        .unwrap();
    let uid = new_id();
    let email = format!("{uid}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin) VALUES ($1,$2,$3,'Ada',$4,true)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").unwrap())
    .execute(&pool)
    .await
    .unwrap();
    let (cookies, csrf, app) = login(app, &email, &unique_ip()).await;
    let key = format!("k-{}", new_id());
    let body = serde_json::json!({"number": format!("IDEM-{}", new_id().as_simple())});
    let mk = |body: &serde_json::Value, key: &str| {
        Request::builder()
            .method("POST")
            .uri("/api/v2/objects/okmod/item")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &cookies)
            .header("x-csrf-token", &csrf)
            .header("idempotency-key", key)
            .body(Body::from(serde_json::to_vec(body).unwrap()))
            .unwrap()
    };
    let res = app.clone().oneshot(mk(&body, &key)).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let first = axum::body::to_bytes(res.into_body(), 1_000_000)
        .await
        .unwrap();
    let first_json: serde_json::Value = serde_json::from_slice(&first).unwrap();
    let id = first_json["id"].clone();

    let res = app.clone().oneshot(mk(&body, &key)).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    assert_eq!(
        res.headers()
            .get("idempotent-replayed")
            .and_then(|v| v.to_str().ok()),
        Some("true")
    );
    let replay = axum::body::to_bytes(res.into_body(), 1_000_000)
        .await
        .unwrap();
    let replay_json: serde_json::Value = serde_json::from_slice(&replay).unwrap();
    assert_eq!(replay_json["id"], id);

    let other = serde_json::json!({"number": format!("OTHER-{}", new_id().as_simple())});
    let res = app.clone().oneshot(mk(&other, &key)).await.unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);
    let bytes = axum::body::to_bytes(res.into_body(), 1_000_000)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["code"], "idempotency.conflict");

    let hash = {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(b"POST ");
        h.update(b"/api/v2/objects/okmod/item");
        h.update(b"\n");
        h.update(serde_json::to_vec(&body).unwrap());
        h.finalize().iter().fold(String::new(), |mut acc, b| {
            use std::fmt::Write as _;
            let _ = write!(acc, "{b:02x}");
            acc
        })
    };
    sqlx::query(
        "INSERT INTO kernel_idempotency (tenant_id, user_id, key, request_hash) VALUES ($1,$2,$3,$4)",
    )
    .bind(tenant)
    .bind(uid)
    .bind("running-key")
    .bind(&hash)
    .execute(&pool)
    .await
    .unwrap();
    let res = app.oneshot(mk(&body, "running-key")).await.unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);
    let bytes = axum::body::to_bytes(res.into_body(), 1_000_000)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["code"], "idempotency.in_progress");
}

#[tokio::test]
async fn idempotency_parallel_same_key_one_create() {
    let (app, pool) = app(false).await;
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("p{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&pool)
        .await
        .unwrap();
    let uid = new_id();
    let email = format!("{uid}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin) VALUES ($1,$2,$3,'Ada',$4,true)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").unwrap())
    .execute(&pool)
    .await
    .unwrap();
    let (cookies, csrf, app) = login(app, &email, &unique_ip()).await;
    let key = format!("par-{}", new_id());
    let body = serde_json::json!({"number": format!("PAR-{}", new_id().as_simple())});
    let mk = || {
        Request::builder()
            .method("POST")
            .uri("/api/v2/objects/okmod/item")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &cookies)
            .header("x-csrf-token", &csrf)
            .header("idempotency-key", &key)
            .body(Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap()
    };
    let (a, b, c, d) = tokio::join!(
        app.clone().oneshot(mk()),
        app.clone().oneshot(mk()),
        app.clone().oneshot(mk()),
        app.clone().oneshot(mk()),
    );
    let mut ids = Vec::new();
    for res in [a, b, c, d] {
        let res = res.unwrap();
        assert_eq!(res.status(), StatusCode::CREATED, "parallel idempotency");
        let bytes = axum::body::to_bytes(res.into_body(), 1_000_000)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        ids.push(json["id"].as_str().unwrap().to_string());
    }
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 1, "{ids:?}");
}

#[tokio::test]
async fn unauthenticated_rate_limit_returns_429() {
    let (app, _) = app(true).await;
    let ip = unique_ip();
    let mut last = StatusCode::OK;
    for _ in 0..121 {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v2/openapi.json")
                    .header("x-forwarded-for", &ip)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        last = res.status();
        if last == StatusCode::TOO_MANY_REQUESTS {
            assert!(res.headers().get(header::RETRY_AFTER).is_some());
            let bytes = axum::body::to_bytes(res.into_body(), 64_000).await.unwrap();
            let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(json["code"], "rate_limit.exceeded");
            return;
        }
    }
    panic!("expected 429 after 121 unauthenticated requests, last={last}");
}

#[tokio::test]
async fn pat_uses_user_bucket_not_ip() {
    let (app, pool) = app(true).await;
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&pool)
        .await
        .unwrap();
    let uid = new_id();
    let email = format!("{uid}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin) VALUES ($1,$2,$3,'Ada',$4,true)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").unwrap())
    .execute(&pool)
    .await
    .unwrap();
    let ip = unique_ip();
    let (cookies, csrf, app) = login(app, &email, &ip).await;
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookies)
                .header("x-csrf-token", &csrf)
                .header("x-forwarded-for", &ip)
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({"name": "ci", "expires_in_days": 90}))
                        .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let bytes = axum::body::to_bytes(res.into_body(), 64_000).await.unwrap();
    let created: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let token = created["token"].as_str().unwrap().to_string();
    let mut last = StatusCode::OK;
    for _ in 0..121 {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v2/auth/me")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header("x-forwarded-for", &ip)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        last = res.status();
        assert_ne!(
            last,
            StatusCode::TOO_MANY_REQUESTS,
            "PAT must not share the unauthenticated IP 120/min bucket"
        );
        assert_eq!(last, StatusCode::OK);
    }
    assert_eq!(last, StatusCode::OK);
}
