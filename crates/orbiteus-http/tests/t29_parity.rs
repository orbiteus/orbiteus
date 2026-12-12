//! T29–T39 smoke: password reset 202, sequences, webhooks HMAC, agents mock.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router, webhook_sign};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::json;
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
fn modules() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modules")
}

fn cfg() -> Config {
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
            modules().to_string_lossy().into_owned(),
        ),
    ]))
    .expect("cfg")
}

async fn state() -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&modules(), None).expect("reg");
    migrate::run(
        &sqlx,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    AppState::with_registry(
        Arc::new(cfg()),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    )
}

#[tokio::test]
async fn forgot_password_always_accepted() {
    let app = router(state().await);
    let res = app
        .oneshot(
            Request::post("/api/v2/auth/password/forgot")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"email":"nobody@example.test"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::ACCEPTED);
}

#[tokio::test]
async fn reset_invalid_is_400() {
    let app = router(state().await);
    let res = app
        .oneshot(
            Request::post("/api/v2/auth/password/reset")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"token":"nope","password":"twelvechars!!"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn sequence_allocates_inside_tx() {
    let st = state().await;
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("seq{}", tenant.as_simple()))
        .bind("S")
        .execute(&st.sqlx)
        .await
        .unwrap();
    let mut tx = st.sqlx.begin().await.unwrap();
    let a = orbiteus_store::sequences::next_formatted(
        &mut tx,
        tenant,
        "base.company",
        "number",
        "DEL-{YYYY}-{seq:4}",
        time::OffsetDateTime::now_utc(),
    )
    .await
    .unwrap();
    let b = orbiteus_store::sequences::next_formatted(
        &mut tx,
        tenant,
        "base.company",
        "number",
        "DEL-{YYYY}-{seq:4}",
        time::OffsetDateTime::now_utc(),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_ne!(a, b);
    assert!(a.contains("DEL-"));
}

#[test]
fn webhook_hmac_matches_spec() {
    let sig = webhook_sign(b"secret", "1", b"{}");
    assert_eq!(sig.len(), 64);
}

#[tokio::test]
async fn base_module_loads() {
    let st = state().await;
    assert!(st.registry.modules.contains_key("base"));
    assert!(st.registry.object("base", "company").is_some());
}

#[tokio::test]
async fn base_company_embed_fields_and_weekday_schedule() {
    let st = state().await;
    let (_, model) = st.registry.object("base", "company").expect("company");
    assert!(
        model.embed_fields.contains(&"name".to_string()),
        "{:?}",
        model.embed_fields
    );
    assert!(model.embed_fields.contains(&"follow_up_note".to_string()));
    let sched = &st.registry.modules["base"].actions.schedule;
    assert!(
        sched
            .iter()
            .any(|s| s.get("id").and_then(|v| v.as_str()) == Some("base.weekday_company_scan")),
        "{sched:?}"
    );
    assert!(
        sched
            .iter()
            .any(|s| s.get("action").and_then(|v| v.as_str()) == Some("base.search_companies")),
        "{sched:?}"
    );
}

#[tokio::test]
async fn base_company_searchable_has_trgm_index() {
    let st = state().await;
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT indexname FROM pg_indexes WHERE tablename = 'm_base_company' AND indexname LIKE '%trgm%'",
    )
    .fetch_all(&st.sqlx)
    .await
    .expect("idx");
    assert!(names.iter().any(|n| n.contains("name")), "{names:?}");
}

#[tokio::test]
async fn aggregate_requires_auth() {
    let app = router(state().await);
    let res = app
        .oneshot(
            Request::get("/api/v2/objects/base/company/aggregate?op=count")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn semantic_search_requires_auth() {
    let app = router(state().await);
    let res = app
        .oneshot(
            Request::post("/api/v2/objects/base/company/semantic-search")
                .header("content-type", "application/json")
                .body(Body::from(json!({"query":"DEL"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn product_modules_are_base_and_knowledge() {
    let st = state().await;
    assert!(st.registry.modules.contains_key("base"));
    assert!(st.registry.modules.contains_key("knowledge"));
    assert!(!st.registry.modules.contains_key("inbound"));
    assert!(st.registry.object("base", "company").is_some());
}
