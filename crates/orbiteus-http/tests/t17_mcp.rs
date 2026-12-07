//! T17: MCP tests 1–6 from spec 25.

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

struct UserSeed {
    tenant: Uuid,
    email: String,
}

async fn seed_user(pool: &PgPool, role: Option<&str>) -> UserSeed {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("tenant");
    seed_user_in(pool, tenant, role).await
}

async fn seed_user_in(pool: &PgPool, tenant: Uuid, role: Option<&str>) -> UserSeed {
    let uid = new_id();
    let email = format!("{uid}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'Ada',$4)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").expect("hash"))
    .execute(pool)
    .await
    .expect("user");
    if let Some(role) = role {
        sqlx::query(
            "INSERT INTO kernel_user_roles (tenant_id, user_id, role_code) VALUES ($1,$2,$3)",
        )
        .bind(tenant)
        .bind(uid)
        .bind(role)
        .execute(pool)
        .await
        .expect("role");
    }
    UserSeed { tenant, email }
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
                    serde_json::to_vec(&json!({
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

async fn mint_pat(app: axum::Router, email: &str) -> (String, axum::Router) {
    let (cookies, csrf, app) = login(app, email).await;
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/tokens")
                .header(header::COOKIE, &cookies)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "name": "mcp" })).expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("pat");
    assert_eq!(res.status(), StatusCode::CREATED, "pat");
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .expect("body");
    let v: Value = serde_json::from_slice(&bytes).expect("json");
    (v["token"].as_str().expect("token").to_string(), app)
}

fn parse_rpc(bytes: &[u8], content_type: &str) -> Value {
    if content_type.contains("text/event-stream") {
        let text = String::from_utf8_lossy(bytes);
        let mut last = None;
        for line in text.lines() {
            if let Some(data) = line.strip_prefix("data: ") {
                last = Some(data.to_string());
            }
        }
        serde_json::from_str(last.as_deref().unwrap_or("{}")).expect("sse json")
    } else {
        serde_json::from_slice(bytes).unwrap_or(json!({}))
    }
}

async fn mcp_post(
    app: axum::Router,
    token: Option<&str>,
    session: Option<&str>,
    body: Value,
) -> (StatusCode, Value, Option<String>, axum::Router, String) {
    let mut b = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header(header::HOST, "localhost")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-03-26");
    if let Some(t) = token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    if let Some(s) = session {
        b = b.header("mcp-session-id", s);
    }
    let res = app
        .clone()
        .oneshot(
            b.body(Body::from(serde_json::to_vec(&body).expect("json")))
                .expect("req"),
        )
        .await
        .expect("mcp");
    let status = res.status();
    let session_out = res
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let ctype = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let www = res
        .headers()
        .get(header::WWW_AUTHENTICATE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .expect("body");
    let json = parse_rpc(&bytes, &ctype);
    (status, json, session_out, app, www)
}

async fn session(app: axum::Router, token: &str) -> (String, axum::Router) {
    let (status, body, sid, app, _) = mcp_post(
        app,
        Some(token),
        None,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "t17-client", "version": "0.0.1" }
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let sid = sid.expect("mcp-session-id");
    let name = body
        .pointer("/result/serverInfo/name")
        .or_else(|| body.pointer("/result/server_info/name"))
        .and_then(Value::as_str);
    assert_eq!(name, Some("acme-ops"), "{body}");
    let (status, _, _, app, _) = mcp_post(
        app,
        Some(token),
        Some(&sid),
        json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }),
    )
    .await;
    assert!(
        status.is_success() || status == StatusCode::ACCEPTED,
        "{status}"
    );
    (sid, app)
}

async fn tools_list(app: axum::Router, token: &str, sid: &str) -> (Vec<String>, axum::Router) {
    let (status, body, _, app, _) = mcp_post(
        app,
        Some(token),
        Some(sid),
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let tools = body
        .pointer("/result/tools")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let names: Vec<String> = tools
        .iter()
        .filter_map(|t| t.get("name").and_then(Value::as_str).map(str::to_string))
        .collect();
    (names, app)
}

#[tokio::test]
async fn mcp_unauthenticated_is_401_with_www_authenticate() {
    let app = router(state_with().await);
    let (status, _, _, _, www) = mcp_post(
        app,
        None,
        None,
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(
        www.contains(
            "resource_metadata=\"http://localhost:8080/.well-known/oauth-protected-resource\""
        ),
        "{www}"
    );
}

#[tokio::test]
async fn mcp_tools_list_no_roles_has_no_action_tools() {
    let state = state_with().await;
    let u = seed_user(&state.sqlx, None).await;
    let app = router(state);
    let (token, app) = mint_pat(app, &u.email).await;
    let (sid, app) = session(app, &token).await;
    let (names, _) = tools_list(app, &token, &sid).await;
    assert!(
        names
            .iter()
            .all(|n| n.starts_with("orbiteus__") || n.is_empty()),
        "{names:?}"
    );
    assert!(!names.iter().any(|n| n.starts_with("okmod__")), "{names:?}");
}

#[tokio::test]
async fn mcp_tools_list_hides_action_without_requires() {
    let state = state_with().await;
    let clerk = seed_user(&state.sqlx, Some("okmod.clerk")).await;
    let none = seed_user_in(&state.sqlx, clerk.tenant, None).await;
    let app = router(state);
    let (tok_c, app) = mint_pat(app, &clerk.email).await;
    let (sid_c, app) = session(app, &tok_c).await;
    let (names_c, app) = tools_list(app, &tok_c, &sid_c).await;
    assert!(
        names_c.contains(&"okmod__create_item".into()),
        "{names_c:?}"
    );
    let (tok_n, app) = mint_pat(app, &none.email).await;
    let (sid_n, app) = session(app, &tok_n).await;
    let (names_n, _) = tools_list(app, &tok_n, &sid_n).await;
    assert!(
        !names_n.contains(&"okmod__create_item".into()),
        "{names_n:?}"
    );
}

#[tokio::test]
async fn mcp_tools_call_audit_actor_ai_and_mcp_client() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let u = seed_user(&pool, Some("okmod.clerk")).await;
    let app = router(state);
    let (token, app) = mint_pat(app, &u.email).await;
    let (sid, app) = session(app, &token).await;
    let (status, body, _, _, _) = mcp_post(
        app,
        Some(&token),
        Some(&sid),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "okmod__list_items",
                "arguments": {}
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let err = body.pointer("/result/isError").and_then(Value::as_bool);
    assert_ne!(err, Some(true), "{body}");
    let row: (String, Value) = sqlx::query_as(
        r#"
        SELECT actor, metadata
        FROM kernel_audit_log
        WHERE tenant_id = $1 AND operation = 'action.invoke'
        ORDER BY created_at DESC
        LIMIT 1
        "#,
    )
    .bind(u.tenant)
    .fetch_one(&pool)
    .await
    .expect("audit");
    assert_eq!(row.0, "ai");
    assert_eq!(row.1["mcp_client"]["name"], "t17-client");
}

#[tokio::test]
async fn mcp_confirm_instruction_then_succeeds() {
    let state = state_with().await;
    let u = seed_user(&state.sqlx, Some("okmod.clerk")).await;
    let app = router(state);
    let (token, app) = mint_pat(app, &u.email).await;
    let (sid, app) = session(app, &token).await;
    let (status, body, _, app, _) = mcp_post(
        app,
        Some(&token),
        Some(&sid),
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": { "name": "okmod__confirm_list", "arguments": {} }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let text = body
        .pointer("/result/content/0/text")
        .and_then(Value::as_str)
        .unwrap_or("");
    assert!(text.contains("CONFIRMATION REQUIRED"), "{body}");
    let token_start = text.find("\"confirm_token\": \"").expect("token label");
    let rest = &text[token_start + "\"confirm_token\": \"".len()..];
    let ctok = rest.split('"').next().expect("tok");
    let (status, body, _, _, _) = mcp_post(
        app,
        Some(&token),
        Some(&sid),
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "okmod__confirm_list",
                "arguments": { "confirm_token": ctok }
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let err = body.pointer("/result/isError").and_then(Value::as_bool);
    assert_ne!(err, Some(true), "{body}");
}

#[tokio::test]
async fn mcp_search_objects_respects_own_row_rules() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let clerk = seed_user(&pool, Some("okmod.clerk")).await;
    let own = seed_user_in(&pool, clerk.tenant, Some("okmod.own")).await;
    let app = router(state);
    let (cookies, csrf, app) = login(app, &clerk.email).await;
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/objects/okmod/item")
                .header(header::COOKIE, &cookies)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "number": "MCP-1" })).expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("create");
    assert_eq!(res.status(), StatusCode::CREATED, "create");

    let (tok_own, app) = mint_pat(app, &own.email).await;
    let (sid, app) = session(app, &tok_own).await;
    let (status, body, _, _, _) = mcp_post(
        app,
        Some(&tok_own),
        Some(&sid),
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "orbiteus__search_objects",
                "arguments": { "object": "okmod.item" }
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let text = body
        .pointer("/result/content/0/text")
        .and_then(Value::as_str)
        .unwrap_or("{}");
    let out: Value = serde_json::from_str(text).unwrap_or_else(|_| body.clone());
    let items = out
        .pointer("/items")
        .or_else(|| out.pointer("/result/structuredContent/items"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert!(items.is_empty(), "{out}");
}
