//! T07: personal access tokens.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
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
    AppState {
        cfg: Arc::new(test_vars()),
        db: orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        redis: connect_redis(&redis_url()).await.expect("redis"),
    }
}

async fn seed_user(pool: &PgPool, email: &str) {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("tenant");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'Anna',$4)",
    )
    .bind(new_id())
    .bind(tenant)
    .bind(email)
    .bind(hash_sync("correct-horse").expect("hash"))
    .execute(pool)
    .await
    .expect("user");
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

async fn json_req(
    app: axum::Router,
    method: &str,
    uri: &str,
    body: Option<serde_json::Value>,
    cookie: &str,
    csrf: Option<&str>,
    bearer: Option<&str>,
) -> (StatusCode, serde_json::Value, axum::Router) {
    let mut b = Request::builder().method(method).uri(uri);
    if !cookie.is_empty() {
        b = b.header(header::COOKIE, cookie);
    }
    if let Some(t) = csrf {
        b = b.header("x-csrf-token", t);
    }
    if let Some(tok) = bearer {
        b = b.header(header::AUTHORIZATION, format!("Bearer {tok}"));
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
async fn pat_shown_once_cookie_only_and_revoke() {
    let state = state_with().await;
    let email = format!("pat-{}@acme.test", new_id());
    seed_user(&state.sqlx, &email).await;
    let app = router(state);
    let b = Request::builder()
        .method("POST")
        .uri("/api/v2/auth/login")
        .header(header::CONTENT_TYPE, "application/json");
    let res = app
        .clone()
        .oneshot(
            b.body(Body::from(
                serde_json::to_vec(&serde_json::json!({
                    "email": email,
                    "password": "correct-horse"
                }))
                .expect("json"),
            ))
            .expect("req"),
        )
        .await
        .expect("oneshot");
    let cookies: Vec<String> = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let header_c = cookie_header(&cookies);
    let csrf = cookie_value(&cookies, "orb_csrf");

    let (status, created, app) = json_req(
        app,
        "POST",
        "/api/v2/auth/tokens",
        Some(serde_json::json!({"name": "Claude desktop", "expires_in_days": 90})),
        &header_c,
        Some(&csrf),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let token = created["token"].as_str().expect("token").to_string();
    assert!(token.starts_with("orb_pat_"));
    assert_eq!(token.len(), 8 + 43);
    let prefix = created["prefix"].as_str().expect("prefix");
    assert_eq!(prefix, &token[..12]);
    let id: Uuid = created["id"].as_str().unwrap().parse().expect("id");

    let (status, list, app) = json_req(
        app,
        "GET",
        "/api/v2/auth/tokens",
        None,
        &header_c,
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let blob = list.to_string();
    assert!(!blob.contains(&token[12..]));
    assert!(blob.contains(prefix));

    let (status, me, app) =
        json_req(app, "GET", "/api/v2/auth/me", None, "", None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["email"], email);

    let (status, json, app) = json_req(
        app,
        "POST",
        "/api/v2/auth/tokens",
        Some(serde_json::json!({"name": "nope"})),
        "",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{json}");

    let (status, _, app) = json_req(
        app,
        "DELETE",
        &format!("/api/v2/auth/tokens/{id}"),
        None,
        &header_c,
        Some(&csrf),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, json, _) =
        json_req(app, "GET", "/api/v2/auth/me", None, "", None, Some(&token)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{json}");
}
