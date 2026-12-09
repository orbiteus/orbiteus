//! OAuth 2.1 + PKCE S256 for MCP (T18, spec 25).

use axum::Json;
use axum::extract::{Form, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::CookieJar;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orbiteus_auth::jwt::AccessClaims;
use orbiteus_auth::{encode_access, refresh_hash};
use orbiteus_core::new_id;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::auth::extract::CookieSession;
use crate::error::ApiError;
use crate::state::AppState;

fn public_url(state: &AppState) -> String {
    state.cfg.public_url.trim_end_matches('/').to_string()
}

/// RFC 9728.
#[utoipa::path(get, path = "/.well-known/oauth-protected-resource", operation_id = "get__well_known_oauth_protected_resource", tag = "oauth", summary = "RFC 9728", responses((status = 200, description = "ok")))]
pub async fn protected_resource(State(state): State<AppState>) -> Json<Value> {
    let base = public_url(&state);
    Json(json!({
        "resource": format!("{base}/mcp"),
        "authorization_servers": [base],
    }))
}

/// RFC 8414.
#[utoipa::path(get, path = "/.well-known/oauth-authorization-server", operation_id = "get__well_known_oauth_authorization_server", tag = "oauth", summary = "RFC 8414", responses((status = 200, description = "ok")))]
pub async fn authorization_server(State(state): State<AppState>) -> Json<Value> {
    let base = public_url(&state);
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/oauth/authorize"),
        "token_endpoint": format!("{base}/oauth/token"),
        "registration_endpoint": format!("{base}/oauth/register"),
        "code_challenge_methods_supported": ["S256"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "response_types_supported": ["code"],
        "token_endpoint_auth_methods_supported": ["none"],
    }))
}

#[derive(Deserialize)]
pub struct RegisterBody {
    client_name: String,
    redirect_uris: Vec<String>,
}

#[derive(Serialize)]
pub struct Registered {
    client_id: String,
    client_name: String,
    redirect_uris: Vec<String>,
}

/// RFC 7591 public client.
#[utoipa::path(post, path = "/oauth/register", operation_id = "post_oauth_register", tag = "oauth", summary = "Dynamic client registration", responses((status = 200, description = "ok")))]
pub async fn register(
    State(state): State<AppState>,
    Json(body): Json<RegisterBody>,
) -> Result<(StatusCode, Json<Registered>), ApiError> {
    if body.client_name.trim().is_empty() || body.redirect_uris.is_empty() {
        return Err(ApiError::Validation(vec![orbiteus_core::FieldError {
            pointer: "/redirect_uris".into(),
            message: "required".into(),
        }]));
    }
    let client_id = random_client_id();
    let id = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_oauth_clients (id, client_id, client_name, redirect_uris)
        VALUES ($1,$2,$3,$4)
        "#,
    )
    .bind(id)
    .bind(&client_id)
    .bind(body.client_name.trim())
    .bind(&body.redirect_uris)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok((
        StatusCode::CREATED,
        Json(Registered {
            client_id,
            client_name: body.client_name.trim().into(),
            redirect_uris: body.redirect_uris,
        }),
    ))
}

#[derive(Deserialize)]
pub struct AuthorizeQuery {
    client_id: String,
    redirect_uri: String,
    code_challenge: String,
    #[serde(default)]
    code_challenge_method: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    response_type: String,
}

/// Redirect to SPA consent (or login).
#[utoipa::path(get, path = "/oauth/authorize", operation_id = "get_oauth_authorize", tag = "oauth", summary = "Authorize redirect", responses((status = 200, description = "ok")))]
pub async fn authorize(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(q): Query<AuthorizeQuery>,
) -> Result<Redirect, ApiError> {
    if q.response_type != "code" && !q.response_type.is_empty() {
        return Err(ApiError::Query("response_type must be code".into()));
    }
    if q.code_challenge_method != "S256" {
        return Err(ApiError::Query("code_challenge_method must be S256".into()));
    }
    ensure_redirect(&state, &q.client_id, &q.redirect_uri).await?;
    let next = format!(
        "/oauth/consent?client_id={}&redirect_uri={}&code_challenge={}&code_challenge_method=S256&state={}&response_type=code",
        enc(&q.client_id),
        enc(&q.redirect_uri),
        enc(&q.code_challenge),
        enc(&q.state),
    );
    if jar.get("orb_at").is_none() {
        return Ok(Redirect::to(&format!("/login?next={}", enc(&next))));
    }
    Ok(Redirect::to(&next))
}

#[derive(Deserialize)]
pub struct DecisionBody {
    approve: bool,
    client_id: String,
    redirect_uri: String,
    code_challenge: String,
    #[serde(default)]
    state: String,
}

/// Cookie + CSRF: approve or deny.
#[utoipa::path(post, path = "/oauth/authorize/decision", operation_id = "post_oauth_authorize_decision", tag = "oauth", summary = "Consent decision", responses((status = 200, description = "ok")))]
pub async fn decision(
    State(state): State<AppState>,
    CookieSession(user): CookieSession,
    Json(body): Json<DecisionBody>,
) -> Result<Redirect, ApiError> {
    ensure_redirect(&state, &body.client_id, &body.redirect_uri).await?;
    if !body.approve {
        let mut loc = body.redirect_uri.clone();
        loc.push_str("?error=access_denied");
        if !body.state.is_empty() {
            loc.push_str("&state=");
            loc.push_str(&enc(&body.state));
        }
        return Ok(Redirect::to(&loc));
    }
    let code = format!("oc_{}", URL_SAFE_NO_PAD.encode(random_bytes(32)));
    let hash = refresh_hash(&code);
    sqlx::query(
        r#"
        INSERT INTO kernel_oauth_codes (
            code_hash, client_id, tenant_id, user_id, redirect_uri, code_challenge, expires_at
        ) VALUES ($1,$2,$3,$4,$5,$6,$7)
        "#,
    )
    .bind(&hash)
    .bind(&body.client_id)
    .bind(user.principal.tenant_id)
    .bind(user.principal.user_id)
    .bind(&body.redirect_uri)
    .bind(&body.code_challenge)
    .bind(OffsetDateTime::now_utc() + Duration::seconds(60))
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut loc = format!("{}?code={}", body.redirect_uri, enc(&code));
    if !body.state.is_empty() {
        loc.push_str("&state=");
        loc.push_str(&enc(&body.state));
    }
    Ok(Redirect::to(&loc))
}

#[derive(Deserialize, Default)]
pub struct TokenForm {
    grant_type: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    redirect_uri: String,
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    code_verifier: String,
    #[serde(default)]
    refresh_token: String,
}

/// `authorization_code` and `refresh_token`.
#[utoipa::path(post, path = "/oauth/token", operation_id = "post_oauth_token", tag = "oauth", summary = "Token", responses((status = 200, description = "ok")))]
pub async fn token(State(state): State<AppState>, Form(form): Form<TokenForm>) -> Response {
    match form.grant_type.as_str() {
        "authorization_code" => match exchange_code(&state, &form).await {
            Ok(body) => (StatusCode::OK, Json(body)).into_response(),
            Err(e) => token_err(e),
        },
        "refresh_token" => match rotate_grant(&state, &form).await {
            Ok(body) => (StatusCode::OK, Json(body)).into_response(),
            Err(e) => token_err(e),
        },
        _ => token_err("unsupported_grant_type"),
    }
}

fn token_err(error: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": error }))).into_response()
}

async fn exchange_code(state: &AppState, form: &TokenForm) -> Result<Value, &'static str> {
    if form.code.is_empty() || form.code_verifier.is_empty() {
        return Err("invalid_request");
    }
    let hash = refresh_hash(&form.code);
    let row = sqlx::query(
        r#"
        SELECT client_id, tenant_id, user_id, redirect_uri, code_challenge, expires_at, used_at
        FROM kernel_oauth_codes WHERE code_hash = $1
        "#,
    )
    .bind(&hash)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|_| "server_error")?;
    let Some(row) = row else {
        return Err("invalid_grant");
    };
    let used: Option<OffsetDateTime> = row.try_get("used_at").map_err(|_| "server_error")?;
    let exp: OffsetDateTime = row.try_get("expires_at").map_err(|_| "server_error")?;
    if used.is_some() || exp < OffsetDateTime::now_utc() {
        return Err("invalid_grant");
    }
    let client_id: String = row.try_get("client_id").map_err(|_| "server_error")?;
    let redirect: String = row.try_get("redirect_uri").map_err(|_| "server_error")?;
    if client_id != form.client_id || redirect != form.redirect_uri {
        return Err("invalid_grant");
    }
    let challenge: String = row.try_get("code_challenge").map_err(|_| "server_error")?;
    if s256(&form.code_verifier) != challenge {
        return Err("invalid_grant");
    }
    sqlx::query("UPDATE kernel_oauth_codes SET used_at = now() WHERE code_hash = $1")
        .bind(&hash)
        .execute(&state.sqlx)
        .await
        .map_err(|_| "server_error")?;
    let tenant_id: Uuid = row.try_get("tenant_id").map_err(|_| "server_error")?;
    let user_id: Uuid = row.try_get("user_id").map_err(|_| "server_error")?;
    issue_tokens(state, &client_id, tenant_id, user_id).await
}

async fn rotate_grant(state: &AppState, form: &TokenForm) -> Result<Value, &'static str> {
    if form.refresh_token.is_empty() {
        return Err("invalid_request");
    }
    let hash = refresh_hash(&form.refresh_token);
    let mut tx = state.sqlx.begin().await.map_err(|_| "server_error")?;
    let row = sqlx::query(
        r#"
        SELECT id, client_id, tenant_id, user_id, refresh_expires_at, rotated_at, revoked_at
        FROM kernel_oauth_grants WHERE refresh_hash = $1 FOR UPDATE
        "#,
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| "server_error")?;
    let Some(row) = row else {
        tx.commit().await.ok();
        return Err("invalid_grant");
    };
    let client_id: String = row.try_get("client_id").map_err(|_| "server_error")?;
    if !form.client_id.is_empty() && form.client_id != client_id {
        tx.commit().await.ok();
        return Err("invalid_grant");
    }
    let tenant_id: Uuid = row.try_get("tenant_id").map_err(|_| "server_error")?;
    let user_id: Uuid = row.try_get("user_id").map_err(|_| "server_error")?;
    let rotated: Option<OffsetDateTime> = row.try_get("rotated_at").map_err(|_| "server_error")?;
    let revoked: Option<OffsetDateTime> = row.try_get("revoked_at").map_err(|_| "server_error")?;
    if rotated.is_some() || revoked.is_some() {
        sqlx::query(
            "UPDATE kernel_oauth_grants SET revoked_at = now() WHERE client_id = $1 AND user_id = $2 AND revoked_at IS NULL",
        )
        .bind(&client_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| "server_error")?;
        tx.commit().await.ok();
        return Err("invalid_grant");
    }
    let exp: OffsetDateTime = row
        .try_get("refresh_expires_at")
        .map_err(|_| "server_error")?;
    if exp < OffsetDateTime::now_utc() {
        tx.commit().await.ok();
        return Err("invalid_grant");
    }
    let old_id: Uuid = row.try_get("id").map_err(|_| "server_error")?;
    sqlx::query("UPDATE kernel_oauth_grants SET rotated_at = now() WHERE id = $1")
        .bind(old_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| "server_error")?;
    tx.commit().await.map_err(|_| "server_error")?;
    issue_tokens(state, &client_id, tenant_id, user_id).await
}

async fn issue_tokens(
    state: &AppState,
    client_id: &str,
    tenant_id: Uuid,
    user_id: Uuid,
) -> Result<Value, &'static str> {
    let refresh_plain = format!("or_{}", URL_SAFE_NO_PAD.encode(random_bytes(32)));
    let id = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_oauth_grants (
            id, client_id, tenant_id, user_id, refresh_hash, refresh_expires_at
        ) VALUES ($1,$2,$3,$4,$5,$6)
        "#,
    )
    .bind(id)
    .bind(client_id)
    .bind(tenant_id)
    .bind(user_id)
    .bind(refresh_hash(&refresh_plain))
    .bind(OffsetDateTime::now_utc() + Duration::days(30))
    .execute(&state.sqlx)
    .await
    .map_err(|_| "server_error")?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let claims = AccessClaims {
        iss: state.cfg.public_url.clone(),
        sub: user_id,
        tid: tenant_id,
        sid: None,
        act: "ai".into(),
        iat: now,
        exp: now + 3600,
        jti: new_id(),
        cid: Some(client_id.into()),
    };
    let access = encode_access(&state.cfg, &claims).map_err(|_| "server_error")?;
    Ok(json!({
        "access_token": access,
        "token_type": "Bearer",
        "expires_in": 3600,
        "refresh_token": refresh_plain,
    }))
}

async fn ensure_redirect(state: &AppState, client_id: &str, uri: &str) -> Result<(), ApiError> {
    let uris: Option<Vec<String>> =
        sqlx::query_scalar("SELECT redirect_uris FROM kernel_oauth_clients WHERE client_id = $1")
            .bind(client_id)
            .fetch_optional(&state.sqlx)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
    let Some(uris) = uris else {
        return Err(ApiError::NotFound);
    };
    if !uris.iter().any(|u| u == uri) {
        return Err(ApiError::Query("redirect_uri mismatch".into()));
    }
    Ok(())
}

#[derive(Serialize)]
pub struct GrantOut {
    id: Uuid,
    client_id: String,
    client_name: String,
    created_at: String,
}

/// `GET /api/v2/auth/oauth-grants`.
#[utoipa::path(get, path = "/api/v2/auth/oauth-grants", operation_id = "get_api_v2_auth_oauth_grants", tag = "auth", summary = "Connected apps", responses((status = 200, description = "ok")))]
pub async fn list_grants(
    State(state): State<AppState>,
    CookieSession(user): CookieSession,
) -> Result<Json<Vec<GrantOut>>, ApiError> {
    let rows = sqlx::query(
        r#"
        SELECT g.id, g.client_id, c.client_name, g.created_at
        FROM kernel_oauth_grants g
        JOIN kernel_oauth_clients c ON c.client_id = g.client_id
        WHERE g.user_id = $1 AND g.revoked_at IS NULL AND g.rotated_at IS NULL
        ORDER BY g.created_at DESC
        "#,
    )
    .bind(user.principal.user_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        let created: OffsetDateTime = row
            .try_get("created_at")
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        out.push(GrantOut {
            id: row
                .try_get("id")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
            client_id: row
                .try_get("client_id")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
            client_name: row
                .try_get("client_name")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
            created_at: created
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default(),
        });
    }
    Ok(Json(out))
}

/// `DELETE /api/v2/auth/oauth-grants/{id}`.
#[utoipa::path(delete, path = "/api/v2/auth/oauth-grants/{id}", operation_id = "delete_api_v2_auth_oauth_grants_id", tag = "auth", summary = "Revoke grant", responses((status = 200, description = "ok")))]
pub async fn revoke_grant(
    State(state): State<AppState>,
    CookieSession(user): CookieSession,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let n = sqlx::query(
        r#"
        UPDATE kernel_oauth_grants SET revoked_at = now()
        WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL
        "#,
    )
    .bind(id)
    .bind(user.principal.user_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

fn s256(verifier: &str) -> String {
    let d = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(d)
}

fn random_bytes(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    rand::fill(b.as_mut_slice());
    b
}

fn random_client_id() -> String {
    URL_SAFE_NO_PAD.encode(random_bytes(18))[..24].to_string()
}

fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                o.push(b as char);
            }
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}
