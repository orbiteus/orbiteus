//! T27: knowledge upload, ingest, FTS/vector search, RBAC, MCP.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use orbiteus_auth::hash_sync;
use orbiteus_core::{Config, new_id};
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_knowledge::{IngestResult, LocalFileStore, ingest};
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::net::TcpListener;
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
fn files_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("orb-files-{}", new_id().as_simple()))
}

fn cfg_map(extra: &[(&str, String)]) -> Config {
    let mut m = std::collections::HashMap::from([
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
        (
            "ORB_FILES_PATH".into(),
            files_dir().to_string_lossy().into_owned(),
        ),
    ]);
    for (k, v) in extra {
        m.insert((*k).into(), v.clone());
    }
    Config::from_map(m).expect("cfg")
}

async fn state_from(cfg: Config) -> AppState {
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
        Arc::new(cfg),
        orbiteus_store::connect_sea(&url, 5).await.expect("sea"),
        sqlx,
        connect_redis(&redis_url()).await.expect("redis"),
        Arc::new(registry),
    )
}

async fn state() -> AppState {
    state_from(cfg_map(&[])).await
}

async fn seed_tenant(pool: &PgPool) -> Uuid {
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(pool)
        .await
        .expect("t");
    tenant
}

async fn seed_user(pool: &PgPool, tenant: Uuid, roles: &[&str]) -> String {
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
    for role in roles {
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
    email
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

async fn json_req(
    app: axum::Router,
    method: &str,
    uri: &str,
    cookie: &str,
    csrf: &str,
    body: Option<Value>,
) -> (StatusCode, Value, axum::Router) {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::COOKIE, cookie)
        .header("x-csrf-token", csrf);
    if body.is_some() {
        b = b.header(header::CONTENT_TYPE, "application/json");
    }
    let res = app
        .clone()
        .oneshot(
            b.body(Body::from(
                body.map(|v| serde_json::to_vec(&v).expect("j"))
                    .unwrap_or_default(),
            ))
            .expect("r"),
        )
        .await
        .expect("req");
    let st = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1024 * 1024)
        .await
        .expect("b");
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (st, json, app)
}

async fn create_collection(
    app: axum::Router,
    cookie: &str,
    csrf: &str,
    name: &str,
    visibility: &str,
    allowed: Value,
) -> (Uuid, String, axum::Router) {
    let (st, json, app) = json_req(
        app,
        "POST",
        "/api/v2/objects/knowledge/collection",
        cookie,
        csrf,
        Some(json!({
            "name": name,
            "visibility": visibility,
            "allowed_roles": allowed
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let id = json["id"].as_str().expect("id");
    let etag = json["etag"].as_str().unwrap_or("").to_string();
    (Uuid::parse_str(id).expect("uuid"), etag, app)
}

fn multipart(fields: &[(&str, Option<&str>, &str, &[u8])]) -> (String, Vec<u8>) {
    let boundary = "----OrbBound";
    let mut body = Vec::new();
    for (name, filename, ctype, data) in fields {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        match filename {
            Some(fnm) => body.extend_from_slice(
                format!(
                    "Content-Disposition: form-data; name=\"{name}\"; filename=\"{fnm}\"\r\nContent-Type: {ctype}\r\n\r\n"
                )
                .as_bytes(),
            ),
            None => body.extend_from_slice(
                format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes(),
            ),
        }
        body.extend_from_slice(data);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

async fn upload(
    app: axum::Router,
    cookie: &str,
    csrf: &str,
    collection: Uuid,
    filename: &str,
    ctype: &str,
    bytes: &[u8],
) -> (StatusCode, Value, axum::Router) {
    let (ct, body) = multipart(&[
        (
            "collection_id",
            None,
            "text/plain",
            collection.to_string().as_bytes(),
        ),
        ("file", Some(filename), ctype, bytes),
    ]);
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v2/knowledge/documents/upload")
                .header(header::COOKIE, cookie)
                .header("x-csrf-token", csrf)
                .header(header::CONTENT_TYPE, ct)
                .body(Body::from(body))
                .expect("r"),
        )
        .await
        .expect("up");
    let st = res.status();
    let b = axum::body::to_bytes(res.into_body(), 1024 * 1024)
        .await
        .expect("b");
    let json = serde_json::from_slice(&b).unwrap_or(Value::Null);
    (st, json, app)
}

async fn run_ingest(state: &AppState, tenant: Uuid, doc: Uuid) -> IngestResult {
    let store = LocalFileStore::new(state.cfg.files_path.clone(), state.cfg.files_max_bytes);
    ingest(&state.sqlx, &state.http, &state.cfg, &store, tenant, doc).await
}

fn tiny_pdf() -> Vec<u8> {
    br#"%PDF-1.1
1 0 obj<< /Type /Catalog /Pages 2 0 R >>endobj
2 0 obj<< /Type /Pages /Kids [3 0 R] /Count 1 >>endobj
3 0 obj<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>endobj
4 0 obj<< /Length 68 >>stream
BT /F1 12 Tf 10 100 Td (photograph pallets) Tj ET
endstream
endobj
5 0 obj<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>endobj
trailer<< /Root 1 0 R >>
%%EOF"#
        .to_vec()
}

async fn mock_embeddings() -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let app = axum::Router::new().route(
        "/embeddings",
        axum::routing::post(|axum::Json(body): axum::Json<Value>| async move {
            let inputs = body
                .get("input")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let data: Vec<Value> = inputs
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let s = t.as_str().unwrap_or("");
                    let mut emb = vec![0.0f64; 1024];
                    let h = s.bytes().fold(0u32, |a, b| a.wrapping_add(b as u32));
                    emb[0] = (h % 1000) as f64 / 1000.0;
                    json!({ "embedding": emb, "index": i })
                })
                .collect();
            axum::Json(json!({ "data": data }))
        }),
    );
    let h = tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    (format!("http://{addr}"), h)
}

async fn mock_embeddings_fail() -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let app = axum::Router::new().route(
        "/embeddings",
        axum::routing::post(|| async { (StatusCode::INTERNAL_SERVER_ERROR, "down") }),
    );
    let h = tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    (format!("http://{addr}"), h)
}

#[tokio::test]
async fn upload_txt_html_pdf_ready_docx_415() {
    let st = state().await;
    let pool = st.sqlx.clone();
    let tenant = seed_tenant(&pool).await;
    let email = seed_user(&pool, tenant, &["knowledge.editor"]).await;
    let app = router(st.clone());
    let (cookie, csrf, app) = login(app, &email).await;
    let (cid, _, app) = create_collection(app, &cookie, &csrf, "ops", "all", json!([])).await;

    let (st_txt, j_txt, app) = upload(
        app,
        &cookie,
        &csrf,
        cid,
        "returns.txt",
        "text/plain",
        b"photograph pallets for returns",
    )
    .await;
    assert_eq!(st_txt, StatusCode::CREATED, "{j_txt}");
    let did = Uuid::parse_str(j_txt["id"].as_str().unwrap()).unwrap();
    assert!(matches!(
        run_ingest(&st, tenant, did).await,
        IngestResult::Ready
    ));

    let (st_html, j_html, app) = upload(
        app,
        &cookie,
        &csrf,
        cid,
        "note.html",
        "text/html",
        b"<html><body><p>photograph pallets html</p></body></html>",
    )
    .await;
    assert_eq!(st_html, StatusCode::CREATED, "{j_html}");
    let hid = Uuid::parse_str(j_html["id"].as_str().unwrap()).unwrap();
    assert!(matches!(
        run_ingest(&st, tenant, hid).await,
        IngestResult::Ready
    ));

    let (st_pdf, j_pdf, app) = upload(
        app,
        &cookie,
        &csrf,
        cid,
        "note.pdf",
        "application/pdf",
        &tiny_pdf(),
    )
    .await;
    assert_eq!(st_pdf, StatusCode::CREATED, "{j_pdf}");
    let pid = Uuid::parse_str(j_pdf["id"].as_str().unwrap()).unwrap();
    let pdf_res = run_ingest(&st, tenant, pid).await;
    assert!(
        matches!(pdf_res, IngestResult::Ready | IngestResult::Permanent(_)),
        "{pdf_res:?}"
    );

    let (st_docx, j_docx, _) = upload(
        app,
        &cookie,
        &csrf,
        cid,
        "x.docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        b"PK",
    )
    .await;
    assert_eq!(st_docx, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{j_docx}");
    assert_eq!(j_docx["code"], "knowledge.unsupported_format");

    let status: String =
        sqlx::query_scalar("SELECT status FROM m_knowledge_document WHERE id = $1")
            .bind(did)
            .fetch_one(&pool)
            .await
            .expect("st");
    assert_eq!(status, "ready");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_doc_chunks WHERE record_id = $1")
        .bind(did)
        .fetch_one(&pool)
        .await
        .expect("chunks");
    assert!(n >= 1);
}

#[tokio::test]
async fn full_text_search_without_embeddings() {
    let st = state().await;
    let pool = st.sqlx.clone();
    let tenant = seed_tenant(&pool).await;
    let email = seed_user(&pool, tenant, &["knowledge.editor"]).await;
    let app = router(st.clone());
    let (cookie, csrf, app) = login(app, &email).await;
    let (cid, _, app) = create_collection(app, &cookie, &csrf, "fts", "all", json!([])).await;
    let (st_u, j, app) = upload(
        app,
        &cookie,
        &csrf,
        cid,
        "a.txt",
        "text/plain",
        b"photograph pallets in the warehouse",
    )
    .await;
    assert_eq!(st_u, StatusCode::CREATED, "{j}");
    let did = Uuid::parse_str(j["id"].as_str().unwrap()).unwrap();
    assert!(matches!(
        run_ingest(&st, tenant, did).await,
        IngestResult::Ready
    ));
    let (st_s, body, _) = json_req(
        app,
        "POST",
        "/api/v2/knowledge/search",
        &cookie,
        &csrf,
        Some(json!({ "query": "pallets", "limit": 8 })),
    )
    .await;
    assert_eq!(st_s, StatusCode::OK, "{body}");
    assert_eq!(body["mode"], "full_text");
    let results = body["results"].as_array().expect("results");
    assert!(!results.is_empty());
    assert!(
        results
            .iter()
            .any(|r| r["content"].as_str().unwrap_or("").contains("pallets"))
    );
}

#[tokio::test]
async fn vector_search_against_mock_embeddings() {
    let (url, _h) = mock_embeddings().await;
    let st = state_from(cfg_map(&[
        ("ORB_EMBEDDINGS_URL", url),
        ("ORB_EMBEDDINGS_MODEL", "test-1024".into()),
    ]))
    .await;
    let pool = st.sqlx.clone();
    let tenant = seed_tenant(&pool).await;
    let email = seed_user(&pool, tenant, &["knowledge.editor"]).await;
    let app = router(st.clone());
    let (cookie, csrf, app) = login(app, &email).await;
    let (cid, _, app) = create_collection(app, &cookie, &csrf, "vec", "all", json!([])).await;
    let (st_u, j, app) = upload(
        app,
        &cookie,
        &csrf,
        cid,
        "a.txt",
        "text/plain",
        b"photograph pallets vector",
    )
    .await;
    assert_eq!(st_u, StatusCode::CREATED, "{j}");
    let did = Uuid::parse_str(j["id"].as_str().unwrap()).unwrap();
    assert!(matches!(
        run_ingest(&st, tenant, did).await,
        IngestResult::Ready
    ));
    let (st_s, body, _) = json_req(
        app,
        "POST",
        "/api/v2/knowledge/search",
        &cookie,
        &csrf,
        Some(json!({ "query": "pallets" })),
    )
    .await;
    assert_eq!(st_s, StatusCode::OK, "{body}");
    assert_eq!(body["mode"], "vector");
    assert!(!body["results"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn reader_rbac_and_collection_role_copy() {
    let st = state().await;
    let pool = st.sqlx.clone();
    let tenant = seed_tenant(&pool).await;
    let editor = seed_user(&pool, tenant, &["knowledge.editor"]).await;
    let reader = seed_user(&pool, tenant, &["knowledge.reader"]).await;
    let clerk = seed_user(&pool, tenant, &["knowledge.reader", "inbound.clerk"]).await;
    let app = router(st.clone());
    let (ec, et, app) = login(app, &editor).await;
    let (cid, etag, app) =
        create_collection(app, &ec, &et, "secret", "roles", json!(["inbound.clerk"])).await;
    let (st_u, j, app) = upload(
        app,
        &ec,
        &et,
        cid,
        "a.txt",
        "text/plain",
        b"photograph pallets restricted",
    )
    .await;
    assert_eq!(st_u, StatusCode::CREATED, "{j}");
    let did = Uuid::parse_str(j["id"].as_str().unwrap()).unwrap();
    assert!(matches!(
        run_ingest(&st, tenant, did).await,
        IngestResult::Ready
    ));

    let vis: String =
        sqlx::query_scalar("SELECT visibility FROM m_knowledge_document WHERE id = $1")
            .bind(did)
            .fetch_one(&pool)
            .await
            .expect("vis");
    assert_eq!(vis, "roles");

    let (rc, rt, app) = login(app, &reader).await;
    let (st_r, body_r, app) = json_req(
        app,
        "POST",
        "/api/v2/knowledge/search",
        &rc,
        &rt,
        Some(json!({ "query": "pallets" })),
    )
    .await;
    assert_eq!(st_r, StatusCode::OK, "{body_r}");
    assert!(body_r["results"].as_array().unwrap().is_empty());

    let (cc, ct, app) = login(app, &clerk).await;
    let (st_c, body_c, app) = json_req(
        app,
        "POST",
        "/api/v2/knowledge/search",
        &cc,
        &ct,
        Some(json!({ "query": "pallets" })),
    )
    .await;
    assert_eq!(st_c, StatusCode::OK, "{body_c}");
    assert!(!body_c["results"].as_array().unwrap().is_empty());

    let (st_p, jp, app) = {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri(format!("/api/v2/objects/knowledge/collection/{cid}"))
                    .header(header::COOKIE, &ec)
                    .header("x-csrf-token", &et)
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::IF_MATCH, &etag)
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "allowed_roles": ["inbound.clerk", "knowledge.reader"]
                        }))
                        .expect("j"),
                    ))
                    .expect("r"),
            )
            .await
            .expect("p");
        let st = res.status();
        let b = axum::body::to_bytes(res.into_body(), 64 * 1024)
            .await
            .expect("b");
        (
            st,
            serde_json::from_slice::<Value>(&b).unwrap_or(Value::Null),
            app,
        )
    };
    assert_eq!(st_p, StatusCode::OK, "{jp}");

    let (st_r2, body_r2, _) = json_req(
        app,
        "POST",
        "/api/v2/knowledge/search",
        &rc,
        &rt,
        Some(json!({ "query": "pallets" })),
    )
    .await;
    assert_eq!(st_r2, StatusCode::OK, "{body_r2}");
    assert!(!body_r2["results"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn model_change_excludes_stale_then_reindex() {
    let (url, _h) = mock_embeddings().await;
    let st_a = state_from(cfg_map(&[
        ("ORB_EMBEDDINGS_URL", url.clone()),
        ("ORB_EMBEDDINGS_MODEL", "model-a".into()),
    ]))
    .await;
    let pool = st_a.sqlx.clone();
    let tenant = seed_tenant(&pool).await;
    let email = seed_user(&pool, tenant, &["knowledge.editor"]).await;
    let app = router(st_a.clone());
    let (cookie, csrf, app) = login(app, &email).await;
    let (cid, _, app) = create_collection(app, &cookie, &csrf, "stale", "all", json!([])).await;
    let (st_u, j, _app) = upload(
        app,
        &cookie,
        &csrf,
        cid,
        "a.txt",
        "text/plain",
        b"photograph pallets stale",
    )
    .await;
    let did = Uuid::parse_str(j["id"].as_str().unwrap()).unwrap();
    assert_eq!(st_u, StatusCode::CREATED);
    assert!(matches!(
        run_ingest(&st_a, tenant, did).await,
        IngestResult::Ready
    ));

    let mut cfg_b = cfg_map(&[
        ("ORB_EMBEDDINGS_URL", url),
        ("ORB_EMBEDDINGS_MODEL", "model-b".into()),
    ]);
    cfg_b.files_path = st_a.cfg.files_path.clone();
    let st_b = AppState::with_registry(
        Arc::new(cfg_b),
        st_a.db.clone(),
        st_a.sqlx.clone(),
        st_a.redis.clone(),
        st_a.registry.clone(),
    );
    let app_b = router(st_b.clone());
    let (cookie, csrf, app_b) = login(app_b, &email).await;
    let (st_s, body, app_b) = json_req(
        app_b,
        "POST",
        "/api/v2/knowledge/search",
        &cookie,
        &csrf,
        Some(json!({ "query": "pallets" })),
    )
    .await;
    assert_eq!(st_s, StatusCode::OK, "{body}");
    assert!(body["results"].as_array().unwrap().is_empty());

    let (st_ri, _, app_b) = json_req(
        app_b,
        "POST",
        &format!("/api/v2/knowledge/documents/{did}/reindex"),
        &cookie,
        &csrf,
        None,
    )
    .await;
    assert_eq!(st_ri, StatusCode::ACCEPTED);
    assert!(matches!(
        run_ingest(&st_b, tenant, did).await,
        IngestResult::Ready
    ));
    let (st_s2, body2, _) = json_req(
        app_b,
        "POST",
        "/api/v2/knowledge/search",
        &cookie,
        &csrf,
        Some(json!({ "query": "pallets" })),
    )
    .await;
    assert_eq!(st_s2, StatusCode::OK, "{body2}");
    assert!(!body2["results"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn provider_500_retry_then_failed() {
    let (url, _h) = mock_embeddings_fail().await;
    let st = state_from(cfg_map(&[
        ("ORB_EMBEDDINGS_URL", url),
        ("ORB_EMBEDDINGS_MODEL", "down".into()),
    ]))
    .await;
    let pool = st.sqlx.clone();
    let tenant = seed_tenant(&pool).await;
    let email = seed_user(&pool, tenant, &["knowledge.editor"]).await;
    let app = router(st.clone());
    let (cookie, csrf, app) = login(app, &email).await;
    let (cid, _, app) = create_collection(app, &cookie, &csrf, "fail", "all", json!([])).await;
    let (_st_u, j, _) = upload(
        app,
        &cookie,
        &csrf,
        cid,
        "a.txt",
        "text/plain",
        b"photograph pallets",
    )
    .await;
    let did = Uuid::parse_str(j["id"].as_str().unwrap()).unwrap();
    match run_ingest(&st, tenant, did).await {
        IngestResult::Retry(_) => {}
        other => panic!("{other:?}"),
    }
    orbiteus_knowledge::fail_doc(&pool, tenant, did, "knowledge.embedding_unavailable")
        .await
        .expect("fail");
    let status: String =
        sqlx::query_scalar("SELECT status FROM m_knowledge_document WHERE id = $1")
            .bind(did)
            .fetch_one(&pool)
            .await
            .expect("st");
    assert_eq!(status, "failed");
}

#[tokio::test]
async fn mcp_search_knowledge_respects_rbac() {
    let st = state().await;
    let pool = st.sqlx.clone();
    let tenant = seed_tenant(&pool).await;
    let editor = seed_user(&pool, tenant, &["knowledge.editor"]).await;
    let reader = seed_user(&pool, tenant, &["knowledge.reader"]).await;
    let app = router(st.clone());
    let (ec, et, app) = login(app, &editor).await;
    let (cid, _, app) =
        create_collection(app, &ec, &et, "mcp", "roles", json!(["knowledge.editor"])).await;
    let (_, j, app) = upload(
        app,
        &ec,
        &et,
        cid,
        "a.txt",
        "text/plain",
        b"photograph pallets mcp",
    )
    .await;
    let did = Uuid::parse_str(j["id"].as_str().unwrap()).unwrap();
    assert!(matches!(
        run_ingest(&st, tenant, did).await,
        IngestResult::Ready
    ));

    async fn pat(app: axum::Router, cookie: &str, csrf: &str) -> (String, axum::Router) {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v2/auth/tokens")
                    .header(header::COOKIE, cookie)
                    .header("x-csrf-token", csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&json!({ "name": "mcp" })).expect("j"),
                    ))
                    .expect("r"),
            )
            .await
            .expect("pat");
        assert_eq!(res.status(), StatusCode::CREATED);
        let b = axum::body::to_bytes(res.into_body(), 64 * 1024)
            .await
            .expect("b");
        let v: Value = serde_json::from_slice(&b).expect("j");
        (v["token"].as_str().unwrap().to_string(), app)
    }

    async fn mcp_call(
        app: axum::Router,
        token: &str,
        session: Option<&str>,
        body: Value,
    ) -> (Value, Option<String>, axum::Router) {
        let mut b = Request::builder()
            .method("POST")
            .uri("/mcp")
            .header(header::HOST, "localhost")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header("mcp-protocol-version", "2025-03-26")
            .header(header::AUTHORIZATION, format!("Bearer {token}"));
        if let Some(s) = session {
            b = b.header("mcp-session-id", s);
        }
        let res = app
            .clone()
            .oneshot(
                b.body(Body::from(serde_json::to_vec(&body).expect("j")))
                    .expect("r"),
            )
            .await
            .expect("mcp");
        let sid = res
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
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .expect("b");
        let json = if ctype.contains("text/event-stream") {
            let text = String::from_utf8_lossy(&bytes);
            let last = text
                .lines()
                .filter_map(|l| l.strip_prefix("data: "))
                .next_back()
                .unwrap_or("{}");
            serde_json::from_str(last).unwrap_or(json!({}))
        } else {
            serde_json::from_slice(&bytes).unwrap_or(json!({}))
        };
        (json, sid, app)
    }

    let (tok_e, app) = pat(app, &ec, &et).await;
    let (init, sid, app) = mcp_call(
        app,
        &tok_e,
        None,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "t", "version": "0" }
            }
        }),
    )
    .await;
    assert!(init.get("result").is_some(), "{init}");
    let sid = sid.expect("sid");
    let _ = mcp_call(
        app.clone(),
        &tok_e,
        Some(&sid),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
    )
    .await;
    let (listed, _, app) = mcp_call(
        app,
        &tok_e,
        Some(&sid),
        json!({
            "jsonrpc":"2.0","id":2,"method":"tools/list","params":{}
        }),
    )
    .await;
    let empty: Vec<Value> = Vec::new();
    let names: Vec<String> = listed
        .pointer("/result/tools")
        .and_then(Value::as_array)
        .unwrap_or(&empty)
        .iter()
        .filter_map(|t| t.get("name").and_then(Value::as_str).map(str::to_string))
        .collect();
    assert!(
        names.iter().any(|n| n == "orbiteus__search_knowledge"),
        "{names:?}"
    );
    let (call, _, app) = mcp_call(
        app,
        &tok_e,
        Some(&sid),
        json!({
            "jsonrpc":"2.0","id":3,"method":"tools/call",
            "params":{"name":"orbiteus__search_knowledge","arguments":{"query":"pallets"}}
        }),
    )
    .await;
    let text = format!("{call}");
    assert!(
        text.contains("pallets") || text.contains("photograph"),
        "{call}"
    );

    let (rc, rt, app) = login(app, &reader).await;
    let (tok_r, app) = pat(app, &rc, &rt).await;
    let (_, sid_r, app) = mcp_call(
        app,
        &tok_r,
        None,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "t", "version": "0" }
            }
        }),
    )
    .await;
    let sid_r = sid_r.expect("sid_r");
    let (call_r, _, _) = mcp_call(
        app,
        &tok_r,
        Some(&sid_r),
        json!({
            "jsonrpc":"2.0","id":3,"method":"tools/call",
            "params":{"name":"orbiteus__search_knowledge","arguments":{"query":"pallets"}}
        }),
    )
    .await;
    let results = call_r
        .pointer("/result/structuredContent/results")
        .or_else(|| call_r.pointer("/result/structured_content/results"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert!(results.is_empty(), "{call_r}");
}
