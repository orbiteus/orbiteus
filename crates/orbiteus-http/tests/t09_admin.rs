//! T09: admin users/roles/settings; deactivate revokes sessions; role cache.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_rbac::RoleCache;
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
    body: Option<serde_json::Value>,
    cookie: &str,
    csrf: Option<&str>,
) -> (StatusCode, serde_json::Value, axum::Router) {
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
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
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
async fn admin_users_roles_settings_and_deactivate() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let email = format!("ada-{}@acme.test", new_id());
    let admin_id = seed_admin(&pool, &email).await;
    let cache = state.role_cache.clone();
    let tenant: Uuid = sqlx::query_scalar("SELECT tenant_id FROM kernel_users WHERE id=$1")
        .bind(admin_id)
        .fetch_one(&pool)
        .await
        .expect("tid");
    let app = router(state);
    let (cookie, csrf, app) = login_cookies(app, &email).await;

    let (st, json, app) = req(app, "GET", "/api/v2/admin/roles", None, &cookie, None).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert!(json.to_string().contains("kernel.admin"), "{json}");

    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/admin/users",
        Some(serde_json::json!({
            "email": format!("ben-{}@acme.test", new_id()),
            "name": "Ben",
            "password": "correct-horse",
            "roles": ["kernel.admin"]
        })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let ben: Uuid = json["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(json["roles"][0], "kernel.admin");

    let _ = cache.get(tenant, ben).await.expect("cache");
    let (st, json, app) = req(
        app,
        "PUT",
        &format!("/api/v2/admin/users/{ben}/roles"),
        Some(serde_json::json!({"roles": []})),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["roles"], serde_json::json!([]));
    let roles = cache.get(tenant, ben).await.expect("reload");
    assert!(roles.is_empty(), "{roles:?}");

    let (st, json, app) = req(
        app,
        "PUT",
        "/api/v2/admin/settings/audit.retention_days",
        Some(serde_json::json!({"value": 90})),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");

    let (st, json, app) = req(
        app,
        "PUT",
        "/api/v2/admin/settings/nope",
        Some(serde_json::json!({"value": 1})),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{json}");

    sqlx::query(
        "INSERT INTO kernel_api_tokens (id, tenant_id, user_id, name, prefix, token_hash) VALUES ($1,$2,$3,'t','orb_pat_xxxx',$4)",
    )
    .bind(new_id())
    .bind(tenant)
    .bind(ben)
    .bind(format!("h-{}", new_id()))
    .execute(&pool)
    .await
    .expect("pat");
    let (st, json, app) = req(
        app,
        "PATCH",
        &format!("/api/v2/admin/users/{ben}"),
        Some(serde_json::json!({"active": false})),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    let open: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel_api_tokens WHERE user_id=$1 AND revoked_at IS NULL",
    )
    .bind(ben)
    .fetch_one(&pool)
    .await
    .expect("tok");
    assert_eq!(open, 0);
    let (st, json, _) = req(
        app,
        "PATCH",
        &format!("/api/v2/admin/users/{admin_id}"),
        Some(serde_json::json!({"active": false})),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
}

#[tokio::test]
async fn non_admin_forbidden() {
    let state = state_with().await;
    let email = format!("clerk-{}@acme.test", new_id());
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&state.sqlx)
        .await
        .expect("t");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'C',$4)",
    )
    .bind(new_id())
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").expect("h"))
    .execute(&state.sqlx)
    .await
    .expect("u");
    let app = router(state);
    let (cookie, _, app) = login_cookies(app, &email).await;
    let (st, json, _) = req(app, "GET", "/api/v2/admin/roles", None, &cookie, None).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{json}");
    assert_eq!(json["code"], "rbac.forbidden");
}

#[tokio::test]
async fn redis_pubsub_invalidates_other_cache() {
    let state = state_with().await;
    let cache_a = state.role_cache.clone();
    cache_a.spawn_subscriber(redis_url());
    let cache_b = Arc::new(RoleCache::new(
        state.sqlx.clone(),
        state.redis.clone(),
        state.policies.clone(),
    ));
    let pool = state.sqlx.clone();
    let email = format!("pub-{}@acme.test", new_id());
    let uid = seed_admin(&pool, &email).await;
    let tenant: Uuid = sqlx::query_scalar("SELECT tenant_id FROM kernel_users WHERE id=$1")
        .bind(uid)
        .fetch_one(&pool)
        .await
        .expect("tid");
    sqlx::query(
        "INSERT INTO kernel_user_roles (tenant_id, user_id, role_code) VALUES ($1,$2,'kernel.admin')",
    )
    .bind(tenant)
    .bind(uid)
    .execute(&pool)
    .await
    .expect("role");
    let loaded = cache_a.get(tenant, uid).await.expect("load");
    assert_eq!(loaded, vec!["kernel.admin".to_string()]);
    sqlx::query("DELETE FROM kernel_user_roles WHERE user_id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .expect("del");
    let stale = cache_a.get(tenant, uid).await.expect("stale");
    assert_eq!(stale, vec!["kernel.admin".to_string()]);
    cache_b.invalidate(tenant, uid).await.expect("pub");
    let mut fresh = stale;
    for _ in 0..40 {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        fresh = cache_a.get(tenant, uid).await.expect("reload");
        if fresh.is_empty() {
            break;
        }
    }
    assert!(fresh.is_empty(), "subscriber did not evict: {fresh:?}");
}

#[tokio::test]
async fn agent_crud_and_system_agent_protected() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let email = format!("ada-ag-{}@acme.test", new_id());
    let _ = seed_admin(&pool, &email).await;
    let app = router(state);
    let (cookie, csrf, app) = login_cookies(app, &email).await;

    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents",
        Some(serde_json::json!({
            "code": "support",
            "name": "Support",
            "instructions": "Be brief."
        })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    assert_eq!(json["code"], "support");

    let (st, json, app) = req(
        app,
        "PATCH",
        "/api/v2/agents/support",
        Some(serde_json::json!({ "name": "Support desk", "active": false })),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["name"], "Support desk");
    assert_eq!(json["active"], false);

    let (st, json, app) = req(app, "GET", "/api/v2/agents", None, &cookie, None).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    let items = json["items"].as_array().expect("items");
    assert!(items.iter().any(|a| a["code"] == "support"));

    let (st, _, app) = req(
        app,
        "DELETE",
        "/api/v2/agents/support",
        None,
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);

    let (st, json, _) = req(
        app,
        "DELETE",
        "/api/v2/agents/assistant",
        None,
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{json}");
}
