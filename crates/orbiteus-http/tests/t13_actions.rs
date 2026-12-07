//! T13: actions 1–4 from spec 24; 21.9 missing permission; action-runs list.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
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

async fn seed_user(pool: &PgPool, superadmin: bool, role: Option<&str>) -> UserSeed {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("tenant");
    seed_user_in(pool, tenant, superadmin, role).await
}

async fn seed_user_in(
    pool: &PgPool,
    tenant: Uuid,
    superadmin: bool,
    role: Option<&str>,
) -> UserSeed {
    let uid = new_id();
    let email = format!("{uid}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin) VALUES ($1,$2,$3,'Ada',$4,$5)",
    )
    .bind(uid)
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").expect("hash"))
    .bind(superadmin)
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
                    serde_json::to_vec(&serde_json::json!({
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

async fn send(
    app: axum::Router,
    method: &str,
    uri: &str,
    cookies: &str,
    csrf: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value, axum::Router) {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::COOKIE, cookies);
    if method != "GET" && method != "HEAD" {
        b = b.header("x-csrf-token", csrf);
    }
    if body.is_some() {
        b = b.header(header::CONTENT_TYPE, "application/json");
    }
    let req = b
        .body(Body::from(
            body.map(|v| serde_json::to_vec(&v).expect("json"))
                .unwrap_or_default(),
        ))
        .expect("req");
    let res = app.clone().oneshot(req).await.expect("res");
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1_000_000)
        .await
        .expect("bytes");
    let json = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
    };
    (status, json, app)
}

#[tokio::test]
async fn actions_permission_validation_search_confirm_and_runs() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let admin = seed_user(&pool, true, None).await;
    let none = seed_user(&pool, false, None).await;
    let owner_a = seed_user(&pool, false, Some("okmod.own")).await;
    let owner_b = seed_user_in(&pool, owner_a.tenant, false, Some("okmod.own")).await;
    let app = router(state);

    let (nc, ncsrf, app) = login(app, &none.email).await;
    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/actions/okmod.list_items",
        &nc,
        &ncsrf,
        Some(serde_json::json!({"input": {}})),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{json}");
    assert_eq!(json["code"], "rbac.forbidden");
    let denied: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_audit_log WHERE operation = 'action.invoke' AND outcome = 'denied'",
    )
    .fetch_one(&pool)
    .await
    .expect("denied");
    assert!(denied >= 1);

    let (ac, csrf, app) = login(app, &admin.email).await;
    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/actions/okmod.get_item",
        &ac,
        &csrf,
        Some(serde_json::json!({"input": {}})),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["code"], "validation.failed");
    let errors = json["errors"].as_array().expect("errors");
    assert!(!errors.is_empty(), "{json}");
    assert!(
        errors
            .iter()
            .any(|e| e.get("pointer").is_some() && e.get("message").is_some()),
        "{json}"
    );
    let inv_err: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_audit_log WHERE tenant_id = $1 AND operation = 'action.invoke' AND outcome = 'error'",
    )
    .bind(admin.tenant)
    .fetch_one(&pool)
    .await
    .expect("422 audit");
    assert!(inv_err >= 1, "validation must write action.invoke error");

    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/objects/okmod/item",
        &ac,
        &csrf,
        Some(serde_json::json!({"number": "ACT-1"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");

    let (oa, oacsrf, app) = login(app, &owner_a.email).await;
    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/objects/okmod/item",
        &oa,
        &oacsrf,
        Some(serde_json::json!({"number": "OWN-ACT"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/actions/okmod.list_items",
        &oa,
        &oacsrf,
        Some(serde_json::json!({"input": {}})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["output"]["total"], 1);
    let (ob, obcsrf, app) = login(app, &owner_b.email).await;
    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/actions/okmod.list_items",
        &ob,
        &obcsrf,
        Some(serde_json::json!({"input": {}})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["output"]["total"], 0);

    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/actions/okmod.confirm_list",
        &oa,
        &oacsrf,
        Some(serde_json::json!({"input": {}})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{json}");
    assert_eq!(json["code"], "action.confirmation_required");
    let token = json["confirm_token"].as_str().unwrap().to_string();
    let run_id = json["run_id"].as_str().unwrap().to_string();
    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/actions/okmod.confirm_list",
        &oa,
        &oacsrf,
        Some(serde_json::json!({"input": {}, "confirm_token": token})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["run_id"], run_id);
    assert_eq!(json["status"], "succeeded");
    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/actions/okmod.confirm_list",
        &oa,
        &oacsrf,
        Some(serde_json::json!({"input": {}, "confirm_token": token})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{json}");
    assert_eq!(json["code"], "action.confirmation_mismatch");

    let (st, json, app) = send(app, "GET", "/api/v2/actions", &oa, &oacsrf, None).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    let ids: Vec<&str> = json["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["id"].as_str())
        .collect();
    assert!(ids.contains(&"okmod.list_items"));
    let (st, json, app) = send(app, "GET", "/api/v2/actions", &nc, &ncsrf, None).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert!(json["items"].as_array().unwrap().is_empty(), "{json}");

    let (st, json, app) = send(app, "GET", "/api/v2/action-runs", &oa, &oacsrf, None).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert!(!json["items"].as_array().unwrap().is_empty());
    let (st, json, app) = send(
        app,
        "GET",
        "/api/v2/action-runs?all=true",
        &oa,
        &oacsrf,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{json}");

    let (ac2, csrf2, app) = login(app, &admin.email).await;
    let (st, json, _) = send(
        app,
        "POST",
        "/api/v2/actions/okmod.timeout_probe",
        &ac2,
        &csrf2,
        Some(serde_json::json!({"input": {}})),
    )
    .await;
    assert_eq!(st, StatusCode::GATEWAY_TIMEOUT, "{json}");
    assert_eq!(json["code"], "action.timeout");
    let failed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_action_runs WHERE tenant_id = $1 AND action_id = 'okmod.timeout_probe' AND status = 'failed'",
    )
    .bind(admin.tenant)
    .fetch_one(&pool)
    .await
    .expect("timeout run");
    assert_eq!(failed, 1);
    let _ = (none.tenant, owner_b.email);
}

#[tokio::test]
async fn search_action_honours_q() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let admin = seed_user(&pool, true, None).await;
    let app = router(state);
    let (ac, csrf, app) = login(app, &admin.email).await;
    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/objects/okmod/item",
        &ac,
        &csrf,
        Some(serde_json::json!({"number": "QFIND-1"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let (st, json, app) = send(
        app,
        "POST",
        "/api/v2/objects/okmod/item",
        &ac,
        &csrf,
        Some(serde_json::json!({"number": "OTHER-9"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let (st, json, _) = send(
        app,
        "POST",
        "/api/v2/actions/okmod.list_items",
        &ac,
        &csrf,
        Some(serde_json::json!({"input": {"q": "QFIND"}})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    let items = json["output"]["items"].as_array().expect("items");
    assert!(
        items.iter().any(|i| i["number"] == "QFIND-1"),
        "{json}"
    );
    assert!(
        items.iter().all(|i| i["number"] != "OTHER-9"),
        "{json}"
    );
}

#[tokio::test]
async fn action_idempotency_key_replays() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let admin = seed_user(&pool, true, None).await;
    let app = router(state);
    let (ac, csrf, app) = login(app, &admin.email).await;
    let req = || {
        Request::builder()
            .method("POST")
            .uri("/api/v2/actions/okmod.list_items")
            .header(header::COOKIE, &ac)
            .header("x-csrf-token", &csrf)
            .header(header::CONTENT_TYPE, "application/json")
            .header("idempotency-key", "act-key-1")
            .body(Body::from(serde_json::json!({"input": {}}).to_string()))
            .expect("r")
    };
    let res1 = app.clone().oneshot(req()).await.expect("1");
    assert_eq!(res1.status(), StatusCode::OK);
    let res2 = app.oneshot(req()).await.expect("2");
    assert_eq!(res2.status(), StatusCode::OK);
    assert_eq!(
        res2.headers()
            .get("idempotent-replayed")
            .and_then(|v| v.to_str().ok()),
        Some("true")
    );
}
