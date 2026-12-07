//! T15: `module:` handlers; tests 24.5–24.6 as Rust (no Python worker).

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_actions::HandlerRegistry;
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_modules::ModuleRegistry;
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

async fn state_with(handlers: HandlerRegistry) -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&fixtures(), None).expect("registry");
    migrate::run(
        &sqlx,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    AppState::with_registry_and_handlers(
        Arc::new(test_vars()),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
        Arc::new(handlers),
    )
}

async fn seed_admin(pool: &PgPool) -> (Uuid, String) {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("tenant");
    let uid = new_id();
    let email = format!("{uid}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin) VALUES ($1,$2,$3,'Ada',$4,true)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").expect("hash"))
    .execute(pool)
    .await
    .expect("user");
    (tenant, email)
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
    let csrf = cookie_value(&cookies, "orb_csrf");
    (cookie_header(&cookies), csrf, app)
}

async fn post_action(
    app: axum::Router,
    cookies: &str,
    csrf: &str,
    id: &str,
    input: serde_json::Value,
) -> (StatusCode, serde_json::Value, axum::Router) {
    let req = Request::builder()
        .method("POST")
        .uri(format!("/api/v2/actions/{id}"))
        .header(header::COOKIE, cookies)
        .header("x-csrf-token", csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::to_vec(&serde_json::json!({ "input": input })).expect("json"),
        ))
        .expect("req");
    let res = app.clone().oneshot(req).await.expect("invoke");
    let st = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1_000_000)
        .await
        .expect("b");
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    (st, json, app)
}

#[tokio::test]
async fn missing_compiled_handler_fails_run() {
    let state = state_with(HandlerRegistry::empty()).await;
    let pool = state.sqlx.clone();
    let (tenant, email) = seed_admin(&pool).await;
    let app = router(state);
    let (ck, csrf, app) = login(app, &email).await;
    let (st, json, _) = post_action(app, &ck, &csrf, "okmod.ping", serde_json::json!({})).await;
    assert_eq!(st, StatusCode::INTERNAL_SERVER_ERROR, "{json}");
    let failed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_action_runs WHERE tenant_id = $1 AND action_id = 'okmod.ping' AND status = 'failed'",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .expect("failed");
    assert_eq!(failed, 1);
}

#[tokio::test]
async fn ping_and_effects_atomic_with_run() {
    let state = state_with(HandlerRegistry::product()).await;
    let pool = state.sqlx.clone();
    let (tenant, email) = seed_admin(&pool).await;
    let app = router(state);
    let (ck, csrf, app) = login(app, &email).await;

    let (st, json, app) = post_action(app, &ck, &csrf, "okmod.ping", serde_json::json!({})).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["status"], "succeeded");
    assert_eq!(json["output"]["pong"], true);

    let (st, json, app) = post_action(
        app,
        &ck,
        &csrf,
        "okmod.emit_mail",
        serde_json::json!({ "to": ["fx@acme.test"] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["status"], "queued");
    let run_id: Uuid = json["run_id"].as_str().unwrap().parse().unwrap();
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_outbox WHERE action_run_id = $1 AND kind = 'mail.send' AND status = 'pending'",
    )
    .bind(run_id)
    .fetch_one(&pool)
    .await
    .expect("outbox");
    assert_eq!(n, 1);

    let (st, json, _) = post_action(
        app,
        &ck,
        &csrf,
        "okmod.atomic_fail",
        serde_json::json!({ "number": "ROLL-ME-T15" }),
    )
    .await;
    assert_eq!(st, StatusCode::INTERNAL_SERVER_ERROR, "{json}");
    let items: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM m_okmod_item WHERE tenant_id = $1 AND number = 'ROLL-ME-T15'",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .expect("items");
    assert_eq!(items, 0, "unknown effect must roll back object.create");
    let failed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_action_runs WHERE tenant_id = $1 AND action_id = 'okmod.atomic_fail' AND status = 'failed'",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .expect("run");
    assert_eq!(failed, 1);
}
