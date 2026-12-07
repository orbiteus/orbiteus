//! T10: generic object CRUD, query operators, ETag, tenant isolation, schema, RBAC 21.1/6/8.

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
    user: Uuid,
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
    UserSeed {
        tenant,
        user: uid,
        email,
    }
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
    extra: &[(&str, &str)],
) -> (StatusCode, serde_json::Value, axum::http::HeaderMap) {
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
    for (k, v) in extra {
        b = b.header(*k, *v);
    }
    let req = b
        .body(Body::from(
            body.map(|v| serde_json::to_vec(&v).expect("json"))
                .unwrap_or_default(),
        ))
        .expect("req");
    let res = app.oneshot(req).await.expect("res");
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = axum::body::to_bytes(res.into_body(), 1_000_000)
        .await
        .expect("bytes");
    let json = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::String(
            String::from_utf8_lossy(&bytes).into(),
        ))
    };
    (status, json, headers)
}

#[tokio::test]
async fn crud_query_etag_schema_and_rbac() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let admin = seed_user(&pool, true, None).await;
    let clerk = seed_user(&pool, false, Some("okmod.clerk")).await;
    let owner_a = seed_user(&pool, false, Some("okmod.own")).await;
    let owner_b = seed_user_in(&pool, owner_a.tenant, false, Some("okmod.own")).await;
    let none = seed_user(&pool, false, None).await;
    let other = seed_user(&pool, true, None).await;
    let app = router(state);

    let (ac, csrf, app) = login(app, &admin.email).await;

    let (st, json, _) = send(
        app.clone(),
        "POST",
        "/api/v2/objects/okmod/item",
        &ac,
        &csrf,
        Some(serde_json::json!({"number": "ITEM-AAA"})),
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    assert!(json.get("tenant_id").is_none());
    let id_a = json["id"].as_str().expect("id").to_string();
    let etag_a = json["etag"].as_str().expect("etag").to_string();
    assert!(!etag_a.is_empty());

    let uuidish = "0193a7c2-1111-7000-8000-000000000001";
    let (st, json, _) = send(
        app.clone(),
        "POST",
        "/api/v2/objects/okmod/item",
        &ac,
        &csrf,
        Some(serde_json::json!({"number": uuidish})),
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    assert_eq!(json["number"], uuidish);

    let (st, json, _) = send(
        app.clone(),
        "POST",
        "/api/v2/objects/okmod/item",
        &ac,
        &csrf,
        Some(serde_json::json!({"number": "ITEM-SEC", "notes": "top-secret"})),
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let sec_id = Uuid::parse_str(json["id"].as_str().unwrap()).unwrap();
    let diff: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT diff FROM kernel_audit_log WHERE record_id = $1 AND operation = 'object.create'",
    )
    .bind(sec_id)
    .fetch_optional(&pool)
    .await
    .expect("audit");
    let diff = diff.expect("diff");
    assert_eq!(diff["new"]["notes"], "***");

    let (st, _json, _) = send(
        app.clone(),
        "POST",
        "/api/v2/objects/okmod/item",
        &ac,
        &csrf,
        Some(serde_json::json!({"id": id_a, "number": "nope"})),
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, json, _) = send(
        app.clone(),
        "POST",
        "/api/v2/objects/okmod/item",
        &ac,
        &csrf,
        Some(serde_json::json!({})),
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["code"], "validation.failed");

    let (st, json, _) = send(
        app.clone(),
        "POST",
        "/api/v2/objects/okmod/item",
        &ac,
        &csrf,
        Some(serde_json::json!({"number": "ITEM-BBB"})),
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");

    let (st, json, _) = send(
        app.clone(),
        "POST",
        "/api/v2/objects/okmod/item",
        &ac,
        &csrf,
        Some(serde_json::json!({"number": "ITEM-AAA"})),
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{json}");
    assert_eq!(json["code"], "unique.violation");

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?number=ITEM-AAA",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["items"].as_array().unwrap().len(), 1);
    assert_eq!(json["total"], 1);

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?number__ne=ITEM-AAA",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        json["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["number"] != "ITEM-AAA")
    );

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?number__contains=AAA",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(json["items"][0]["number"], "ITEM-AAA");

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?number__startswith=ITEM-B",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(json["items"][0]["number"], "ITEM-BBB");

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?number__in=ITEM-AAA,ITEM-BBB",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(json["total"], 2);

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?source_id__isnull=true",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(json["total"].as_i64().unwrap() >= 2);

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?created_at__gte=2020-01-01T00:00:00Z",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?created_at__gt=2020-01-01T00:00:00Z&created_at__lt=2099-01-01T00:00:00Z&created_at__lte=2099-01-01T00:00:00Z",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?q=AAA",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(json["items"][0]["number"], "ITEM-AAA");

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?nope=1",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert_eq!(json["code"], "validation.query");

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?number%3Bdrop=1",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert_eq!(json["code"], "validation.query");

    let (st, json, hdr) = send(
        app.clone(),
        "GET",
        &format!("/api/v2/objects/okmod/item/{id_a}"),
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(json["number"], "ITEM-AAA");
    assert!(hdr.get(header::ETAG).is_some());

    let (st, json, _) = send(
        app.clone(),
        "PATCH",
        &format!("/api/v2/objects/okmod/item/{id_a}"),
        &ac,
        &csrf,
        Some(serde_json::json!({"number": "ITEM-AAA-2"})),
        &[("if-match", "\"1\"")],
    )
    .await;
    assert_eq!(st, StatusCode::PRECONDITION_FAILED, "{json}");
    assert_eq!(json["code"], "precondition.failed");

    let (_st, json, _) = send(
        app.clone(),
        "GET",
        &format!("/api/v2/objects/okmod/item/{id_a}"),
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(json["number"], "ITEM-AAA");

    let (st, json, _) = send(
        app.clone(),
        "PATCH",
        &format!("/api/v2/objects/okmod/item/{id_a}"),
        &ac,
        &csrf,
        Some(serde_json::json!({"number": "ITEM-AAA-2"})),
        &[("if-match", etag_a.as_str())],
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["number"], "ITEM-AAA-2");

    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel_audit_log WHERE object = 'okmod.item' AND record_id = $1 AND operation = 'object.update'",
    )
    .bind(Uuid::parse_str(&id_a).unwrap())
    .fetch_one(&pool)
    .await
    .expect("audit");
    assert!(n >= 1);

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/schema/objects",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    let ids: Vec<&str> = json["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["id"].as_str())
        .collect();
    assert!(ids.contains(&"okmod.item"));

    let (cc, ccsrf, app) = login(app, &clerk.email).await;
    let (st, _, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item",
        &cc,
        &ccsrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, json, _) = send(
        app.clone(),
        "DELETE",
        &format!("/api/v2/objects/okmod/item/{id_a}"),
        &cc,
        &ccsrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(json["code"], "object.not_found");
    assert_ne!(json["request_id"], "unknown");

    let (nc, ncsrf, app) = login(app, &none.email).await;
    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item",
        &nc,
        &ncsrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{json}");
    let (st, _, _) = send(
        app.clone(),
        "GET",
        &format!("/api/v2/objects/okmod/item/{id_a}"),
        &nc,
        &ncsrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (oa, oacsrf, app) = login(app, &owner_a.email).await;
    let (st, json, _) = send(
        app.clone(),
        "POST",
        "/api/v2/objects/okmod/item",
        &oa,
        &oacsrf,
        Some(serde_json::json!({"number": "OWN-A"})),
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let own_id = json["id"].as_str().unwrap().to_string();
    let (ob, obcsrf, app) = login(app, &owner_b.email).await;
    let (st, _, _) = send(
        app.clone(),
        "GET",
        &format!("/api/v2/objects/okmod/item/{own_id}"),
        &ob,
        &obcsrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item",
        &oa,
        &oacsrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(json["total"], 1);

    let (oc, ocsrf, app) = login(app, &other.email).await;
    let (st, _, _) = send(
        app.clone(),
        "GET",
        &format!("/api/v2/objects/okmod/item/{id_a}"),
        &oc,
        &ocsrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, _, _) = send(
        app.clone(),
        "DELETE",
        &format!("/api/v2/objects/okmod/item/{id_a}"),
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/objects/okmod/item?active=false",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        json["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["id"] == id_a && i["active"] == false)
    );

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/admin/audit?object=okmod.item&limit=50",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert!(!json["items"].as_array().unwrap().is_empty());

    let (st, json, _) = send(
        app.clone(),
        "GET",
        &format!("/api/v2/admin/audit?object=okmod.item&operation=object.create&record_id={sec_id}&limit=10&offset=0"),
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert!(
        json["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["record_id"] == sec_id.to_string() && i["operation"] == "object.create")
    );

    let (st, json, _) = send(
        app.clone(),
        "GET",
        "/api/v2/admin/audit?limit=0",
        &ac,
        &csrf,
        None,
        &[],
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{json}");

    let _ = (admin.user, clerk.tenant, none.tenant, other.user);
}
