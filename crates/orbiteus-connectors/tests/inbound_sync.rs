//! T23: mock ERP sync upserts suppliers, deliveries, shortages; second run no dupes.

use axum::Json;
use axum::routing::get;
use axum::{Router, http::StatusCode};
use orbiteus_connectors::run_instance;
use orbiteus_core::{Config, new_id};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use redis::aio::ConnectionManager;
use serde_json::json;
use std::collections::HashMap;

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

async fn mock_erp() -> String {
    let app = Router::new()
        .route(
            "/suppliers",
            get(|| async {
                (
                    StatusCode::OK,
                    Json(json!({
                        "data": [
                            {"id": "s1", "name": "Alpha", "email": "a@ex.test"},
                            {"id": "s2", "name": "Beta", "email": "b@ex.test"},
                            {"id": "s3", "name": "Gamma", "email": "g@ex.test"}
                        ]
                    })),
                )
            }),
        )
        .route(
            "/deliveries",
            get(|| async {
                (
                    StatusCode::OK,
                    Json(json!({
                        "data": [
                            {"id": "d1", "doc_no": "GR-1", "supplier_id": "s1", "received_date": "2026-01-15", "state": "received"},
                            {"id": "d2", "doc_no": "GR-2", "supplier_id": "s2", "received_date": "2026-01-15", "state": "received"}
                        ]
                    })),
                )
            }),
        )
        .route(
            "/delivery_shortages",
            get(|| async {
                (
                    StatusCode::OK,
                    Json(json!({
                        "data": [
                            {"line_id": "l1", "delivery_id": "d1", "supplier_id": "s1", "received_date": "2026-01-15", "sku": "A", "qty_expected": "10", "qty_missing": "1"},
                            {"line_id": "l2", "delivery_id": "d1", "supplier_id": "s1", "received_date": "2026-01-15", "sku": "B", "qty_expected": "5", "qty_missing": "2"},
                            {"line_id": "l3", "delivery_id": "d1", "supplier_id": "s1", "received_date": "2026-01-15", "sku": "C", "qty_expected": "3", "qty_missing": "1"},
                            {"line_id": "l4", "delivery_id": "d2", "supplier_id": "s2", "received_date": "2026-01-15", "sku": "D", "qty_expected": "8", "qty_missing": "1"},
                            {"line_id": "l5", "delivery_id": "d2", "supplier_id": "s2", "received_date": "2026-01-15", "sku": "E", "qty_expected": "2", "qty_missing": "2"}
                        ]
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
async fn inbound_sync_upserts_then_unchanged() {
    let url = database_url();
    let pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&modules(), None).expect("reg");
    migrate::run(
        &pool,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&pool)
        .await
        .expect("t");
    let base = mock_erp().await;
    let id = new_id();
    let inst = orbiteus_store::connectors::ConnectorInstance {
        id,
        tenant_id: tenant,
        connector_type: "http_json".into(),
        name: format!("erp-{}", &id.as_simple().to_string()[..8]),
        config: json!({
            "base_url": base,
            "resources": {
                "suppliers": { "path": "/suppliers", "items_field": "data" },
                "deliveries": { "path": "/deliveries", "items_field": "data" },
                "delivery_shortages": { "path": "/delivery_shortages", "items_field": "data" }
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
    .expect("s1");
    assert_eq!(c1["inbound.supplier"]["inserted"], 3, "{c1}");
    assert_eq!(c1["inbound.delivery"]["inserted"], 2, "{c1}");
    assert_eq!(c1["inbound.shortage"]["inserted"], 5, "{c1}");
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
    .expect("s2");
    assert_eq!(c2["inbound.supplier"]["unchanged"], 3, "{c2}");
    assert_eq!(c2["inbound.delivery"]["unchanged"], 2, "{c2}");
    assert_eq!(c2["inbound.shortage"]["unchanged"], 5, "{c2}");
}
