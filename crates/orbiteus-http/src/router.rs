//! Axum router: health, metrics, system status, auth, 404 problem+json.

use axum::Router;
use axum::http::{HeaderName, HeaderValue, Request};
use axum::middleware;
use axum::routing::{delete, get, post, put};
use orbiteus_core::new_id;
use tower_http::request_id::{
    MakeRequestId, PropagateRequestIdLayer, RequestId, SetRequestIdLayer,
};
use tower_http::trace::TraceLayer;

use crate::admin::{
    create_user, get_settings, get_user, list_roles, list_users, patch_user, put_roles, put_setting,
};
use crate::auth::{
    change_password, create_token, csrf_middleware, list_tokens, login, logout, me, refresh,
    revoke_token, totp_confirm, totp_disable, totp_enroll,
};
use crate::error::ApiError;
use crate::health::{live, ready};
use crate::metrics::metrics;
use crate::objects::{
    create_object, delete_object, get_object, list_objects, patch_object, schema_objects,
};
use crate::openapi::openapi_json;
use crate::state::AppState;
use crate::status::system_status;

const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

#[derive(Clone, Default)]
struct MakeRequestV7;

impl MakeRequestId for MakeRequestV7 {
    fn make_request_id<B>(&mut self, _request: &Request<B>) -> Option<RequestId> {
        let id = new_id().to_string();
        HeaderValue::from_str(&id).ok().map(RequestId::from)
    }
}

async fn not_found() -> ApiError {
    ApiError::NotFound
}

/// Kernel HTTP surface (T03 + T04).
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .route("/metrics", get(metrics))
        .route("/api/v2/system/status", get(system_status))
        .route("/api/v2/auth/login", post(login))
        .route("/api/v2/auth/refresh", post(refresh))
        .route("/api/v2/auth/logout", post(logout))
        .route("/api/v2/auth/me", get(me))
        .route("/api/v2/auth/password", post(change_password))
        .route("/api/v2/auth/totp/enroll", post(totp_enroll))
        .route("/api/v2/auth/totp/confirm", post(totp_confirm))
        .route("/api/v2/auth/totp/disable", post(totp_disable))
        .route("/api/v2/auth/tokens", get(list_tokens).post(create_token))
        .route("/api/v2/auth/tokens/{id}", delete(revoke_token))
        .route("/api/v2/admin/users", get(list_users).post(create_user))
        .route("/api/v2/admin/users/{id}", get(get_user).patch(patch_user))
        .route("/api/v2/admin/users/{id}/roles", put(put_roles))
        .route("/api/v2/admin/roles", get(list_roles))
        .route("/api/v2/admin/settings", get(get_settings))
        .route("/api/v2/admin/settings/{key}", put(put_setting))
        .route("/api/v2/schema/objects", get(schema_objects))
        .route("/api/v2/openapi.json", get(openapi_json))
        .route(
            "/api/v2/objects/{module}/{object}",
            get(list_objects).post(create_object),
        )
        .route(
            "/api/v2/objects/{module}/{object}/{id}",
            get(get_object).patch(patch_object).delete(delete_object),
        )
        .fallback(not_found)
        .with_state(state)
        .layer(middleware::from_fn(csrf_middleware))
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(X_REQUEST_ID))
        .layer(SetRequestIdLayer::new(X_REQUEST_ID, MakeRequestV7))
}
