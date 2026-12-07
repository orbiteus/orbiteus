//! T23 recipe step 9: clerk vs manager; confirm create_erp_return.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::{Value, json};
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

async fn seed_user(pool: &PgPool, role: &str) -> (Uuid, String) {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("t");
    let uid = new_id();
    let email = format!("{uid}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'Ada',$4)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").expect("h"))
    .execute(pool)
    .await
    .expect("u");
    sqlx::query("INSERT INTO kernel_user_roles (tenant_id, user_id, role_code) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(uid)
        .bind(role)
        .execute(pool)
        .await
        .expect("role");
    (tenant, email)
}

fn cookie_hdr(res: &axum::http::Response<Body>) -> (String, String) {
    let set: Vec<String> = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let cookie = set
        .iter()
        .filter_map(|c| c.split(';').next())
        .collect::<Vec<_>>()
        .join("; ");
    let csrf = set
        .iter()
        .find_map(|c| {
            c.split(';')
                .next()?
                .strip_prefix("orb_csrf=")
                .map(str::to_string)
        })
        .unwrap_or_default();
    (cookie, csrf)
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
                    serde_json::to_vec(&json!({ "email": email, "password": "correct-horse" }))
                        .expect("j"),
                ))
                .expect("r"),
        )
        .await
        .expect("login");
    assert_eq!(res.status(), StatusCode::OK);
    let (c, t) = cookie_hdr(&res);
    (c, t, app)
}

async fn post_action(
    app: axum::Router,
    cookie: &str,
    csrf: &str,
    id: &str,
    body: Value,
) -> (StatusCode, Value, axum::Router) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v2/actions/{id}"))
                .header(header::COOKIE, cookie)
                .header("x-csrf-token", csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&body).expect("j")))
                .expect("r"),
        )
        .await
        .expect("act");
    let st = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 256 * 1024)
        .await
        .expect("b");
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (st, json, app)
}

#[tokio::test]
async fn clerk_query_ok_create_erp_forbidden_manager_confirms() {
    let st = state().await;
    let pool = st.sqlx.clone();
    let (tenant, clerk_email) = seed_user(&pool, "inbound.clerk").await;
    let uid = new_id();
    let mgr_email = format!("{uid}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'Mgr',$4)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&mgr_email)
    .bind(hash_sync("correct-horse").expect("h"))
    .execute(&pool)
    .await
    .expect("mgr");
    sqlx::query(
        "INSERT INTO kernel_user_roles (tenant_id, user_id, role_code) VALUES ($1,$2,'inbound.manager')",
    )
    .bind(tenant)
    .bind(uid)
    .execute(&pool)
    .await
    .expect("role");

    let sid = new_id();
    sqlx::query(
        "INSERT INTO m_inbound_supplier (id, tenant_id, name) VALUES ($1,$2,'Acme Supply')",
    )
    .bind(sid)
    .bind(tenant)
    .execute(&pool)
    .await
    .expect("sup");
    let did = new_id();
    sqlx::query(
        "INSERT INTO m_inbound_delivery (id, tenant_id, number, supplier_id, received_on, status) VALUES ($1,$2,'GR-1',$3,'2026-01-15','received')",
    )
    .bind(did)
    .bind(tenant)
    .bind(sid)
    .execute(&pool)
    .await
    .expect("del");
    sqlx::query(
        "INSERT INTO m_inbound_shortage (id, tenant_id, delivery_id, supplier_id, received_on, sku, expected_qty, missing_qty) VALUES ($1,$2,$3,$4,'2026-01-15','SKU-1',10,2)",
    )
    .bind(new_id())
    .bind(tenant)
    .bind(did)
    .bind(sid)
    .execute(&pool)
    .await
    .expect("sh");

    let app = router(st);
    let (cookie, csrf, app) = login(app, &clerk_email).await;
    let (st_code, json, app) = post_action(
        app,
        &cookie,
        &csrf,
        "inbound.query_shortages",
        json!({ "input": { "date": "2026-01-15" } }),
    )
    .await;
    assert_eq!(st_code, StatusCode::OK, "{json}");
    assert!(json["output"]["total"].as_i64().unwrap_or(0) >= 1);

    let (st_code, json, app) = post_action(
        app,
        &cookie,
        &csrf,
        "inbound.create_erp_return",
        json!({ "input": { "supplier_id": sid, "lines": [{ "sku": "SKU-1", "qty": "2" }] } }),
    )
    .await;
    assert_eq!(st_code, StatusCode::FORBIDDEN, "{json}");

    let (cookie, csrf, app) = login(app, &mgr_email).await;
    let (st_code, json, app) = post_action(
        app,
        &cookie,
        &csrf,
        "inbound.create_erp_return",
        json!({ "input": { "supplier_id": sid, "lines": [{ "sku": "SKU-1", "qty": "2" }] } }),
    )
    .await;
    assert_eq!(st_code, StatusCode::CONFLICT, "{json}");
    let token = json["confirm_token"].as_str().unwrap().to_string();
    let (st_code, json, _) = post_action(
        app,
        &cookie,
        &csrf,
        "inbound.create_erp_return",
        json!({
            "input": { "supplier_id": sid, "lines": [{ "sku": "SKU-1", "qty": "2" }] },
            "confirm_token": token
        }),
    )
    .await;
    assert_eq!(st_code, StatusCode::OK, "{json}");
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel_outbox WHERE tenant_id = $1 AND kind = 'connector.call'",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .expect("ob");
    assert!(n >= 1);
}

#[tokio::test]
async fn mcp_manager_sees_inbound_tools() {
    let st = state().await;
    let pool = st.sqlx.clone();
    let (_, email) = seed_user(&pool, "inbound.manager").await;
    let app = router(st);
    let (cookie, csrf, app) = login(app, &email).await;
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/tokens")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "name": "mcp" })).expect("j"),
                ))
                .expect("r"),
        )
        .await
        .expect("pat");
    assert_eq!(res.status(), StatusCode::CREATED);
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("b");
    let v: Value = serde_json::from_slice(&bytes).expect("json");
    let token = v["token"].as_str().unwrap().to_string();

    let init = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header(header::HOST, "localhost")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .header("mcp-protocol-version", "2025-03-26")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "initialize",
                        "params": {
                            "protocolVersion": "2025-03-26",
                            "capabilities": {},
                            "clientInfo": { "name": "test", "version": "0" }
                        }
                    }))
                    .expect("j"),
                ))
                .expect("r"),
        )
        .await
        .expect("init");
    assert_eq!(init.status(), StatusCode::OK);
    let sid = init
        .headers()
        .get("mcp-session-id")
        .and_then(|h| h.to_str().ok())
        .unwrap()
        .to_string();
    let list = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header(header::HOST, "localhost")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .header("mcp-protocol-version", "2025-03-26")
                .header("mcp-session-id", &sid)
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "jsonrpc": "2.0",
                        "id": 2,
                        "method": "tools/list",
                        "params": {}
                    }))
                    .expect("j"),
                ))
                .expect("r"),
        )
        .await
        .expect("list");
    assert_eq!(list.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(list.into_body(), usize::MAX)
        .await
        .expect("b");
    let text = String::from_utf8_lossy(&bytes);
    let json: Value = if text.contains("data: ") {
        let data = text
            .lines()
            .rev()
            .find_map(|l| l.strip_prefix("data: "))
            .unwrap_or("{}");
        serde_json::from_str(data).unwrap_or(Value::Null)
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    let tools = json["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    for n in [
        "inbound__query_shortages",
        "inbound__draft_return_proposals",
        "inbound__email_shortage_report",
        "inbound__create_erp_return",
    ] {
        assert!(names.contains(&n), "missing {n} in {names:?}");
    }
}
