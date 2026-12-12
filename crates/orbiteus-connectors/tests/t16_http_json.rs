//! T16: http_json pull + call against a local mock server (27.1).

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Router, http::StatusCode};
use orbiteus_connectors::{ConnectorCtx, ConnectorRegistry};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Clone)]
struct Mock {
    pulls: Arc<Mutex<u32>>,
}

#[derive(Deserialize)]
struct PullQ {
    updated_since: Option<String>,
}

async fn pull(
    State(m): State<Mock>,
    Query(q): Query<PullQ>,
    headers: HeaderMap,
) -> (StatusCode, Json<Value>) {
    if headers.get("retry").is_some_and(|v| v == "1") {
        let n = {
            let mut g = m.pulls.lock().expect("lock");
            *g += 1;
            *g
        };
        if n == 1 {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({"error": "slow"})),
            );
        }
    }
    let items = if q.updated_since.as_deref() == Some("c1") {
        json!([])
    } else {
        json!([{ "id": "r1", "number": "N-1" }, { "id": "r2", "number": "N-2" }])
    };
    let next = if q.updated_since.is_none() {
        json!("c1")
    } else {
        Value::Null
    };
    (
        StatusCode::OK,
        Json(json!({ "data": items, "next_cursor": next })),
    )
}

async fn create_return(Json(body): Json<Value>) -> Json<Value> {
    Json(json!({ "ok": true, "echo": body }))
}

async fn stock(Path(sku): Path<String>) -> Json<Value> {
    Json(json!({ "sku": sku, "qty": 4 }))
}

async fn bind() -> (SocketAddr, Mock) {
    let mock = Mock {
        pulls: Arc::new(Mutex::new(0)),
    };
    let app = Router::new()
        .route("/deliveries", get(pull))
        .route("/returns", post(create_return))
        .route("/stock/{sku}", get(stock))
        .with_state(mock.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    (addr, mock)
}

fn ctx(base: String) -> ConnectorCtx {
    let http = orbiteus_connectors::http_client().expect("http");
    ConnectorCtx {
        tenant_id: Uuid::now_v7(),
        instance_id: Uuid::now_v7(),
        instance_name: "erp".into(),
        config: json!({
            "base_url": base,
            "timeout_ms": 5000,
            "resources": {
                "deliveries": {
                    "path": "/deliveries",
                    "cursor_param": "updated_since",
                    "items_field": "data",
                    "next_field": "next_cursor",
                    "page_size_param": "limit",
                    "page_size": 100
                }
            },
            "operations": {
                "create_return": { "method": "POST", "path": "/returns" },
                "stock_level": { "method": "GET", "path": "/stock/{sku}" }
            }
        }),
        secrets: json!({ "auth": { "type": "bearer", "token": "t" } }),
        http,
        request_id: "r".into(),
    }
}

#[tokio::test]
async fn pull_paginates_and_call_fills_path() {
    let (addr, _) = bind().await;
    let base = format!("http://{addr}");
    let c = ConnectorRegistry::product()
        .get("http_json")
        .expect("type")
        .clone();
    let ctx = ctx(base);
    let page = c.pull(&ctx, "deliveries", None).await.expect("page1");
    assert_eq!(page.records.len(), 2);
    assert_eq!(page.next_cursor.as_deref(), Some("c1"));
    let page2 = c
        .pull(&ctx, "deliveries", page.next_cursor)
        .await
        .expect("page2");
    assert!(page2.records.is_empty());
    assert!(page2.next_cursor.is_none());

    let out = c
        .call(&ctx, "stock_level", json!({ "sku": "ABC" }))
        .await
        .expect("call");
    assert_eq!(out["sku"], "ABC");
    let out = c
        .call(&ctx, "create_return", json!({ "doc": "R-1" }))
        .await
        .expect("post");
    assert_eq!(out["ok"], true);
}

#[tokio::test]
async fn ssrf_blocks_metadata_and_file() {
    let c = ConnectorRegistry::product()
        .get("http_json")
        .expect("type")
        .clone();
    let err = c
        .health(&ctx("http://169.254.169.254".into()))
        .await
        .expect_err("metadata");
    assert!(
        err.to_string().contains("blocked")
            || err.to_string().contains("not allowed")
            || err.to_string().contains("invalid")
    );
    let err = c
        .health(&ctx("file:///etc/passwd".into()))
        .await
        .expect_err("file");
    assert!(!err.to_string().is_empty());
}

#[tokio::test]
async fn header_crlf_rejected() {
    let (addr, _) = bind().await;
    let mut cctx = ctx(format!("http://{addr}"));
    cctx.secrets = json!({
        "auth": { "type": "header", "name": "X-A\r\nX-Injected", "value": "1" }
    });
    let c = ConnectorRegistry::product()
        .get("http_json")
        .expect("type")
        .clone();
    let err = c.health(&cctx).await.expect_err("crlf");
    assert!(err.to_string().contains("CR/LF"), "{err}");
}

#[tokio::test]
async fn rustls_provider_is_aws_lc() {
    orbiteus_connectors::install_crypto();
    let want = rustls::crypto::aws_lc_rs::default_provider();
    let got = rustls::crypto::CryptoProvider::get_default().expect("p");
    assert_eq!(want.cipher_suites, got.cipher_suites);
}
