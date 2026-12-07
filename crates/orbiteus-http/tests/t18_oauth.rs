//! T18: PKCE OAuth 2.1 for MCP.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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
    ]))
    .expect("cfg")
}

async fn state() -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    migrate::run(&sqlx, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    AppState::with_pools(
        Arc::new(cfg()),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
    )
}

fn s256(v: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(v.as_bytes()))
}

fn cookies(res: &axum::http::Response<axum::body::Body>) -> (String, String) {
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

#[tokio::test]
async fn oauth_pkce_flow_mcp_and_refresh_reuse() {
    let st = state().await;
    let pool = st.sqlx.clone();
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&pool)
        .await
        .expect("t");
    let email = format!("ada-{}@acme.test", new_id());
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin) VALUES ($1,$2,$3,'Ada',$4,true)",
    )
    .bind(new_id())
    .bind(tenant)
    .bind(&email)
    .bind(hash_sync("correct-horse").expect("h"))
    .execute(&pool)
    .await
    .expect("u");
    let app = router(st);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/.well-known/oauth-authorization-server")
                .body(Body::empty())
                .expect("r"),
        )
        .await
        .expect("wk");
    assert_eq!(res.status(), StatusCode::OK);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "client_name": "Cursor",
                        "redirect_uris": ["http://127.0.0.1/cb"]
                    }))
                    .expect("j"),
                ))
                .expect("r"),
        )
        .await
        .expect("reg");
    assert_eq!(res.status(), StatusCode::CREATED);
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("b");
    let reg: Value = serde_json::from_slice(&bytes).expect("json");
    let client_id = reg["client_id"].as_str().unwrap().to_string();

    let login = app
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
                    .expect("j"),
                ))
                .expect("r"),
        )
        .await
        .expect("login");
    let (cookie, csrf) = cookies(&login);

    let verifier = "a".repeat(64);
    let challenge = s256(&verifier);
    let auth = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/oauth/authorize?client_id={client_id}&redirect_uri=http://127.0.0.1/cb&code_challenge={challenge}&code_challenge_method=S256&state=s1&response_type=code"
                ))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .expect("r"),
        )
        .await
        .expect("auth");
    assert_eq!(auth.status(), StatusCode::SEE_OTHER);
    let loc = auth
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap();
    assert!(loc.starts_with("/oauth/consent"), "{loc}");

    let decide = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/authorize/decision")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "approve": true,
                        "client_id": client_id,
                        "redirect_uri": "http://127.0.0.1/cb",
                        "code_challenge": challenge,
                        "state": "s1"
                    }))
                    .expect("j"),
                ))
                .expect("r"),
        )
        .await
        .expect("dec");
    assert_eq!(decide.status(), StatusCode::SEE_OTHER);
    let loc = decide
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string();
    assert!(loc.contains("code="), "{loc}");
    let code = loc
        .split("code=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .to_string();

    let bad = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "grant_type=authorization_code&code={code}&redirect_uri=http://127.0.0.1/cb&client_id={client_id}&code_verifier=wrong-verifier-wrong-verifier-xxxx"
                )))
                .expect("r"),
        )
        .await
        .expect("bad");
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
    let bytes = axum::body::to_bytes(bad.into_body(), 64 * 1024)
        .await
        .expect("b");
    let err: Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(err["error"], "invalid_grant");

    let tok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "grant_type=authorization_code&code={code}&redirect_uri=http://127.0.0.1/cb&client_id={client_id}&code_verifier={verifier}"
                )))
                .expect("r"),
        )
        .await
        .expect("tok");
    assert_eq!(tok.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(tok.into_body(), 64 * 1024)
        .await
        .expect("b");
    let tokens: Value = serde_json::from_slice(&bytes).expect("json");
    let access = tokens["access_token"].as_str().unwrap().to_string();
    let refresh = tokens["refresh_token"].as_str().unwrap().to_string();

    let mcp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header(header::HOST, "localhost")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .header("mcp-protocol-version", "2025-03-26")
                .header(header::AUTHORIZATION, format!("Bearer {access}"))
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
        .expect("mcp");
    assert_eq!(mcp.status(), StatusCode::OK, "oauth jwt on /mcp");

    let rot = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "grant_type=refresh_token&refresh_token={refresh}&client_id={client_id}"
                )))
                .expect("r"),
        )
        .await
        .expect("rot");
    assert_eq!(rot.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(rot.into_body(), 64 * 1024)
        .await
        .expect("b");
    let rotated: Value = serde_json::from_slice(&bytes).expect("json");
    let refresh2 = rotated["refresh_token"].as_str().unwrap().to_string();
    assert!(refresh2 != refresh);

    let listed = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v2/auth/oauth-grants")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .expect("r"),
        )
        .await
        .expect("grants");
    assert_eq!(listed.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(listed.into_body(), 64 * 1024)
        .await
        .expect("b");
    let grants: Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(grants.as_array().unwrap().len(), 1);
    let gid = grants[0]["id"].as_str().expect("id").to_string();
    let del = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v2/auth/oauth-grants/{gid}"))
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .expect("r"),
        )
        .await
        .expect("del");
    assert_eq!(del.status(), StatusCode::NO_CONTENT);

    let reuse = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "grant_type=refresh_token&refresh_token={refresh}&client_id={client_id}"
                )))
                .expect("r"),
        )
        .await
        .expect("reuse");
    assert_eq!(reuse.status(), StatusCode::BAD_REQUEST);
    let bytes = axum::body::to_bytes(reuse.into_body(), 64 * 1024)
        .await
        .expect("b");
    let err: Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(err["error"], "invalid_grant");
}
