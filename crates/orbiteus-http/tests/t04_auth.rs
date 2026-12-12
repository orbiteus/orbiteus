//! T04: login, cookies, CSRF, rate limit, previous JWT, bcrypt rehash.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::{encode_access, hash_sync, jwt::AccessClaims};
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_store::migrate::{self, MigrationDirs};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn jwt() -> String {
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into()
}

fn jwt_prev() -> String {
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB".into()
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

fn test_vars(extra: &[(&str, &str)]) -> Config {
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
    for (k, v) in extra {
        vars.insert((*k).into(), (*v).into());
    }
    Config::from_map(vars).expect("config")
}

async fn state_with(cfg: Config) -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    migrate::run(&sqlx, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    let db = orbiteus_store::connect_sea(&url, 5).await.expect("sea");
    let redis = connect_redis(&redis_url()).await.expect("redis");
    AppState::with_pools(Arc::new(cfg), db, sqlx, redis)
}

async fn seed_user(pool: &PgPool, email: &str, password_hash: &str, active: bool) -> Uuid {
    let tenant = new_id();
    let slug = format!("t{}", tenant.as_simple());
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(&slug)
        .bind("Acme")
        .execute(pool)
        .await
        .expect("tenant");
    let uid = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, active)
        VALUES ($1,$2,$3,'Anna',$4,$5)
        "#,
    )
    .bind(uid)
    .bind(tenant)
    .bind(email)
    .bind(password_hash)
    .bind(active)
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

async fn json_post(
    app: axum::Router,
    uri: &str,
    body: serde_json::Value,
    cookie: &str,
    csrf: Option<&str>,
) -> (StatusCode, Vec<String>, serde_json::Value, axum::Router) {
    let mut b = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    if !cookie.is_empty() {
        b = b.header(header::COOKIE, cookie);
    }
    if let Some(t) = csrf {
        b = b.header("x-csrf-token", t);
    }
    let req = b
        .body(Body::from(serde_json::to_vec(&body).expect("body")))
        .expect("req");
    let res = app.clone().oneshot(req).await.expect("oneshot");
    let status = res.status();
    let cookies: Vec<String> = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("bytes");
    let json = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
    };
    (status, cookies, json, app)
}

#[tokio::test]
async fn login_ok_sets_cookies_and_me() {
    let state = state_with(test_vars(&[])).await;
    let hash = hash_sync("correct-horse").expect("hash");
    let email = format!("anna-{}@acme.test", new_id());
    seed_user(&state.sqlx, &email, &hash, true).await;
    let app = router(state);
    let (status, cookies, json, app) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "correct-horse"}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["requires_totp"], false);
    assert!(
        cookies
            .iter()
            .any(|c| c.starts_with("orb_at=") && c.contains("HttpOnly"))
    );
    assert!(
        cookies
            .iter()
            .any(|c| c.starts_with("orb_rt=") && c.contains("HttpOnly"))
    );
    assert!(
        cookies
            .iter()
            .any(|c| c.starts_with("orb_csrf=") && !c.to_ascii_lowercase().contains("httponly"))
    );
    let header = cookie_header(&cookies);
    let csrf = cookie_value(&cookies, "orb_csrf");
    let req = Request::builder()
        .uri("/api/v2/auth/me")
        .header(header::COOKIE, &header)
        .body(Body::empty())
        .expect("me");
    let res = app.clone().oneshot(req).await.expect("oneshot");
    assert_eq!(res.status(), StatusCode::OK);
    let (status, _, _, app) = json_post(
        app,
        "/api/v2/auth/logout",
        serde_json::json!({}),
        &header,
        Some(&csrf),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let _ = app;
}

#[tokio::test]
async fn wrong_password_401_and_audit() {
    let state = state_with(test_vars(&[])).await;
    let hash = hash_sync("correct-horse").expect("hash");
    let email = format!("ben-{}@acme.test", new_id());
    let uid = seed_user(&state.sqlx, &email, &hash, true).await;
    let pool = state.sqlx.clone();
    let app = router(state);
    let (status, _, json, _) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "wrong-password"}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(json["code"], "auth.invalid_credentials");
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel_audit_log WHERE operation = 'auth.login_failed' AND user_id = $1 AND outcome = 'denied'",
    )
    .bind(uid)
    .fetch_one(&pool)
    .await
    .expect("audit");
    assert_eq!(n, 1);
}

#[tokio::test]
async fn bcrypt_hash_rehashed_to_argon2id() {
    let state = state_with(test_vars(&[])).await;
    let bcrypt_hash = bcrypt::hash("legacy-pass-12", 4).expect("bcrypt");
    let email = format!("legacy-{}@acme.test", new_id());
    let uid = seed_user(&state.sqlx, &email, &bcrypt_hash, true).await;
    let pool = state.sqlx.clone();
    let app = router(state);
    let (status, _, json, _) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "legacy-pass-12"}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let stored: String = sqlx::query_scalar("SELECT password_hash FROM kernel_users WHERE id = $1")
        .bind(uid)
        .fetch_one(&pool)
        .await
        .expect("hash");
    assert!(stored.starts_with("$argon2id$"), "{stored}");
}

#[tokio::test]
async fn csrf_missing_on_logout_is_403() {
    let state = state_with(test_vars(&[])).await;
    let hash = hash_sync("correct-horse").expect("hash");
    let email = format!("csrf-{}@acme.test", new_id());
    seed_user(&state.sqlx, &email, &hash, true).await;
    let app = router(state);
    let (status, cookies, _, app) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "correct-horse"}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let header = cookie_header(&cookies);
    let (status, _, json, _) = json_post(
        app,
        "/api/v2/auth/logout",
        serde_json::json!({}),
        &header,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json["code"], "auth.csrf");
}

#[tokio::test]
async fn inactive_user_401() {
    let state = state_with(test_vars(&[])).await;
    let hash = hash_sync("correct-horse").expect("hash");
    let email = format!("dead-{}@acme.test", new_id());
    seed_user(&state.sqlx, &email, &hash, false).await;
    let app = router(state);
    let (status, _, json, _) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "correct-horse"}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(json["code"], "auth.unauthenticated");
}

#[tokio::test]
async fn eleventh_login_per_minute_is_429() {
    let state = state_with(test_vars(&[("ORB_RATE_LIMIT_ENABLED", "true")])).await;
    let hash = hash_sync("correct-horse").expect("hash");
    let email = format!("rl-{}@acme.test", new_id());
    seed_user(&state.sqlx, &email, &hash, true).await;
    let app = router(state);
    let mut last = StatusCode::OK;
    let mut last_json = serde_json::Value::Null;
    let id = new_id();
    let b = id.as_bytes();
    let ip = format!("10.{}.{}.{}", b[13], b[14], b[15].max(1));
    for _ in 0..11 {
        let req = Request::builder()
            .method("POST")
            .uri("/api/v2/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-forwarded-for", &ip)
            .body(Body::from(
                serde_json::to_vec(&serde_json::json!({
                    "email": email,
                    "password": "wrong-password"
                }))
                .expect("body"),
            ))
            .expect("req");
        let res = app.clone().oneshot(req).await.expect("oneshot");
        last = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
            .await
            .expect("bytes");
        last_json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS, "{last_json}");
    assert_eq!(last_json["code"], "rate_limit.exceeded");
}

#[tokio::test]
async fn previous_jwt_secret_accepted_only_while_configured() {
    let mut cfg = test_vars(&[("ORB_JWT_SECRET_PREVIOUS", jwt_prev().as_str())]);
    let state = state_with(cfg.clone()).await;
    let hash = hash_sync("correct-horse").expect("hash");
    let email = format!("rot-{}@acme.test", new_id());
    let uid = seed_user(&state.sqlx, &email, &hash, true).await;
    let tenant: Uuid = sqlx::query_scalar("SELECT tenant_id FROM kernel_users WHERE id = $1")
        .bind(uid)
        .fetch_one(&state.sqlx)
        .await
        .expect("tid");
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let prev_cfg = test_vars(&[("ORB_JWT_SECRET", jwt_prev().as_str())]);
    let token = encode_access(
        &prev_cfg,
        &AccessClaims {
            iss: "http://localhost:8080".into(),
            sub: uid,
            tid: tenant,
            sid: None,
            act: "user".into(),
            iat: now,
            exp: now + 900,
            jti: new_id(),
            cid: None,
        },
    )
    .expect("jwt");
    let app = router(state);
    let req = Request::builder()
        .uri("/api/v2/auth/me")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .expect("req");
    let res = app.clone().oneshot(req).await.expect("oneshot");
    assert_eq!(res.status(), StatusCode::OK);

    cfg.jwt_secret_previous = None;
    // Rebuild state without previous using env map.
    let state2 = state_with(test_vars(&[])).await;
    let app2 = router(state2);
    let req = Request::builder()
        .uri("/api/v2/auth/me")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .expect("req");
    let res = app2.oneshot(req).await.expect("oneshot");
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn change_password_then_old_fails() {
    let state = state_with(test_vars(&[])).await;
    let hash = hash_sync("correct-horse").expect("hash");
    let email = format!("pw-{}@acme.test", new_id());
    seed_user(&state.sqlx, &email, &hash, true).await;
    let app = router(state);
    let (status, cookies, _, app) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "correct-horse"}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let header = cookie_header(&cookies);
    let csrf = cookie_value(&cookies, "orb_csrf");
    let (status, _, _, app) = json_post(
        app,
        "/api/v2/auth/password",
        serde_json::json!({
            "current_password": "correct-horse",
            "new_password": "new-correct-12"
        }),
        &header,
        Some(&csrf),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, json, _) = json_post(
        app,
        "/api/v2/auth/login",
        serde_json::json!({"email": email, "password": "correct-horse"}),
        "",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{json}");
}
