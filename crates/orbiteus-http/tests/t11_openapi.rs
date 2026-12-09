//! T11: OpenAPI 3.1 document; title = instance name; object + action paths.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use orbiteus_core::Config;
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

#[tokio::test]
async fn openapi_31_has_okmod_paths_and_instance_title() {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&fixtures(), None).expect("registry");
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
    ]))
    .expect("cfg");
    let app = router(AppState::with_registry(
        Arc::new(cfg),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    ));
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v2/openapi.json")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), 2_000_000)
        .await
        .expect("bytes");
    let doc: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(doc["openapi"], "3.1.0");
    assert_eq!(doc["info"]["title"], "Acme Ops");
    assert!(doc["info"]["version"].as_str().is_some());
    let paths = doc["paths"].as_object().expect("paths");
    assert!(paths.contains_key("/api/v2/objects/okmod/item"));
    assert!(paths.contains_key("/api/v2/objects/okmod/item/{id}"));
    assert!(paths.contains_key("/api/v2/actions/okmod.list_items"));
    assert!(paths.contains_key("/api/v2/auth/login"));
    assert!(paths.contains_key("/api/v2/branding"));
    assert!(paths.contains_key("/api/v2/auth/oidc/config"));
    assert!(paths.contains_key("/api/v2/admin/audit"));
    assert!(doc["info"].get("title").is_some());
    assert!(doc["paths"].is_object());
    assert!(doc["components"].is_object());
    assert!(
        doc["components"]["schemas"]
            .as_object()
            .unwrap()
            .contains_key("okmod_item")
    );
    assert_eq!(
        doc["paths"]["/api/v2/actions/okmod.list_items"]["post"]["x-orbiteus-action"],
        true
    );
    for path in [
        "/api/v2/agents",
        "/api/v2/admin/webhooks",
        "/api/v2/auth/password/forgot",
        "/api/v2/admin/mail",
        "/health/live",
        "/api/v2/docs",
    ] {
        assert!(paths.contains_key(path), "missing {path}");
    }
    assert!(paths["/api/v2/agents"].get("get").is_some());
    assert!(paths["/api/v2/agents"].get("post").is_some());
}

#[tokio::test]
async fn openapi_static_paths_come_from_utoipa_not_hand_map() {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&fixtures(), None).expect("registry");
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
    ]))
    .expect("cfg");
    let app = router(AppState::with_registry(
        Arc::new(cfg),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    ));
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v2/openapi.json")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    let bytes = axum::body::to_bytes(res.into_body(), 2_000_000)
        .await
        .expect("bytes");
    let doc: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    let login = &doc["paths"]["/api/v2/auth/login"]["post"];
    assert_eq!(login["operationId"], "post_api_v2_auth_login");
    assert!(
        login["tags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t == "auth"),
        "{login}"
    );
}

#[tokio::test]
async fn swagger_and_redoc_html_use_instance_title() {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&fixtures(), None).expect("registry");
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
    ]))
    .expect("cfg");
    let app = router(AppState::with_registry(
        Arc::new(cfg),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    ));
    for path in ["/api/v2/docs", "/api/v2/redoc"] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(path)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(res.status(), StatusCode::OK, "{path}");
        let bytes = axum::body::to_bytes(res.into_body(), 200_000)
            .await
            .expect("bytes");
        let html = String::from_utf8(bytes.to_vec()).expect("utf8");
        assert!(html.contains("Acme Ops"), "{path}");
        assert!(html.contains("/api/v2/openapi.json"), "{path}");
        if path.ends_with("docs") {
            assert!(html.contains("SwaggerUIBundle"), "{path}");
        } else {
            assert!(html.contains("Redoc.init"), "{path}");
        }
    }
}
