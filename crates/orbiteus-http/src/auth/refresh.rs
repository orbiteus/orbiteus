//! `POST /api/v2/auth/refresh`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum_extra::extract::cookie::CookieJar;
use orbiteus_auth::jwt::AccessClaims;
use orbiteus_auth::{RotateResult, encode_access, random_csrf, revoke_family, rotate_refresh};
use orbiteus_core::{Actor, AuthMethod, Principal, new_id};
use orbiteus_store::audit::{AuditEntry, Outcome, record_standalone};
use time::OffsetDateTime;

use super::cookies;
use super::meta::LoginMeta;
use crate::error::ApiError;
use crate::state::AppState;

/// Rotate `orb_rt`; CSRF is enforced in middleware.
#[utoipa::path(post, path = "/api/v2/auth/refresh", operation_id = "post_api_v2_auth_refresh", tag = "auth", summary = "Refresh", responses((status = 200, description = "ok")))]
pub async fn refresh(State(state): State<AppState>, jar: CookieJar, meta: LoginMeta) -> Response {
    let Some(plain) = jar.get("orb_rt").map(|c| c.value().to_string()) else {
        return fail(
            cookies::clear_session(jar, &state.cfg),
            ApiError::SessionExpired,
        );
    };
    let outcome = match rotate_refresh(
        &state.sqlx,
        &plain,
        state.cfg.refresh_ttl_secs,
        Some(&meta.ip),
        meta.user_agent.as_deref(),
    )
    .await
    {
        Ok(o) => o,
        Err(e) => return ApiError::Internal(e.to_string()).into_response(),
    };
    match outcome {
        RotateResult::Rotated(session) => {
            let now = OffsetDateTime::now_utc().unix_timestamp();
            let claims = AccessClaims {
                iss: state.cfg.public_url.clone(),
                sub: session.user_id,
                tid: session.tenant_id,
                sid: Some(session.id),
                act: "user".into(),
                iat: now,
                exp: now + state.cfg.access_ttl_secs as i64,
                jti: new_id(),
                cid: None,
            };
            let jwt = match encode_access(&state.cfg, &claims) {
                Ok(t) => t,
                Err(e) => return ApiError::Internal(e.to_string()).into_response(),
            };
            let csrf = jar
                .get("orb_csrf")
                .map(|c| c.value().to_string())
                .unwrap_or_else(random_csrf);
            let jar = cookies::set_session(jar, &state.cfg, &jwt, &session.refresh_plain, &csrf);
            (jar, StatusCode::NO_CONTENT).into_response()
        }
        RotateResult::Reuse {
            family_id,
            tenant_id,
            user_id,
        } => {
            if let Err(e) = revoke_family(&state.sqlx, family_id).await {
                return ApiError::Internal(e.to_string()).into_response();
            }
            let principal = Principal {
                user_id,
                tenant_id,
                actor: Actor::User,
                auth: AuthMethod::Cookie,
                is_superadmin: false,
                request_id: meta.request_id,
            };
            if let Err(e) = record_standalone(
                &state.sqlx,
                AuditEntry {
                    principal: &principal,
                    object: Some("kernel.session"),
                    record_id: Some(family_id),
                    operation: "auth.refresh_reuse",
                    action_id: None,
                    outcome: Outcome::Denied,
                    diff: None,
                    metadata: serde_json::json!({}),
                },
            )
            .await
            {
                return ApiError::Internal(e.to_string()).into_response();
            }
            fail(
                cookies::clear_session(jar, &state.cfg),
                ApiError::Unauthenticated,
            )
        }
        RotateResult::Expired => fail(
            cookies::clear_session(jar, &state.cfg),
            ApiError::SessionExpired,
        ),
    }
}

fn fail(jar: CookieJar, err: ApiError) -> Response {
    (jar, err).into_response()
}
