//! T28: OIDC JIT, link, domain, state, !sso password, safe next.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use orbiteus_auth::password::SSO_HASH;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::net::TcpListener;
use tokio::sync::Mutex;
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

#[derive(Clone)]
struct IdpState {
    issuer: String,
    secret: String,
    last_nonce: Arc<Mutex<String>>,
}

async fn spawn_idp(secret: String) -> (String, tokio::task::JoinHandle<()>, Arc<Mutex<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let issuer = format!("http://{addr}");
    let last_nonce = Arc::new(Mutex::new(String::new()));
    let st = IdpState {
        issuer: issuer.clone(),
        secret,
        last_nonce: last_nonce.clone(),
    };
    let app = axum::Router::new()
        .route(
            "/.well-known/openid-configuration",
            axum::routing::get({
                let issuer = issuer.clone();
                move || {
                    let issuer = issuer.clone();
                    async move {
                        axum::Json(json!({
                            "issuer": issuer,
                            "authorization_endpoint": format!("{issuer}/authorize"),
                            "token_endpoint": format!("{issuer}/token"),
                            "jwks_uri": format!("{issuer}/jwks"),
                            "id_token_signing_alg_values_supported": ["HS256"]
                        }))
                    }
                }
            }),
        )
        .route(
            "/token",
            axum::routing::post({
                let st = st.clone();
                move |body: String| {
                    let st = st.clone();
                    async move {
                        let nonce = st.last_nonce.lock().await.clone();
                        let now = time::OffsetDateTime::now_utc().unix_timestamp();
                        let code = body
                            .split('&')
                            .find_map(|p| p.strip_prefix("code="))
                            .unwrap_or("x");
                        let email = if code.contains("denied") {
                            "nina.v@example.com".to_string()
                        } else if code.contains("unverified") {
                            "unverified@acme.test".to_string()
                        } else {
                            format!("{code}@acme.test")
                        };
                        let verified = !body.contains("unverified");
                        let claims = json!({
                            "iss": st.issuer,
                            "aud": "orb-client",
                            "exp": now + 300,
                            "iat": now,
                            "nonce": nonce,
                            "sub": format!("sub-{email}"),
                            "email": email.clone(),
                            "email_verified": verified,
                            "name": "Ada Lovelace"
                        });
                        let token = encode(
                            &Header::new(Algorithm::HS256),
                            &claims,
                            &EncodingKey::from_secret(st.secret.as_bytes()).expect("key"),
                        )
                        .expect("jwt");
                        axum::Json(json!({ "id_token": token, "token_type": "Bearer" }))
                    }
                }
            }),
        );
    let h = tokio::spawn(async move {
        axum::serve(listener, app).await.expect("idp");
    });
    (issuer, h, last_nonce)
}

fn cfg(issuer: &str, domains: &str, jit: bool, tenant_slug: &str) -> Config {
    Config::from_map(std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), database_url()),
        ("ORB_REDIS_URL".into(), redis_url()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_ENV".into(), "test".into()),
        ("ORB_RATE_LIMIT_ENABLED".into(), "false".into()),
        ("ORB_OIDC_ISSUER".into(), issuer.into()),
        ("ORB_OIDC_CLIENT_ID".into(), "orb-client".into()),
        ("ORB_OIDC_CLIENT_SECRET".into(), "orb-secret".into()),
        ("ORB_OIDC_TENANT_SLUG".into(), tenant_slug.into()),
        ("ORB_OIDC_ALLOWED_DOMAINS".into(), domains.into()),
        (
            "ORB_OIDC_JIT".into(),
            if jit { "true" } else { "false" }.into(),
        ),
        ("ORB_OIDC_DEFAULT_ROLES".into(), "knowledge.reader".into()),
        ("ORB_OIDC_LABEL".into(), "Sign in with SSO".into()),
    ]))
    .expect("cfg")
}

async fn state(cfg: Config) -> AppState {
    let url = database_url();
    let sqlx = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::default();
    migrate::run(&sqlx, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    AppState::with_registry(
        Arc::new(cfg),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    )
}

fn tenant_slug() -> String {
    format!("sso-{}", new_id().as_simple())
}

async fn seed_tenant(pool: &PgPool, slug: &str) -> Uuid {
    let id = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(id)
        .bind(slug)
        .bind("Acme")
        .execute(pool)
        .await
        .expect("t");
    id
}

fn cookie_named(res: &axum::http::Response<Body>, name: &str) -> Option<String> {
    res.headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|c| {
            let part = c.split(';').next()?;
            part.strip_prefix(&format!("{name}=")).map(str::to_string)
        })
}

fn query_param(url: &str, key: &str) -> Option<String> {
    url.split(['?', '&'])
        .find_map(|p| p.strip_prefix(&format!("{key}=")).map(percent_decode))
}

fn percent_decode(s: &str) -> String {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("00");
            out.push(u8::from_str_radix(hex, 16).unwrap_or(0));
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

async fn start(
    app: axum::Router,
    next: &str,
    nonce_slot: &Arc<Mutex<String>>,
) -> (String, String, axum::Router) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v2/auth/oidc/start?next={next}"))
                .body(Body::empty())
                .expect("r"),
        )
        .await
        .expect("start");
    assert!(res.status().is_redirection(), "{}", res.status());
    let loc = res
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    assert!(res.status().is_redirection(), "{}", res.status());
    let nonce = query_param(&loc, "nonce").expect("nonce");
    *nonce_slot.lock().await = nonce;
    let oidc = cookie_named(&res, "orb_oidc").expect("orb_oidc");
    (oidc, loc, app)
}

async fn callback(
    app: axum::Router,
    oidc: &str,
    code: &str,
    state: &str,
) -> axum::http::Response<Body> {
    app.oneshot(
        Request::builder()
            .uri(format!(
                "/api/v2/auth/oidc/callback?code={code}&state={state}"
            ))
            .header(header::COOKIE, format!("orb_oidc={oidc}"))
            .body(Body::empty())
            .expect("r"),
    )
    .await
    .expect("cb")
}

#[tokio::test]
async fn oidc_config_has_label_when_enabled() {
    let (issuer, _h, _) = spawn_idp("orb-secret".into()).await;
    let slug = tenant_slug();
    let app = router(state(cfg(&issuer, "", true, &slug)).await);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v2/auth/oidc/config")
                .body(Body::empty())
                .expect("r"),
        )
        .await
        .expect("res");
    let b = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .expect("b");
    let v: Value = serde_json::from_slice(&b).expect("j");
    assert_eq!(v["enabled"], true);
    assert_eq!(v["label"], "Sign in with SSO");
}

#[tokio::test]
async fn oidc_jit_creates_user_with_default_roles() {
    let (issuer, _h, nonce) = spawn_idp("orb-secret".into()).await;
    let slug = tenant_slug();
    let st = state(cfg(&issuer, "acme.test", true, &slug)).await;
    let pool = st.sqlx.clone();
    seed_tenant(&pool, &slug).await;
    let app = router(st);
    let (oidc, loc, app) = start(app, "/admin/users", &nonce).await;
    let state_q = query_param(&loc, "state").expect("state");
    let code = format!("jit{}", new_id().as_simple());
    let email = format!("{code}@acme.test");
    let res = callback(app, &oidc, &code, &state_q).await;
    assert!(res.status().is_redirection(), "{}", res.status());
    let loc = res
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(loc, "/admin/users");
    assert!(cookie_named(&res, "orb_at").is_some());
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_users WHERE email = $1")
        .bind(&email)
        .fetch_one(&pool)
        .await
        .expect("u");
    assert_eq!(n, 1);
    let roles: Vec<String> = sqlx::query_scalar(
        "SELECT role_code FROM kernel_user_roles ur JOIN kernel_users u ON u.id = ur.user_id WHERE u.email = $1",
    )
    .bind(&email)
    .fetch_all(&pool)
    .await
    .expect("r");
    assert!(roles.contains(&"knowledge.reader".into()));
    let hash: String =
        sqlx::query_scalar("SELECT password_hash FROM kernel_users WHERE email = $1")
            .bind(&email)
            .fetch_one(&pool)
            .await
            .expect("h");
    assert_eq!(hash, SSO_HASH);
}

#[tokio::test]
async fn oidc_links_existing_email() {
    let (issuer, _h, nonce) = spawn_idp("orb-secret".into()).await;
    let slug = tenant_slug();
    let st = state(cfg(&issuer, "", true, &slug)).await;
    let pool = st.sqlx.clone();
    let tid = seed_tenant(&pool, &slug).await;
    let uid = new_id();
    let code = format!("link{}", new_id().as_simple());
    let email = format!("{code}@acme.test");
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'Ada',$4)",
    )
    .bind(uid)
    .bind(tid)
    .bind(&email)
    .bind(orbiteus_auth::hash_sync("correct-horse").expect("h"))
    .execute(&pool)
    .await
    .expect("u");
    let app = router(st);
    let (oidc, loc, app) = start(app, "/", &nonce).await;
    let state_q = query_param(&loc, "state").expect("state");
    let res = callback(app, &oidc, &code, &state_q).await;
    assert!(res.status().is_redirection());
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM kernel_user_identities WHERE user_id = $1")
            .bind(uid)
            .fetch_one(&pool)
            .await
            .expect("i");
    assert_eq!(n, 1);
}

#[tokio::test]
async fn oidc_domain_denied() {
    let (issuer, _h, nonce) = spawn_idp("orb-secret".into()).await;
    let slug = tenant_slug();
    let st = state(cfg(&issuer, "acme.test", true, &slug)).await;
    seed_tenant(&st.sqlx, &slug).await;
    let app = router(st);
    let (oidc, loc, app) = start(app, "/", &nonce).await;
    let state_q = query_param(&loc, "state").expect("state");
    let res = callback(app, &oidc, "denied", &state_q).await;
    let loc = res
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(loc.contains("auth.oidc_domain"), "{loc}");
}

#[tokio::test]
async fn oidc_state_mismatch() {
    let (issuer, _h, nonce) = spawn_idp("orb-secret".into()).await;
    let slug = tenant_slug();
    let st = state(cfg(&issuer, "", true, &slug)).await;
    seed_tenant(&st.sqlx, &slug).await;
    let app = router(st);
    let (oidc, _loc, app) = start(app, "/", &nonce).await;
    let res = callback(app, &oidc, "ok", "wrong-state").await;
    let loc = res
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(loc.contains("auth.oidc_state"), "{loc}");
}

#[tokio::test]
async fn oidc_nonce_mismatch() {
    let (issuer, _h, nonce) = spawn_idp("orb-secret".into()).await;
    let slug = tenant_slug();
    let st = state(cfg(&issuer, "", true, &slug)).await;
    seed_tenant(&st.sqlx, &slug).await;
    let app = router(st);
    let (oidc, loc, app) = start(app, "/", &nonce).await;
    *nonce.lock().await = "not-the-pending-nonce".into();
    let state_q = query_param(&loc, "state").expect("state");
    let res = callback(app, &oidc, "ok", &state_q).await;
    let loc = res
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        loc.contains("auth.oidc_state") || loc.contains("auth.unauthenticated"),
        "{loc}"
    );
}

#[tokio::test]
async fn sso_hash_rejects_password_login() {
    let slug = tenant_slug();
    let st = state(cfg("http://127.0.0.1:9", "", true, &slug)).await;
    let pool = st.sqlx.clone();
    let tid = seed_tenant(&pool, &slug).await;
    let email = format!("{}@acme.test", new_id());
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'Sso',$4)",
    )
    .bind(new_id())
    .bind(tid)
    .bind(&email)
    .bind(SSO_HASH)
    .execute(&pool)
    .await
    .expect("u");
    let app = router(st);
    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(
                        &json!({ "email": email, "password": "correct-horse-long" }),
                    )
                    .expect("j"),
                ))
                .expect("r"),
        )
        .await
        .expect("login");
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn oidc_unsafe_next_redirects_home() {
    let (issuer, _h, nonce) = spawn_idp("orb-secret".into()).await;
    let slug = tenant_slug();
    let st = state(cfg(&issuer, "", true, &slug)).await;
    seed_tenant(&st.sqlx, &slug).await;
    let app = router(st);
    let (oidc, loc, app) = start(app, "//evil.com", &nonce).await;
    let state_q = query_param(&loc, "state").expect("state");
    let code = format!("home{}", new_id().as_simple());
    let res = callback(app, &oidc, &code, &state_q).await;
    let loc = res
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(loc, "/");
}
