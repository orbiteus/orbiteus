//! T41: kernel LLM loop, allowlist, budget, mock fallback.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Json;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum::routing::post;
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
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
    ]))
    .expect("config")
}

async fn state_with() -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    migrate::run(&sqlx, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    AppState::with_pools(
        Arc::new(test_vars()),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
    )
}

async fn seed_admin(pool: &PgPool, email: &str) -> Uuid {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("tenant");
    let uid = new_id();
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin) VALUES ($1,$2,$3,'Ada',$4,true)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(email)
    .bind(hash_sync("correct-horse").expect("hash"))
    .execute(pool)
    .await
    .expect("user");
    uid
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

async fn login_cookies(app: axum::Router, email: &str) -> (String, String, axum::Router) {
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
    (
        cookie_header(&cookies),
        cookie_value(&cookies, "orb_csrf"),
        app,
    )
}

async fn req(
    app: axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    cookie: &str,
    csrf: Option<&str>,
) -> (StatusCode, Value, axum::Router) {
    let mut b = Request::builder().method(method).uri(uri);
    if !cookie.is_empty() {
        b = b.header(header::COOKIE, cookie);
    }
    if let Some(t) = csrf {
        b = b.header("x-csrf-token", t);
    }
    let body = if let Some(j) = body {
        b = b.header(header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&j).expect("body"))
    } else {
        Body::empty()
    };
    let res = app
        .clone()
        .oneshot(b.body(body).expect("req"))
        .await
        .expect("oneshot");
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1024 * 1024)
        .await
        .expect("bytes");
    let json: Value = if bytes.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&bytes).unwrap_or(json!({ "raw": String::from_utf8_lossy(&bytes) }))
    };
    (status, json, app)
}

async fn wait_run(mut app: axum::Router, cookie: &str, rid: &str) -> (Value, axum::Router) {
    for _ in 0..150 {
        let (st, json, next) = req(
            app,
            "GET",
            &format!("/api/v2/agent-runs/{rid}"),
            None,
            cookie,
            None,
        )
        .await;
        app = next;
        if st == StatusCode::OK {
            let s = json["status"].as_str().unwrap_or("");
            if s == "succeeded" || s == "failed" {
                return (json, app);
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("run {rid} did not finish");
}

async fn spawn_openai() -> String {
    let n = Arc::new(AtomicUsize::new(0));
    let n2 = n.clone();
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(_body): Json<Value>| {
            let n = n2.clone();
            async move {
                let i = n.fetch_add(1, Ordering::SeqCst);
                if i == 0 {
                    Json(json!({
                        "choices": [{
                            "message": {
                                "role": "assistant",
                                "content": null,
                                "tool_calls": [{
                                    "id": "c1",
                                    "type": "function",
                                    "function": {
                                        "name": "orbiteus__list_objects",
                                        "arguments": "{}"
                                    }
                                }]
                            }
                        }],
                        "usage": { "prompt_tokens": 11, "completion_tokens": 4 }
                    }))
                } else {
                    Json(json!({
                        "choices": [{
                            "message": {
                                "role": "assistant",
                                "content": "Listed tenant objects."
                            }
                        }],
                        "usage": { "prompt_tokens": 22, "completion_tokens": 7 }
                    }))
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.ok();
    });
    format!("http://{addr}")
}

async fn spawn_openai_forbidden_tool() -> String {
    let n = Arc::new(AtomicUsize::new(0));
    let n2 = n.clone();
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(_body): Json<Value>| {
            let n = n2.clone();
            async move {
                let i = n.fetch_add(1, Ordering::SeqCst);
                if i == 0 {
                    Json(json!({
                        "choices": [{
                            "message": {
                                "role": "assistant",
                                "tool_calls": [{
                                    "id": "x1",
                                    "type": "function",
                                    "function": {
                                        "name": "okmod__explode",
                                        "arguments": "{}"
                                    }
                                }]
                            }
                        }],
                        "usage": { "prompt_tokens": 3, "completion_tokens": 1 }
                    }))
                } else {
                    Json(json!({
                        "choices": [{
                            "message": { "role": "assistant", "content": "declined write" }
                        }],
                        "usage": { "prompt_tokens": 4, "completion_tokens": 2 }
                    }))
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.ok();
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn no_credential_uses_mock_fallback() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let email = format!("ada-mock-{}@acme.test", new_id());
    let _ = seed_admin(&pool, &email).await;
    let app = router(state);
    let (cookie, csrf, app) = login_cookies(app, &email).await;
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents/assistant/runs",
        Some(json!({ "prompt": "hello" })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    assert_eq!(json["status"], "queued");
    let rid = json["id"].as_str().expect("run id");
    let (run, _) = wait_run(app, &cookie, rid).await;
    assert_eq!(run["status"], "succeeded", "{run}");
    assert!(run["output"].as_str().unwrap_or("").starts_with("(mock)"));
}

#[tokio::test]
async fn openai_compatible_loop_calls_list_objects() {
    let base = spawn_openai().await;
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let email = format!("ada-llm-{}@acme.test", new_id());
    let _ = seed_admin(&pool, &email).await;
    let app = router(state);
    let (cookie, csrf, app) = login_cookies(app, &email).await;
    let (st, json, app) = req(app, "GET", "/api/v2/agents", None, &cookie, None).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    let (st, cred, app) = req(
        app,
        "POST",
        "/api/v2/admin/ai/credentials",
        Some(json!({
            "provider": "openai_compatible",
            "label": "mock",
            "default_model": "test-model",
            "base_url": base,
            "api_key": "sk-test"
        })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{cred}");
    let cid = cred["id"].as_str().expect("id");
    let (st, patched, app) = req(
        app,
        "PATCH",
        "/api/v2/agents/assistant",
        Some(json!({ "credential_id": cid })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{patched}");
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents/assistant/runs",
        Some(json!({ "prompt": "list objects" })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    assert_eq!(json["status"], "queued", "{json}");
    let rid = json["id"].as_str().expect("run id");
    let (run, _app) = wait_run(app, &cookie, rid).await;
    assert_eq!(run["status"], "succeeded", "{run}");
    assert_eq!(run["output"], "Listed tenant objects.");
    assert!(run["tokens_in"].as_i64().unwrap_or(0) >= 11);
    assert!(run["tokens_out"].as_i64().unwrap_or(0) >= 4);
    let msgs = run["messages"].as_array().cloned().unwrap_or_default();
    assert!(
        msgs.iter()
            .any(|m| m["role"] == "tool" && m["content"].as_str().unwrap_or("").contains("items")),
        "{msgs:?}"
    );
}

#[tokio::test]
async fn action_outside_allowlist_is_not_invoked() {
    let base = spawn_openai_forbidden_tool().await;
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let email = format!("ada-deny-{}@acme.test", new_id());
    let _ = seed_admin(&pool, &email).await;
    let app = router(state);
    let (cookie, csrf, app) = login_cookies(app, &email).await;
    let (_, _, app) = req(app, "GET", "/api/v2/agents", None, &cookie, None).await;
    let (_, cred, app) = req(
        app,
        "POST",
        "/api/v2/admin/ai/credentials",
        Some(json!({
            "provider": "openai_compatible",
            "label": "deny",
            "default_model": "test-model",
            "base_url": base,
            "api_key": "sk-test"
        })),
        &cookie,
        Some(&csrf),
    )
    .await;
    let cid = cred["id"].as_str().expect("id");
    let (_, _, app) = req(
        app,
        "PATCH",
        "/api/v2/agents/assistant",
        Some(json!({ "credential_id": cid, "allowed_actions": [] })),
        &cookie,
        Some(&csrf),
    )
    .await;
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents/assistant/runs",
        Some(json!({ "prompt": "write" })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let rid = json["id"].as_str().expect("run");
    let (run, _) = wait_run(app, &cookie, rid).await;
    assert_eq!(run["output"], "declined write");
    let msgs = serde_json::to_string(&run["messages"]).unwrap_or_default();
    assert!(
        msgs.contains("allowlist") || msgs.contains("forbidden"),
        "{msgs}"
    );
}

#[tokio::test]
async fn monthly_budget_blocks_run() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let email = format!("ada-bud-{}@acme.test", new_id());
    let uid = seed_admin(&pool, &email).await;
    let tenant: Uuid = sqlx::query_scalar("SELECT tenant_id FROM kernel_users WHERE id = $1")
        .bind(uid)
        .fetch_one(&pool)
        .await
        .expect("tenant");
    sqlx::query(
        r#"
        INSERT INTO kernel_settings (tenant_id, key, value) VALUES ($1, 'ai.monthly_token_budget', '1'::jsonb)
        "#,
    )
    .bind(tenant)
    .execute(&pool)
    .await
    .expect("budget");
    let agent = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_agents (id, tenant_id, code, name, instructions, is_system)
        VALUES ($1,$2,'budgetor','B','x',false)
        "#,
    )
    .bind(agent)
    .bind(tenant)
    .execute(&pool)
    .await
    .expect("agent");
    sqlx::query(
        r#"
        INSERT INTO kernel_agent_runs
          (id, tenant_id, agent_id, user_id, trigger, status, prompt, tokens_in, tokens_out)
        VALUES ($1,$2,$3,$4,'chat','succeeded','prior', 5, 5)
        "#,
    )
    .bind(new_id())
    .bind(tenant)
    .bind(agent)
    .bind(uid)
    .execute(&pool)
    .await
    .expect("prior");
    let app = router(state);
    let (cookie, csrf, app) = login_cookies(app, &email).await;
    let (_, _, app) = req(app, "GET", "/api/v2/agents", None, &cookie, None).await;
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents/assistant/runs",
        Some(json!({ "prompt": "hi" })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let rid = json["id"].as_str().expect("run");
    let (run, _) = wait_run(app, &cookie, rid).await;
    assert_eq!(run["status"], "failed", "{run}");
    assert!(
        run["error"].as_str().unwrap_or("").contains("budget")
            || run["error"]["code"] == "ai.budget_exceeded"
            || format!("{}", run["error"]).contains("budget"),
        "{run}"
    );
}

async fn spawn_openai_action() -> String {
    let n = Arc::new(AtomicUsize::new(0));
    let n2 = n.clone();
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(_body): Json<Value>| {
            let n = n2.clone();
            async move {
                let i = n.fetch_add(1, Ordering::SeqCst);
                if i == 0 {
                    Json(json!({
                        "choices": [{
                            "message": {
                                "role": "assistant",
                                "tool_calls": [{
                                    "id": "a1",
                                    "type": "function",
                                    "function": {
                                        "name": "okmod__list_items",
                                        "arguments": "{}"
                                    }
                                }]
                            }
                        }],
                        "usage": { "prompt_tokens": 5, "completion_tokens": 2 }
                    }))
                } else {
                    Json(json!({
                        "choices": [{
                            "message": { "role": "assistant", "content": "listed" }
                        }],
                        "usage": { "prompt_tokens": 6, "completion_tokens": 2 }
                    }))
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.ok();
    });
    format!("http://{addr}")
}

async fn state_modules() -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let fixtures = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../orbiteus-modules/tests/fixtures/valid");
    let registry = orbiteus_modules::ModuleRegistry::load(&fixtures, None).expect("reg");
    migrate::run(
        &sqlx,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let mut vars = std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), database_url()),
        ("ORB_REDIS_URL".into(), redis_url()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_ENV".into(), "test".into()),
        ("ORB_RATE_LIMIT_ENABLED".into(), "false".into()),
    ]);
    vars.insert(
        "ORB_MODULES_PATH".into(),
        fixtures.to_string_lossy().into_owned(),
    );
    AppState::with_registry(
        Arc::new(Config::from_map(vars).expect("cfg")),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    )
}

#[tokio::test]
async fn tool_action_is_audited_as_ai() {
    let base = spawn_openai_action().await;
    let state = state_modules().await;
    let pool = state.sqlx.clone();
    let email = format!("ada-aud-{}@acme.test", new_id());
    let uid = seed_admin(&pool, &email).await;
    let tenant: Uuid = sqlx::query_scalar("SELECT tenant_id FROM kernel_users WHERE id = $1")
        .bind(uid)
        .fetch_one(&pool)
        .await
        .expect("t");
    let app = router(state);
    let (cookie, csrf, app) = login_cookies(app, &email).await;
    let (_, _, app) = req(app, "GET", "/api/v2/agents", None, &cookie, None).await;
    let (_, cred, app) = req(
        app,
        "POST",
        "/api/v2/admin/ai/credentials",
        Some(json!({
            "provider": "openai_compatible",
            "label": "audit",
            "default_model": "m",
            "base_url": base,
            "api_key": "sk"
        })),
        &cookie,
        Some(&csrf),
    )
    .await;
    let cid = cred["id"].as_str().expect("id");
    let (_, _, app) = req(
        app,
        "PATCH",
        "/api/v2/agents/assistant",
        Some(json!({
            "credential_id": cid,
            "allowed_actions": ["okmod.list_items"]
        })),
        &cookie,
        Some(&csrf),
    )
    .await;
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents/assistant/runs",
        Some(json!({ "prompt": "list" })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let rid = json["id"].as_str().expect("run");
    let (run, _) = wait_run(app, &cookie, rid).await;
    assert_eq!(run["status"], "succeeded", "{run}");
    let row: (String, Option<String>, Value) = sqlx::query_as(
        r#"
        SELECT actor, action_id, metadata
        FROM kernel_audit_log
        WHERE tenant_id = $1 AND operation = 'action.invoke' AND action_id = 'okmod.list_items'
        ORDER BY created_at DESC
        LIMIT 1
        "#,
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .expect("audit");
    assert_eq!(row.0, "ai");
    assert_eq!(row.1.as_deref(), Some("okmod.list_items"));
    assert_eq!(row.2["agent_run_id"], rid);
}

#[tokio::test]
async fn needs_llm_injects_provider_not_key() {
    let state = state_modules().await;
    let pool = state.sqlx.clone();
    let email = format!("ada-llm-inj-{}@acme.test", new_id());
    let _ = seed_admin(&pool, &email).await;
    let app = router(state);
    let (cookie, csrf, app) = login_cookies(app, &email).await;
    let (_, cred, app) = req(
        app,
        "POST",
        "/api/v2/admin/ai/credentials",
        Some(json!({
            "provider": "openai_compatible",
            "label": "inj",
            "default_model": "m",
            "base_url": "http://127.0.0.1:9",
            "api_key": "sk-never-return"
        })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert!(cred["id"].as_str().is_some(), "{cred}");
    let (st, json, _) = req(
        app,
        "POST",
        "/api/v2/actions/okmod.ping",
        Some(json!({})),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["output"]["pong"], true);
    assert_eq!(json["output"]["llm_provider"], "openai_compatible");
    let dump = format!("{json}");
    assert!(!dump.contains("sk-never-return"), "{dump}");
}
