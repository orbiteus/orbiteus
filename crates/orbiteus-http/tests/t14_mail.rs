//! T14: builtin:mail_send enqueues outbox; drain completes the run.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use orbiteus_store::outbox::{claim, finish_claimed};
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
    AppState::with_registry(
        Arc::new(test_vars()),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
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

#[tokio::test]
async fn mail_send_enqueues_and_run_completes_after_drain() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let (_tenant, email) = seed_admin(&pool).await;
    let app = router(state);
    let (ck, csrf, app) = login(app, &email).await;
    let req = Request::builder()
        .method("POST")
        .uri("/api/v2/actions/okmod.notify")
        .header(header::COOKIE, &ck)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::to_vec(&serde_json::json!({
                "input": { "to": ["ops@acme.test"], "number": "N-1" }
            }))
            .expect("json"),
        ))
        .expect("req");
    let res = app.oneshot(req).await.expect("invoke");
    let st = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1_000_000)
        .await
        .expect("b");
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["status"], "queued");
    assert_eq!(json["output"]["queued"], true);
    assert_eq!(json["output"]["recipients"], 1);
    let run_id: Uuid = json["run_id"].as_str().unwrap().parse().unwrap();
    let pending: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_outbox WHERE action_run_id = $1 AND status = 'pending'",
    )
    .bind(run_id)
    .fetch_one(&pool)
    .await
    .expect("pending");
    assert_eq!(pending, 1);
    let rows = claim(&pool, 50).await.expect("claim");
    let mut mine = None;
    for row in rows {
        if row.action_run_id == Some(run_id) {
            mine = Some(row);
        } else {
            sqlx::query("UPDATE kernel_outbox SET status = 'pending' WHERE id = $1")
                .bind(row.id)
                .execute(&pool)
                .await
                .expect("release");
        }
    }
    let mine = mine.expect("claimed this run");
    assert_eq!(mine.kind, "mail.send");
    finish_claimed(&pool, &mine, Ok(())).await.expect("done");
    let st: String = sqlx::query_scalar("SELECT status FROM kernel_action_runs WHERE id = $1")
        .bind(run_id)
        .fetch_one(&pool)
        .await
        .expect("run");
    assert_eq!(st, "succeeded");
    let sub: serde_json::Value =
        sqlx::query_scalar("SELECT payload FROM kernel_outbox WHERE action_run_id = $1")
            .bind(run_id)
            .fetch_one(&pool)
            .await
            .expect("payload");
    assert_eq!(sub["subject"], "Item N-1");
    assert_eq!(sub["text"], "Hello Ada");
    let n: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM kernel_audit_log
        WHERE operation = 'effect.mail_send' AND actor = 'system' AND user_id IS NULL
          AND record_id = (SELECT id FROM kernel_outbox WHERE action_run_id = $1)
        "#,
    )
    .bind(run_id)
    .fetch_one(&pool)
    .await
    .expect("audit");
    assert_eq!(n, 1);
}
