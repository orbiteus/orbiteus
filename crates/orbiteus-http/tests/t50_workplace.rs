//! User↔company membership and share-eligible company.

mod helpers;

use std::sync::Arc;

use axum::http::StatusCode;
use helpers::{login_cookies, req, seed_user};
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::json;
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
fn modules() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modules")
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
    let cfg = Config::from_map(std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), url.clone()),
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
    .expect("cfg");
    AppState::with_registry(
        Arc::new(cfg),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    )
}

#[tokio::test]
async fn put_user_companies_rejects_unknown_and_accepts_own() {
    let st = state().await;
    let seed = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let company = new_id();
    sqlx::query(
        r#"
        INSERT INTO m_base_company (id, tenant_id, name)
        VALUES ($1,$2,'Acme Co')
        "#,
    )
    .bind(company)
    .bind(seed.tenant)
    .execute(&st.sqlx)
    .await
    .expect("company");

    let app = router(st);
    let (cookie, csrf, app) = login_cookies(app, &seed.email).await;

    let (st_bad, _, app) = req(
        app,
        "PUT",
        &format!("/api/v2/admin/users/{}/companies", seed.user),
        Some(json!({ "companies": [Uuid::nil()] })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st_bad, StatusCode::UNPROCESSABLE_ENTITY);

    let (st_ok, body, _) = req(
        app,
        "PUT",
        &format!("/api/v2/admin/users/{}/companies", seed.user),
        Some(json!({ "companies": [company] })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st_ok, StatusCode::OK);
    let ids: Vec<String> = body["companies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert!(ids.contains(&company.to_string()));
}

#[tokio::test]
async fn base_actions_list_search_flag_and_confirm() {
    let st = state().await;
    let seed = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let company = new_id();
    sqlx::query("INSERT INTO m_base_company (id, tenant_id, name) VALUES ($1,$2,'Flag Me')")
        .bind(company)
        .bind(seed.tenant)
        .execute(&st.sqlx)
        .await
        .expect("company");

    let app = router(st);
    let (cookie, csrf, app) = login_cookies(app, &seed.email).await;

    let (st_list, list, app) = req(app, "GET", "/api/v2/actions", None, &cookie, Some(&csrf)).await;
    assert_eq!(st_list, StatusCode::OK);
    let ids: Vec<String> = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap().to_string())
        .collect();
    assert!(ids.contains(&"base.search_companies".into()), "{ids:?}");
    assert!(ids.contains(&"base.flag_company".into()), "{ids:?}");

    let (st_search, found, app) = req(
        app,
        "POST",
        "/api/v2/actions/base.search_companies",
        Some(json!({ "input": { "q": "Flag" } })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st_search, StatusCode::OK, "{found}");
    assert!(
        found["output"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == company.to_string())
    );

    let (st409, conf, app) = req(
        app,
        "POST",
        "/api/v2/actions/base.flag_company",
        Some(json!({ "input": { "id": company, "follow_up": true, "note": "chase VAT" } })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st409, StatusCode::CONFLICT, "{conf}");
    let token = conf["confirm_token"].as_str().unwrap();

    let (st_ok, out, _) = req(
        app,
        "POST",
        "/api/v2/actions/base.flag_company",
        Some(json!({
            "input": { "id": company, "follow_up": true, "note": "chase VAT" },
            "confirm_token": token
        })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st_ok, StatusCode::OK, "{out}");
    assert_eq!(out["output"]["follow_up"], json!(true));
}
