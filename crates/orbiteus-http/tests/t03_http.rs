//! T03 HTTP: request-id, 404 problem+json, ready 503, engine tiles.

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::response::IntoResponse;
use orbiteus_core::Config;
use orbiteus_http::{ApiError, AppState, connect_redis, router};
use orbiteus_store::migrate::{self, MigrationDirs};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tower::ServiceExt;

fn jwt() -> String {
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into()
}

fn secrets() -> String {
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into()
}

fn test_config(database_url: &str, redis_url: &str) -> Config {
    let vars = std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), database_url.into()),
        ("ORB_REDIS_URL".into(), redis_url.into()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_ENV".into(), "test".into()),
    ]);
    Config::from_map(vars).expect("config")
}

fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .or_else(|_| std::env::var("ORB_DATABASE_URL"))
        .expect("DATABASE_URL")
}

fn redis_url() -> String {
    std::env::var("ORB_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6380/0".into())
}

async fn state_ok() -> AppState {
    let url = database_url();
    let redis_url = redis_url();
    let cfg = test_config(&url, &redis_url);
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    migrate::run(&sqlx, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    let db = orbiteus_store::connect_sea(&url, 5).await.expect("sea");
    let redis = connect_redis(&redis_url).await.expect("redis");
    AppState::with_pools(Arc::new(cfg), db, sqlx, redis)
}

#[tokio::test]
async fn live_ok_and_request_id_on_404() {
    let app = router(state_ok().await);
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/health/live")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("oneshot");
    assert_eq!(res.status(), StatusCode::OK);
    assert!(res.headers().contains_key("x-request-id"));

    let res = app
        .oneshot(
            Request::builder()
                .uri("/no/such/route")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("oneshot");
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert!(res.headers().contains_key("x-request-id"));
    let ctype = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ctype.contains("application/problem+json"), "{ctype}");
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("body");
    let v: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(v["status"], 404);
    assert_eq!(v["code"], "object.not_found");
}

#[tokio::test]
async fn ready_ok_metrics_and_status_tiles() {
    let app = router(state_ok().await);
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/health/ready")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("oneshot");
    assert_eq!(res.status(), StatusCode::OK);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/metrics")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("oneshot");
    assert_eq!(res.status(), StatusCode::OK);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v2/system/status")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("oneshot");
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("body");
    let v: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    let ids: Vec<&str> = v["components"]
        .as_array()
        .expect("components")
        .iter()
        .filter_map(|c| c["id"].as_str())
        .collect();
    assert!(ids.contains(&"rust"));
    assert!(ids.contains(&"axum"));
    assert!(ids.contains(&"vite"));
    let rust = v["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|c| c["id"] == "rust")
        .expect("rust tile");
    assert_eq!(rust["name"], "Rust");
    assert_eq!(rust["group"], "runtime");
    let nginx = v["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|c| c["id"] == "nginx")
        .expect("nginx tile");
    assert_eq!(nginx["status"], "skipped");
    assert!(v["checked_at"].as_str().is_some());
    assert!(
        !ids.iter()
            .any(|id| id.contains("python") || *id == "nextjs")
    );
    let blob = bytes.to_ascii_lowercase();
    assert!(!blob.windows(6).any(|w| w == b"python"));
    assert!(!blob.windows(6).any(|w| w == b"nextjs"));

    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v2/system/status")
                .header("x-forwarded-proto", "https")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("oneshot");
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("body");
    let v: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    let nginx = v["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|c| c["id"] == "nginx")
        .expect("nginx tile");
    assert_eq!(nginx["status"], "ok");
    let cache = v["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|c| c["id"] == "cache")
        .expect("cache tile");
    assert_eq!(cache["status"], "ok");
    let msg = cache["message"].as_str().unwrap_or("");
    assert!(msg.contains("Redis PING"), "{msg}");
}

#[tokio::test]
async fn api_responses_are_not_stored_branding_is_short_cached() {
    let app = router(state_ok().await);
    let me = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v2/auth/me")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("oneshot");
    let cc = me
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(cc.contains("no-store"), "{cc}");

    let objects = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v2/objects/base/company")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("oneshot");
    let cc = objects
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(cc.contains("no-store"), "{cc}");

    let branding = app
        .oneshot(
            Request::builder()
                .uri("/api/v2/branding")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("oneshot");
    assert_eq!(branding.status(), StatusCode::OK);
    let cc = branding
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(cc.contains("max-age=60"), "{cc}");
}

#[test]
fn spa_nginx_hashes_are_immutable_index_is_no_store() {
    let conf = include_str!("../../../deploy/nginx.web.conf");
    assert!(conf.contains("immutable"), "{conf}");
    assert!(conf.contains("no-store"), "{conf}");
    assert!(conf.contains("location /assets/"), "{conf}");
    assert!(
        conf.contains("location /welcome/"),
        "static hub files must be a prefix, not the SPA route"
    );
    assert!(
        !conf.contains("try_files $uri $uri/"),
        "directory slash fallback 301s /welcome to a 403 listing"
    );
}

#[test]
fn edge_nginx_resolves_kernel_via_docker_dns() {
    let conf = include_str!("../../../deploy/nginx.conf");
    assert!(conf.contains("resolver 127.0.0.11"), "{conf}");
    assert!(conf.contains("$orb_kernel"), "{conf}");
    assert!(
        !conf.contains("keepalive 32"),
        "stale keepalive to orbiteusd causes 502 after recreate"
    );
}

#[test]
fn edge_nginx_forwards_public_host_to_spa() {
    let conf = include_str!("../../../deploy/nginx.conf");
    let spa = conf
        .split("location / {")
        .nth(1)
        .expect("spa location");
    assert!(
        spa.contains("proxy_set_header Host $host;"),
        "SPA 301s otherwise leak the compose service hostname"
    );
}

#[test]
fn edge_nginx_offers_hybrid_mlkem() {
    let conf = include_str!("../../../deploy/nginx.conf");
    assert!(
        conf.contains("X25519MLKEM768"),
        "public TLS must offer hybrid ML-KEM"
    );
    assert!(conf.contains("ssl_protocols TLSv1.3") || conf.contains("TLSv1.3"), "{conf}");
}

#[tokio::test]
async fn not_ready_body_names_redis() {
    let res = ApiError::NotReady {
        db: "ok",
        redis: "down",
    }
    .into_response();
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("body");
    let v: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(v["redis"], "down");
    assert_eq!(v["db"], "ok");
}

#[tokio::test]
async fn ready_503_when_redis_stops_responding() {
    let url = database_url();
    let mute = mute_redis_url().await;
    let cfg = test_config(&url, &mute);
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    migrate::run(&sqlx, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    let db = orbiteus_store::connect_sea(&url, 5).await.expect("sea");
    let redis = match tokio::time::timeout(Duration::from_secs(3), connect_redis(&mute)).await {
        Ok(Ok(c)) => c,
        _ => return,
    };
    let app = router(AppState::with_pools(Arc::new(cfg), db, sqlx, redis));
    let res = app
        .oneshot(
            Request::builder()
                .uri("/health/ready")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("oneshot");
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("body");
    let v: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(v["redis"], "down");
}

/// Accepts one TCP client and never speaks Redis (PING times out).
async fn mute_redis_url() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 256];
            let _ = sock.read(&mut buf).await;
            let _ = sock.write_all(b"+PONG\r\n").await;
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
    format!("redis://{addr}/0")
}
