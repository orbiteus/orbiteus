//! T16: sync upsert idempotent; Redis lock + heartbeat (27.2, 27.4).

use axum::Json;
use axum::routing::get;
use axum::{Router, http::StatusCode};
use orbiteus_connectors::{acquire_lock, heartbeat, release_lock, run_instance};
use orbiteus_core::{Config, new_id};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use redis::aio::ConnectionManager;
use serde_json::json;
use sqlx::PgPool;
use std::collections::HashMap;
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

fn cfg(db: &str) -> Config {
    Config::from_map(HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), db.into()),
        ("ORB_REDIS_URL".into(), redis_url()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_ENV".into(), "test".into()),
    ]))
    .expect("cfg")
}

async fn seed_tenant(pool: &PgPool) -> Uuid {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("tenant");
    tenant
}

async fn mock_items() -> String {
    let app = Router::new().route(
        "/items",
        get(|| async {
            (
                StatusCode::OK,
                Json(json!({
                    "data": [
                        {"id": "s1", "number": "SYNC-1"},
                        {"id": "s2", "number": "SYNC-2"}
                    ],
                    "next_cursor": null
                })),
            )
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn sync_upsert_second_run_unchanged() {
    let url = database_url();
    let pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&fixtures(), None).expect("reg");
    migrate::run(
        &pool,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let tenant = seed_tenant(&pool).await;
    let base = mock_items().await;
    let id = new_id();
    let inst = orbiteus_store::connectors::ConnectorInstance {
        id,
        tenant_id: tenant,
        connector_type: "http_json".into(),
        name: format!("erp-{}", &id.as_simple().to_string()[..8]),
        config: json!({
            "base_url": base,
            "resources": {
                "items": {
                    "path": "/items",
                    "items_field": "data",
                    "next_field": "next_cursor"
                }
            }
        }),
        secret_enc: None,
        enabled: true,
        sync_interval_secs: Some(60),
        last_sync_at: None,
        last_error: None,
        created_at: time::OffsetDateTime::now_utc(),
    };
    orbiteus_store::connectors::insert(&pool, &inst)
        .await
        .expect("ins");
    let http = orbiteus_connectors::http_client().expect("http");
    let client = redis::Client::open(redis_url()).expect("client");
    let mut redis = ConnectionManager::new(client).await.expect("redis");
    let c1 = run_instance(
        &pool,
        &mut redis,
        &cfg(&url),
        &registry,
        &orbiteus_connectors::ConnectorRegistry::product(),
        &http,
        &inst,
    )
    .await
    .expect("sync1");
    assert_eq!(c1["okmod.item"]["inserted"], 2);
    let t1: Vec<(time::OffsetDateTime,)> = sqlx::query_as(
        "SELECT updated_at FROM m_okmod_item WHERE tenant_id = $1 AND number IN ('SYNC-1','SYNC-2') ORDER BY number",
    )
    .bind(tenant)
    .fetch_all(&pool)
    .await
    .expect("t1");
    let c2 = run_instance(
        &pool,
        &mut redis,
        &cfg(&url),
        &registry,
        &orbiteus_connectors::ConnectorRegistry::product(),
        &http,
        &inst,
    )
    .await
    .expect("sync2");
    assert_eq!(c2["okmod.item"]["unchanged"], 2);
    assert_eq!(c2["okmod.item"]["updated"], 0);
    let t2: Vec<(time::OffsetDateTime,)> = sqlx::query_as(
        "SELECT updated_at FROM m_okmod_item WHERE tenant_id = $1 AND number IN ('SYNC-1','SYNC-2') ORDER BY number",
    )
    .bind(tenant)
    .fetch_all(&pool)
    .await
    .expect("t2");
    assert_eq!(t1, t2);
}

#[tokio::test]
async fn two_replicas_do_not_share_lock_heartbeat_extends() {
    let client = redis::Client::open(redis_url()).expect("client");
    let mut a = ConnectionManager::new(client.clone()).await.expect("a");
    let mut b = ConnectionManager::new(client).await.expect("b");
    let id = Uuid::now_v7();
    let token_a = "replica-a";
    let token_b = "replica-b";
    assert!(acquire_lock(&mut a, id, token_a).await.expect("a lock"));
    assert!(!acquire_lock(&mut b, id, token_b).await.expect("b lock"));
    assert!(heartbeat(&mut a, id, token_a).await.expect("hb"));
    assert!(!heartbeat(&mut b, id, token_b).await.expect("hb b"));
    release_lock(&mut a, id, token_a).await.expect("rel");
    assert!(acquire_lock(&mut b, id, token_b).await.expect("b after"));
    release_lock(&mut b, id, token_b).await.expect("rel b");
}

async fn mock_then(pages: Vec<(StatusCode, serde_json::Value)>) -> String {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let hits = std::sync::Arc::new(AtomicUsize::new(0));
    let pages = std::sync::Arc::new(pages);
    let app = Router::new().route(
        "/items",
        get(move || {
            let hits = hits.clone();
            let pages = pages.clone();
            async move {
                let i = hits.fetch_add(1, Ordering::SeqCst);
                let (st, body) = pages
                    .get(i)
                    .cloned()
                    .unwrap_or((StatusCode::OK, json!({"data": [], "next_cursor": null})));
                (st, Json(body))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    format!("http://{addr}")
}

async fn inst_for(
    pool: &PgPool,
    tenant: Uuid,
    base: &str,
) -> orbiteus_store::connectors::ConnectorInstance {
    let id = new_id();
    let inst = orbiteus_store::connectors::ConnectorInstance {
        id,
        tenant_id: tenant,
        connector_type: "http_json".into(),
        name: format!("erp-{}", &id.as_simple().to_string()[..8]),
        config: json!({
            "base_url": base,
            "resources": {
                "items": {
                    "path": "/items",
                    "items_field": "data",
                    "next_field": "next_cursor"
                }
            }
        }),
        secret_enc: None,
        enabled: true,
        sync_interval_secs: Some(60),
        last_sync_at: None,
        last_error: None,
        created_at: time::OffsetDateTime::now_utc(),
    };
    orbiteus_store::connectors::insert(pool, &inst)
        .await
        .expect("ins");
    inst
}

#[tokio::test]
async fn pull_retries_429_then_succeeds() {
    let url = database_url();
    let pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&fixtures(), None).expect("reg");
    migrate::run(
        &pool,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let tenant = seed_tenant(&pool).await;
    let base = mock_then(vec![
        (StatusCode::TOO_MANY_REQUESTS, json!({})),
        (
            StatusCode::OK,
            json!({"data": [{"id": "r1", "number": "R-1"}], "next_cursor": null}),
        ),
    ])
    .await;
    let inst = inst_for(&pool, tenant, &base).await;
    let http = orbiteus_connectors::http_client().expect("http");
    let client = redis::Client::open(redis_url()).expect("client");
    let mut redis = ConnectionManager::new(client).await.expect("redis");
    let c = run_instance(
        &pool,
        &mut redis,
        &cfg(&url),
        &registry,
        &orbiteus_connectors::ConnectorRegistry::product(),
        &http,
        &inst,
    )
    .await
    .expect("sync after 429");
    assert_eq!(c["okmod.item"]["inserted"], 1);
}

#[tokio::test]
async fn kill_mid_run_resumes_from_saved_cursor() {
    let url = database_url();
    let pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&fixtures(), None).expect("reg");
    migrate::run(
        &pool,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let tenant = seed_tenant(&pool).await;
    let base = mock_then(vec![
        (
            StatusCode::OK,
            json!({"data": [{"id": "p1", "number": "P-1"}], "next_cursor": "c2"}),
        ),
        (StatusCode::INTERNAL_SERVER_ERROR, json!({"err": "kill"})),
        (
            StatusCode::OK,
            json!({"data": [{"id": "p2", "number": "P-2"}], "next_cursor": null}),
        ),
    ])
    .await;
    let inst = inst_for(&pool, tenant, &base).await;
    let http = orbiteus_connectors::http_client().expect("http");
    let client = redis::Client::open(redis_url()).expect("client");
    let mut redis = ConnectionManager::new(client).await.expect("redis");
    let first = run_instance(
        &pool,
        &mut redis,
        &cfg(&url),
        &registry,
        &orbiteus_connectors::ConnectorRegistry::product(),
        &http,
        &inst,
    )
    .await;
    assert!(first.is_err(), "page 2 must fail");
    let c2 = run_instance(
        &pool,
        &mut redis,
        &cfg(&url),
        &registry,
        &orbiteus_connectors::ConnectorRegistry::product(),
        &http,
        &inst,
    )
    .await
    .expect("resume");
    assert_eq!(c2["okmod.item"]["inserted"], 1);
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM m_okmod_item WHERE tenant_id = $1 AND number IN ('P-1','P-2') AND active",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .expect("n");
    assert_eq!(n, 2);
}

#[tokio::test]
async fn deactivate_missing_soft_deletes_unseen() {
    let url = database_url();
    let pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&fixtures(), None).expect("reg");
    migrate::run(
        &pool,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let tenant = seed_tenant(&pool).await;
    let base = mock_then(vec![
        (
            StatusCode::OK,
            json!({"data": [{"id": "s1", "number": "D-1"}, {"id": "s2", "number": "D-2"}], "next_cursor": null}),
        ),
        (
            StatusCode::OK,
            json!({"data": [{"id": "s1", "number": "D-1"}], "next_cursor": null}),
        ),
    ])
    .await;
    let inst = inst_for(&pool, tenant, &base).await;
    let http = orbiteus_connectors::http_client().expect("http");
    let client = redis::Client::open(redis_url()).expect("client");
    let mut redis = ConnectionManager::new(client).await.expect("redis");
    run_instance(
        &pool,
        &mut redis,
        &cfg(&url),
        &registry,
        &orbiteus_connectors::ConnectorRegistry::product(),
        &http,
        &inst,
    )
    .await
    .expect("first");
    let out = run_instance(
        &pool,
        &mut redis,
        &cfg(&url),
        &registry,
        &orbiteus_connectors::ConnectorRegistry::product(),
        &http,
        &inst,
    )
    .await
    .expect("second");
    assert!(out["okmod.item"]["deactivated"].as_i64().unwrap_or(0) >= 1);
    let active: bool = sqlx::query_scalar(
        "SELECT active FROM m_okmod_item WHERE tenant_id = $1 AND number = 'D-2'",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .expect("row");
    assert!(!active);
}
