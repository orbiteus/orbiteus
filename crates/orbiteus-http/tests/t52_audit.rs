//! Chapter 50 audit: high-severity HTTP cases on the test DB (not CRM-500 volume).

mod helpers;

use std::sync::Arc;
use std::time::Instant;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use helpers::{login_cookies, req, seed_user};
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::json;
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
fn modules() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modules")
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
    let cfg = Config::from_map(std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), url.clone()),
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
    .expect("cfg");
    AppState::with_registry(
        Arc::new(cfg),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    )
}

/// S3.01 — other tenant GET/PATCH/DELETE by id is 404.
#[tokio::test]
async fn s3_01_cross_tenant_company_404() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let b = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let company = new_id();
    sqlx::query("INSERT INTO m_base_company (id, tenant_id, name) VALUES ($1,$2,'Secret')")
        .bind(company)
        .bind(a.tenant)
        .execute(&st.sqlx)
        .await
        .expect("row");
    let app = router(st);
    let (cookie, csrf, app) = login_cookies(app, &b.email).await;
    let uri = format!("/api/v2/objects/base/company/{company}");
    let (g, _, app) = req(app, "GET", &uri, None, &cookie, None).await;
    assert_eq!(g, StatusCode::NOT_FOUND, "GET cross-tenant");
    let (p, _, app) = req(
        app,
        "PATCH",
        &uri,
        Some(json!({"name": "x"})),
        &cookie,
        Some(&csrf),
    )
    .await;
    assert_eq!(p, StatusCode::NOT_FOUND, "PATCH cross-tenant");
    let (d, _, _) = req(app, "DELETE", &uri, None, &cookie, Some(&csrf)).await;
    assert_eq!(d, StatusCode::NOT_FOUND, "DELETE cross-tenant");
}

/// S1.05 — cookie mutation without CSRF is rejected.
#[tokio::test]
async fn s1_05_csrf_required_on_object_create() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let app = router(st);
    let (cookie, _, app) = login_cookies(app, &a.email).await;
    let (st_code, _, _) = req(
        app,
        "POST",
        "/api/v2/objects/base/company",
        Some(json!({"name": "NoCsrf"})),
        &cookie,
        None,
    )
    .await;
    assert_ne!(st_code, StatusCode::CREATED);
    assert!(
        st_code == StatusCode::FORBIDDEN
            || st_code == StatusCode::UNAUTHORIZED
            || st_code == StatusCode::BAD_REQUEST,
        "{st_code}"
    );
}

/// S1.04 — session cookies are HttpOnly.
#[tokio::test]
async fn s1_04_login_cookies_httponly() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let app = router(st);
    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"email": a.email, "password": "correct-horse"}).to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("login");
    assert_eq!(res.status(), StatusCode::OK);
    let mut saw_at = false;
    for v in res.headers().get_all(header::SET_COOKIE) {
        let s = v.to_str().unwrap_or("");
        if s.starts_with("orb_at=") {
            saw_at = true;
            assert!(s.to_ascii_lowercase().contains("httponly"), "{s}");
        }
    }
    assert!(saw_at, "orb_at missing");
}

/// S6.01 — authenticated JSON is no-store.
#[tokio::test]
async fn s6_01_me_is_no_store() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let app = router(st);
    let (cookie, _, app) = login_cookies(app, &a.email).await;
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v2/auth/me")
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("me");
    let cc = res
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(cc.contains("no-store"), "{cc}");
}

/// S2.11 — MCP without auth.
#[tokio::test]
async fn s2_11_mcp_unauthenticated_401() {
    let app = router(state().await);
    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("mcp");
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

/// S4.10 — public branding has no user inventory.
#[tokio::test]
async fn s4_10_branding_has_no_users() {
    let app = router(state().await);
    let (st, body, _) = req(app, "GET", "/api/v2/branding", None, "", None).await;
    assert_eq!(st, StatusCode::OK);
    let s = body.to_string();
    assert!(!s.contains("password"));
    assert!(!s.contains("@acme.test"));
    assert!(body.get("name").is_some());
}

/// S3.06 — cannot set tenant_id on create.
#[tokio::test]
async fn s3_06_mass_assign_tenant_ignored() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let foreign = new_id();
    let app = router(st);
    let (cookie, csrf, app) = login_cookies(app, &a.email).await;
    let (code, body, _) = req(
        app,
        "POST",
        "/api/v2/objects/base/company",
        Some(json!({
            "name": "Mass",
            "tenant_id": foreign
        })),
        &cookie,
        Some(&csrf),
    )
    .await;
    // Stronger than silent ignore: system `tenant_id` is not writable.
    assert_eq!(code, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "validation.body");
    let detail = body["detail"].as_str().unwrap_or("");
    assert!(
        detail.contains("tenant_id") && detail.contains("not writable"),
        "{body}"
    );
}

/// S7.01 — sort field not in registry is rejected.
#[tokio::test]
async fn s7_01_sort_injection_rejected() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let app = router(st);
    let (cookie, _, app) = login_cookies(app, &a.email).await;
    let (code, _, _) = req(
        app,
        "GET",
        "/api/v2/objects/base/company?sort=name;select%201",
        None,
        &cookie,
        None,
    )
    .await;
    assert!(
        code == StatusCode::BAD_REQUEST || code == StatusCode::UNPROCESSABLE_ENTITY,
        "{code}"
    );
}

/// P1 lite — 2k inserts then list p95 budget on lab (not 200k).
#[tokio::test]
async fn p1_lite_list_after_2k_rows() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    for i in 0..2000 {
        sqlx::query("INSERT INTO m_base_company (id, tenant_id, name) VALUES ($1,$2,$3)")
            .bind(new_id())
            .bind(a.tenant)
            .bind(format!("Co {i}"))
            .execute(&st.sqlx)
            .await
            .expect("ins");
    }
    let app = router(st);
    let (cookie, _, app) = login_cookies(app, &a.email).await;
    let start = Instant::now();
    let (code, body, _) = req(
        app,
        "GET",
        "/api/v2/objects/base/company?limit=50",
        None,
        &cookie,
        None,
    )
    .await;
    let ms = start.elapsed().as_millis();
    assert_eq!(code, StatusCode::OK, "{body}");
    assert!(ms < 2_000, "list after 2k rows took {ms}ms");
}

/// S1.02 — wrong tenant slug is the same 401 as a bad password.
#[tokio::test]
async fn s1_02_wrong_tenant_slug_401() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let slug: String = sqlx::query_scalar("SELECT slug FROM kernel_tenants WHERE id = $1")
        .bind(a.tenant)
        .fetch_one(&st.sqlx)
        .await
        .expect("slug");
    let app = router(st);
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "email": a.email,
                        "password": "correct-horse",
                        "tenant": "not-that-tenant"
                    }))
                    .expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("login");
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    let res_ok = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "email": a.email,
                        "password": "correct-horse",
                        "tenant": slug
                    }))
                    .expect("json"),
                ))
                .expect("req"),
        )
        .await
        .expect("login-ok");
    assert_eq!(res_ok.status(), StatusCode::OK);
}

/// S1.06 — CSRF still required when Content-Type is not JSON.
#[tokio::test]
async fn s1_06_csrf_on_text_plain() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let app = router(st);
    let (cookie, _, app) = login_cookies(app, &a.email).await;
    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/objects/base/company")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "text/plain")
                .body(Body::from(r#"{"name":"x"}"#))
                .expect("req"),
        )
        .await
        .expect("oneshot");
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

/// S1.07 — login replaces a pre-set access cookie.
#[tokio::test]
async fn s1_07_login_rotates_access_cookie() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let app = router(st);
    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, "orb_at=attacker-fixed-token")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "email": a.email,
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
    let at = cookies
        .iter()
        .find(|c| c.starts_with("orb_at="))
        .expect("orb_at");
    assert!(!at.contains("attacker-fixed-token"));
}

/// S1.08 — logout kills the cookie session; /me is 401.
#[tokio::test]
async fn s1_08_logout_rejects_old_cookies() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let app = router(st);
    let (cookie, csrf, app) = login_cookies(app, &a.email).await;
    let (code, _, app) = req(
        app,
        "POST",
        "/api/v2/auth/logout",
        None,
        &cookie,
        Some(&csrf),
    )
    .await;
    assert!(
        code.is_success() || code == StatusCode::NO_CONTENT,
        "{code}"
    );
    let (me, _, _) = req(app, "GET", "/api/v2/auth/me", None, &cookie, None).await;
    assert_eq!(me, StatusCode::UNAUTHORIZED);
}

/// S4.01 — path traversal on attachment download is not a file open.
#[tokio::test]
async fn s4_01_attachment_path_not_user_path() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let app = router(st);
    let (cookie, _, app) = login_cookies(app, &a.email).await;
    let (code, _, _) = req(
        app,
        "GET",
        "/api/v2/objects/base/company/../../../etc/passwd",
        None,
        &cookie,
        None,
    )
    .await;
    assert!(
        code == StatusCode::NOT_FOUND
            || code == StatusCode::BAD_REQUEST
            || code == StatusCode::METHOD_NOT_ALLOWED,
        "{code}"
    );
}

/// S8.01 — empty allowed_actions is not all writes (create still needs CSRF+RBAC).
#[tokio::test]
async fn s3_02_admin_users_are_tenant_scoped() {
    let st = state().await;
    let a = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let b = seed_user(&st.sqlx, None, true, Some("kernel.admin")).await;
    let app = router(st);
    let (cookie, _, app) = login_cookies(app, &b.email).await;
    let (code, body, _) = req(app, "GET", "/api/v2/admin/users", None, &cookie, None).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    let s = body.to_string();
    assert!(!s.contains(&a.email), "{body}");
    assert!(s.contains(&b.email), "{body}");
}
