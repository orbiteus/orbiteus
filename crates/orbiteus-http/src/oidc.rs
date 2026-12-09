//! OIDC login (T28).

use axum::extract::{Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::CookieJar;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use orbiteus_auth::jwt::AccessClaims;
use orbiteus_auth::password::SSO_HASH;
use orbiteus_auth::{create_session, encode_access, random_csrf};
use orbiteus_core::{Actor, AuthMethod, Principal, new_id};
use orbiteus_store::audit::{AuditEntry, Outcome, record_standalone};
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::Row;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::auth::cookies;
use crate::auth::meta::LoginMeta;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Serialize, Deserialize)]
struct Pending {
    state: String,
    nonce: String,
    verifier: String,
    next: String,
}

#[derive(Deserialize)]
pub struct StartQ {
    #[serde(default)]
    next: Option<String>,
}

#[derive(Deserialize)]
pub struct CallbackQ {
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct IdClaims {
    iss: String,
    aud: Aud,
    #[allow(dead_code)]
    exp: i64,
    nonce: Option<String>,
    sub: String,
    email: Option<String>,
    email_verified: Option<bool>,
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Aud {
    One(String),
    Many(Vec<String>),
}

impl Aud {
    fn contains(&self, id: &str) -> bool {
        match self {
            Self::One(s) => s == id,
            Self::Many(v) => v.iter().any(|s| s == id),
        }
    }
}

/// Public `{ enabled, label }`.
#[utoipa::path(get, path = "/api/v2/auth/oidc/config", operation_id = "get_api_v2_auth_oidc_config", tag = "auth", summary = "OIDC discovery for SPA", responses((status = 200, description = "ok")))]
pub async fn oidc_config(State(state): State<AppState>) -> axum::Json<Value> {
    match &state.cfg.oidc {
        Some(o) => axum::Json(serde_json::json!({ "enabled": true, "label": o.label })),
        None => axum::Json(serde_json::json!({ "enabled": false })),
    }
}

/// Redirect to the IdP.
#[utoipa::path(get, path = "/api/v2/auth/oidc/start", operation_id = "get_api_v2_auth_oidc_start", tag = "auth", summary = "Start OIDC login", responses((status = 200, description = "ok")))]
pub async fn start(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(q): Query<StartQ>,
) -> Result<Response, ApiError> {
    let Some(oidc) = &state.cfg.oidc else {
        return Err(ApiError::NotFound);
    };
    let disc = discover(&state, &oidc.issuer).await?;
    let auth = disc
        .get("authorization_endpoint")
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::Internal("oidc authorize".into()))?;
    let state_s = random_token();
    let nonce = random_token();
    let verifier = random_token();
    let challenge = pkce_s256(&verifier);
    let next = safe_next(q.next.as_deref());
    let pending = Pending {
        state: state_s.clone(),
        nonce,
        verifier,
        next,
    };
    let blob = orbiteus_auth::crypto::encrypt(
        &state.cfg,
        &serde_json::to_vec(&pending).map_err(|e| ApiError::Internal(e.to_string()))?,
    )
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let cookie_val = URL_SAFE_NO_PAD.encode(&blob);
    let jar = cookies::set_oidc(jar, &state.cfg, cookie_val);
    let redirect = format!(
        "{auth}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&nonce={}&code_challenge={}&code_challenge_method=S256",
        urlenc(&oidc.client_id),
        urlenc(&redirect_uri(&state)),
        urlenc("openid email profile"),
        urlenc(&state_s),
        urlenc(&pending.nonce),
        urlenc(&challenge),
    );
    Ok((jar, Redirect::to(&redirect)).into_response())
}

/// Finish login.
#[utoipa::path(get, path = "/api/v2/auth/oidc/callback", operation_id = "get_api_v2_auth_oidc_callback", tag = "auth", summary = "OIDC callback", responses((status = 200, description = "ok")))]
pub async fn callback(
    State(state): State<AppState>,
    jar: CookieJar,
    meta: LoginMeta,
    Query(q): Query<CallbackQ>,
) -> Response {
    match callback_inner(&state, jar, meta, q).await {
        Ok(r) => r,
        Err(code) => Redirect::to(&format!("/login?error={code}")).into_response(),
    }
}

async fn callback_inner(
    state: &AppState,
    jar: CookieJar,
    meta: LoginMeta,
    q: CallbackQ,
) -> Result<Response, &'static str> {
    let Some(oidc) = &state.cfg.oidc else {
        return Err("auth.unauthenticated");
    };
    if q.error.is_some() {
        return Err("auth.unauthenticated");
    }
    let pending = pending_from_jar(state, &jar)?;
    let jar = cookies::clear_oidc(jar, &state.cfg);
    let code = q.code.as_deref().ok_or("auth.oidc_state")?;
    let state_q = q.state.as_deref().ok_or("auth.oidc_state")?;
    if state_q != pending.state {
        return Err("auth.oidc_state");
    }
    let disc = discover(state, &oidc.issuer)
        .await
        .map_err(|_| "auth.unauthenticated")?;
    let token_ep = disc
        .get("token_endpoint")
        .and_then(Value::as_str)
        .ok_or("auth.unauthenticated")?;
    let body = format!(
        "grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&client_secret={}&code_verifier={}",
        urlenc(code),
        urlenc(&redirect_uri(state)),
        urlenc(&oidc.client_id),
        urlenc(oidc.client_secret.expose_secret()),
        urlenc(&pending.verifier),
    );
    let res = state
        .http
        .post(token_ep)
        .header(
            axum::http::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(body)
        .send()
        .await
        .map_err(|_| "auth.unauthenticated")?;
    if !res.status().is_success() {
        return Err("auth.unauthenticated");
    }
    let body: Value = res.json().await.map_err(|_| "auth.unauthenticated")?;
    let id_token = body
        .get("id_token")
        .and_then(Value::as_str)
        .ok_or("auth.unauthenticated")?;
    let claims = verify_id_token(state, oidc, &disc, id_token).await?;
    if claims.nonce.as_deref() != Some(pending.nonce.as_str()) {
        return Err("auth.oidc_state");
    }
    if claims.iss.trim_end_matches('/') != oidc.issuer.trim_end_matches('/') {
        return Err("auth.unauthenticated");
    }
    if !claims.aud.contains(&oidc.client_id) {
        return Err("auth.unauthenticated");
    }
    let email = claims.email.ok_or("auth.oidc_email_unverified")?;
    if claims.email_verified == Some(false) {
        return Err("auth.oidc_email_unverified");
    }
    if !oidc.allowed_domains.is_empty() {
        let domain = email.rsplit('@').next().unwrap_or("");
        if !oidc
            .allowed_domains
            .iter()
            .any(|d| d.eq_ignore_ascii_case(domain))
        {
            return Err("auth.oidc_domain");
        }
    }
    let user = resolve_user(
        state,
        oidc,
        &oidc.issuer,
        &claims.sub,
        &email,
        claims.name.as_deref(),
    )
    .await?;
    if !user.3 || !user.4 {
        return Err("auth.unauthenticated");
    }
    let jar = establish(state, jar, &user, &meta, oidc.session_ttl_secs)
        .await
        .map_err(|_| "auth.unauthenticated")?;
    Ok((jar, Redirect::to(&pending.next)).into_response())
}

type UserRow = (Uuid, Uuid, bool, bool, bool, String, String);

/// (id, tenant_id, is_superadmin, user_active, tenant_active, email, name)
async fn resolve_user(
    state: &AppState,
    oidc: &orbiteus_core::OidcConfig,
    issuer: &str,
    sub: &str,
    email: &str,
    name: Option<&str>,
) -> Result<UserRow, &'static str> {
    if let Some(row) = sqlx::query(
        r#"
        SELECT u.id, u.tenant_id, u.is_superadmin, u.active AS user_active, t.active AS tenant_active
        FROM kernel_user_identities i
        JOIN kernel_users u ON u.id = i.user_id
        JOIN kernel_tenants t ON t.id = u.tenant_id
        WHERE i.issuer = $1 AND i.subject = $2
        "#,
    )
    .bind(issuer)
    .bind(sub)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|_| "auth.unauthenticated")?
    {
        let id: Uuid = row.try_get("id").map_err(|_| "auth.unauthenticated")?;
        touch_identity(state, issuer, sub).await?;
        return Ok((
            id,
            row.try_get("tenant_id").map_err(|_| "auth.unauthenticated")?,
            row.try_get("is_superadmin").map_err(|_| "auth.unauthenticated")?,
            row.try_get("user_active").map_err(|_| "auth.unauthenticated")?,
            row.try_get("tenant_active").map_err(|_| "auth.unauthenticated")?,
            email.to_string(),
            name.unwrap_or("").into(),
        ));
    }
    if let Some(row) = sqlx::query(
        r#"
        SELECT u.id, u.tenant_id, u.is_superadmin, u.active AS user_active, t.active AS tenant_active, u.email, u.name
        FROM kernel_users u
        JOIN kernel_tenants t ON t.id = u.tenant_id
        WHERE lower(u.email) = lower($1)
        "#,
    )
    .bind(email)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|_| "auth.unauthenticated")?
    {
        let id: Uuid = row.try_get("id").map_err(|_| "auth.unauthenticated")?;
        insert_identity(state, id, issuer, sub, email).await?;
        return Ok((
            id,
            row.try_get("tenant_id").map_err(|_| "auth.unauthenticated")?,
            row.try_get("is_superadmin").map_err(|_| "auth.unauthenticated")?,
            row.try_get("user_active").map_err(|_| "auth.unauthenticated")?,
            row.try_get("tenant_active").map_err(|_| "auth.unauthenticated")?,
            row.try_get("email").unwrap_or_else(|_| email.to_string()),
            row.try_get("name").unwrap_or_default(),
        ));
    }
    if !oidc.jit {
        return Err("auth.oidc_no_account");
    }
    let tenant = sqlx::query("SELECT id, active FROM kernel_tenants WHERE slug = $1")
        .bind(&oidc.tenant_slug)
        .fetch_optional(&state.sqlx)
        .await
        .map_err(|_| "auth.unauthenticated")?
        .ok_or("auth.oidc_no_account")?;
    let tid: Uuid = tenant.try_get("id").map_err(|_| "auth.unauthenticated")?;
    let t_active: bool = tenant
        .try_get("active")
        .map_err(|_| "auth.unauthenticated")?;
    let uid = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_users (id, tenant_id, email, name, password_hash)
        VALUES ($1,$2,$3,$4,$5)
        "#,
    )
    .bind(uid)
    .bind(tid)
    .bind(email)
    .bind(name.unwrap_or(email))
    .bind(SSO_HASH)
    .execute(&state.sqlx)
    .await
    .map_err(|_| "auth.unauthenticated")?;
    for role in &oidc.default_roles {
        let _ = sqlx::query(
            "INSERT INTO kernel_user_roles (tenant_id, user_id, role_code) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
        )
        .bind(tid)
        .bind(uid)
        .bind(role)
        .execute(&state.sqlx)
        .await;
    }
    insert_identity(state, uid, issuer, sub, email).await?;
    Ok((
        uid,
        tid,
        false,
        true,
        t_active,
        email.to_string(),
        name.unwrap_or(email).to_string(),
    ))
}

async fn insert_identity(
    state: &AppState,
    user_id: Uuid,
    issuer: &str,
    sub: &str,
    email: &str,
) -> Result<(), &'static str> {
    sqlx::query(
        r#"
        INSERT INTO kernel_user_identities (id, user_id, issuer, subject, email, last_login_at)
        VALUES ($1,$2,$3,$4,$5, now())
        "#,
    )
    .bind(new_id())
    .bind(user_id)
    .bind(issuer)
    .bind(sub)
    .bind(email)
    .execute(&state.sqlx)
    .await
    .map_err(|_| "auth.unauthenticated")?;
    Ok(())
}

async fn touch_identity(state: &AppState, issuer: &str, sub: &str) -> Result<(), &'static str> {
    sqlx::query(
        "UPDATE kernel_user_identities SET last_login_at = now() WHERE issuer = $1 AND subject = $2",
    )
    .bind(issuer)
    .bind(sub)
    .execute(&state.sqlx)
    .await
    .map_err(|_| "auth.unauthenticated")?;
    Ok(())
}

async fn establish(
    state: &AppState,
    jar: CookieJar,
    user: &UserRow,
    meta: &LoginMeta,
    ttl: u64,
) -> Result<CookieJar, ApiError> {
    let session = create_session(
        &state.sqlx,
        user.1,
        user.0,
        ttl,
        Some(&meta.ip),
        meta.user_agent.as_deref(),
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let claims = AccessClaims {
        iss: state.cfg.public_url.clone(),
        sub: user.0,
        tid: user.1,
        sid: Some(session.id),
        act: "user".into(),
        iat: now,
        exp: now + state.cfg.access_ttl_secs as i64,
        jti: new_id(),
        cid: None,
    };
    let jwt = encode_access(&state.cfg, &claims).map_err(|e| ApiError::Internal(e.to_string()))?;
    let csrf = random_csrf();
    sqlx::query("UPDATE kernel_users SET last_login_at = now() WHERE id = $1")
        .bind(user.0)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let principal = Principal {
        user_id: user.0,
        tenant_id: user.1,
        actor: Actor::User,
        auth: AuthMethod::Cookie,
        is_superadmin: user.2,
        request_id: meta.request_id.clone(),
    };
    record_standalone(
        &state.sqlx,
        AuditEntry {
            principal: &principal,
            object: Some("kernel.user"),
            record_id: Some(user.0),
            operation: "auth.login",
            action_id: None,
            outcome: Outcome::Ok,
            diff: None,
            metadata: serde_json::json!({ "method": "oidc" }),
        },
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(cookies::set_session(
        jar,
        &state.cfg,
        &jwt,
        &session.refresh_plain,
        &csrf,
    ))
}

async fn verify_id_token(
    state: &AppState,
    oidc: &orbiteus_core::OidcConfig,
    disc: &Value,
    token: &str,
) -> Result<IdClaims, &'static str> {
    let header = decode_header(token).map_err(|_| "auth.unauthenticated")?;
    let key = match header.alg {
        Algorithm::HS256 => DecodingKey::from_secret(oidc.client_secret.expose_secret().as_bytes())
            .map_err(|_| "auth.unauthenticated")?,
        Algorithm::RS256 => {
            let jwks_uri = disc
                .get("jwks_uri")
                .and_then(Value::as_str)
                .ok_or("auth.unauthenticated")?;
            let jwks: Value = state
                .http
                .get(jwks_uri)
                .send()
                .await
                .map_err(|_| "auth.unauthenticated")?
                .json()
                .await
                .map_err(|_| "auth.unauthenticated")?;
            let kid = header.kid.as_deref();
            let keys = jwks
                .get("keys")
                .and_then(Value::as_array)
                .ok_or("auth.unauthenticated")?;
            let k = keys
                .iter()
                .find(|k| kid.is_none_or(|id| k.get("kid").and_then(Value::as_str) == Some(id)))
                .or_else(|| keys.first())
                .ok_or("auth.unauthenticated")?;
            let n = k
                .get("n")
                .and_then(Value::as_str)
                .ok_or("auth.unauthenticated")?;
            let e = k
                .get("e")
                .and_then(Value::as_str)
                .ok_or("auth.unauthenticated")?;
            DecodingKey::from_rsa_components(n, e).map_err(|_| "auth.unauthenticated")?
        }
        _ => return Err("auth.unauthenticated"),
    };
    let mut val = Validation::new(header.alg);
    val.validate_aud = false;
    val.set_issuer(std::slice::from_ref(&oidc.issuer));
    val.validate_exp = true;
    let data = decode::<IdClaims>(token, &key, &val).map_err(|_| "auth.unauthenticated")?;
    Ok(data.claims)
}

async fn discover(state: &AppState, issuer: &str) -> Result<Value, ApiError> {
    let url = format!(
        "{}/.well-known/openid-configuration",
        issuer.trim_end_matches('/')
    );
    let res = state
        .http
        .get(url)
        .send()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if !res.status().is_success() {
        return Err(ApiError::Internal("oidc discovery".into()));
    }
    res.json()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))
}

fn pending_from_jar(state: &AppState, jar: &CookieJar) -> Result<Pending, &'static str> {
    let raw = jar
        .get("orb_oidc")
        .map(|c| c.value())
        .ok_or("auth.oidc_state")?;
    let blob = URL_SAFE_NO_PAD.decode(raw).map_err(|_| "auth.oidc_state")?;
    let plain = orbiteus_auth::crypto::decrypt(&state.cfg, &blob).map_err(|_| "auth.oidc_state")?;
    serde_json::from_slice(&plain).map_err(|_| "auth.oidc_state")
}

fn redirect_uri(state: &AppState) -> String {
    format!(
        "{}/api/v2/auth/oidc/callback",
        state.cfg.public_url.trim_end_matches('/')
    )
}

pub(crate) fn safe_next(raw: Option<&str>) -> String {
    match raw {
        Some(s) if s.starts_with('/') && !s.starts_with("//") => s.to_string(),
        _ => "/".into(),
    }
}

fn pkce_s256(verifier: &str) -> String {
    let d = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(d)
}

fn random_token() -> String {
    let mut b = [0u8; 32];
    rand::fill(&mut b);
    URL_SAFE_NO_PAD.encode(b)
}

fn urlenc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::safe_next;

    #[test]
    fn unsafe_next_falls_back_to_root() {
        assert_eq!(safe_next(Some("/admin/users")), "/admin/users");
        assert_eq!(safe_next(Some("//evil.com")), "/");
        assert_eq!(safe_next(Some("https://evil.com")), "/");
        assert_eq!(safe_next(None), "/");
    }
}
