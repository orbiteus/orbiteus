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

use crate::actions::{
    get_run as get_action_run, invoke_action, list_actions, list_runs as list_action_runs,
};
use crate::admin::{
    create_connector, create_user, delete_connector, get_connector, get_mail, get_settings,
    get_user, list_access, list_audit, list_connectors, list_modules, list_roles, list_rules,
    list_schedules, list_sequences, list_users, patch_connector, patch_schedule, patch_user,
    put_mail, put_module, put_roles, put_setting, run_schedule, sync_connector, test_connector,
    test_mail,
};
use crate::agents::{
    cancel as cancel_agent_run, create_agent, create_credential, delete_agent, delete_credential,
    get_run as get_agent_run, list as list_agents, list_credentials, list_runs as list_agent_runs,
    patch_agent, start_run as start_agent_run, test_credential,
};
use crate::attachments::{
    admin_list as admin_attachments, delete as delete_attachment, download as download_attachment,
    list_for_record, to_knowledge, upload_for_record,
};
use crate::auth::{
    change_password, create_token, csrf_middleware, list_tokens, login, logout, me, patch_me,
    refresh, revoke_token, totp_confirm, totp_disable, totp_enroll,
};
use crate::branding::{
    admin_get as admin_branding_get, admin_put as admin_branding_put, branding, branding_logo,
};
use crate::health::{live, ready};
use crate::knowledge::{download, reindex, search_http, upload};
use crate::mcp;
use crate::metrics::metrics;
use crate::oauth::{
    authorization_server, authorize, decision, list_grants, protected_resource, register,
    revoke_grant, token,
};
use crate::objects::{
    aggregate, create_object, delete_object, get_object, list_objects, patch_object,
    schema_objects, semantic_search,
};
use crate::oidc::{callback as oidc_callback, oidc_config, start as oidc_start};
use crate::openapi::openapi_json;
use crate::password_reset::{forgot as password_forgot, reset as password_reset};
use crate::portal::{
    comments_get, comments_post, create_share, exchange as portal_exchange, list_shares,
    object_comments_get, object_comments_post, record as portal_record, revoke_share,
};
use crate::rate_layer::RateLimitLayer;
use crate::realtime;
use crate::request_id;
use crate::state::AppState;
use crate::status::system_status;
use crate::webhooks::{
    create as create_webhook, delete as delete_webhook, deliveries as webhook_deliveries,
    list as list_webhooks, patch as patch_webhook, test as test_webhook,
};

const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

#[derive(Clone, Default)]
struct MakeRequestV7;

impl MakeRequestId for MakeRequestV7 {
    fn make_request_id<B>(&mut self, _request: &Request<B>) -> Option<RequestId> {
        let id = new_id().to_string();
        HeaderValue::from_str(&id).ok().map(RequestId::from)
    }
}

/// Kernel HTTP surface (T03 + T04).
pub fn router(state: AppState) -> Router {
    let rate = RateLimitLayer {
        state: state.clone(),
    };
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .route("/metrics", get(metrics))
        .route("/api/v2/system/status", get(system_status))
        .route(
            "/.well-known/oauth-protected-resource",
            get(protected_resource),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(authorization_server),
        )
        .route("/oauth/register", post(register))
        .route("/oauth/authorize", get(authorize))
        .route("/oauth/authorize/decision", post(decision))
        .route("/oauth/token", post(token))
        .route("/api/v2/auth/oauth-grants", get(list_grants))
        .route("/api/v2/auth/oauth-grants/{id}", delete(revoke_grant))
        .route("/api/v2/branding", get(branding))
        .route("/api/v2/branding/logo", get(branding_logo))
        .route(
            "/api/v2/admin/branding",
            get(admin_branding_get).put(admin_branding_put),
        )
        .route("/api/v2/auth/oidc/config", get(oidc_config))
        .route("/api/v2/auth/oidc/start", get(oidc_start))
        .route("/api/v2/auth/oidc/callback", get(oidc_callback))
        .route("/api/v2/auth/login", post(login))
        .route("/api/v2/auth/refresh", post(refresh))
        .route("/api/v2/auth/logout", post(logout))
        .route("/api/v2/auth/me", get(me).patch(patch_me))
        .route("/api/v2/auth/password", post(change_password))
        .route("/api/v2/auth/password/forgot", post(password_forgot))
        .route("/api/v2/auth/password/reset", post(password_reset))
        .route("/api/v2/auth/totp/enroll", post(totp_enroll))
        .route("/api/v2/auth/totp/confirm", post(totp_confirm))
        .route("/api/v2/auth/totp/disable", post(totp_disable))
        .route("/api/v2/auth/tokens", get(list_tokens).post(create_token))
        .route("/api/v2/auth/tokens/{id}", delete(revoke_token))
        .route("/api/v2/admin/users", get(list_users).post(create_user))
        .route("/api/v2/admin/users/{id}", get(get_user).patch(patch_user))
        .route("/api/v2/admin/users/{id}/roles", put(put_roles))
        .route("/api/v2/admin/roles", get(list_roles))
        .route("/api/v2/admin/access", get(list_access))
        .route("/api/v2/admin/rules", get(list_rules))
        .route("/api/v2/admin/modules", get(list_modules))
        .route("/api/v2/admin/modules/{name}", put(put_module))
        .route("/api/v2/admin/mail", get(get_mail).put(put_mail))
        .route("/api/v2/admin/mail/test", post(test_mail))
        .route("/api/v2/admin/schedules", get(list_schedules))
        .route(
            "/api/v2/admin/schedules/{id}",
            axum::routing::patch(patch_schedule),
        )
        .route("/api/v2/admin/schedules/{id}/run", post(run_schedule))
        .route("/api/v2/admin/sequences", get(list_sequences))
        .route(
            "/api/v2/admin/webhooks",
            get(list_webhooks).post(create_webhook),
        )
        .route(
            "/api/v2/admin/webhooks/{id}",
            axum::routing::patch(patch_webhook).delete(delete_webhook),
        )
        .route("/api/v2/admin/webhooks/{id}/test", post(test_webhook))
        .route(
            "/api/v2/admin/webhooks/{id}/deliveries",
            get(webhook_deliveries),
        )
        .route("/api/v2/admin/attachments", get(admin_attachments))
        .route(
            "/api/v2/admin/ai/credentials",
            get(list_credentials).post(create_credential),
        )
        .route(
            "/api/v2/admin/ai/credentials/{id}",
            delete(delete_credential),
        )
        .route(
            "/api/v2/admin/ai/credentials/{id}/test",
            post(test_credential),
        )
        .route("/api/v2/agents", get(list_agents).post(create_agent))
        .route(
            "/api/v2/agents/{code}",
            axum::routing::patch(patch_agent).delete(delete_agent),
        )
        .route("/api/v2/agents/{code}/runs", post(start_agent_run))
        .route("/api/v2/agent-runs", get(list_agent_runs))
        .route("/api/v2/agent-runs/{id}", get(get_agent_run))
        .route("/api/v2/agent-runs/{id}/cancel", post(cancel_agent_run))
        .route("/api/v2/share-links", post(create_share))
        .route("/api/v2/share-links/{id}", delete(revoke_share))
        .route("/api/v2/portal/exchange", post(portal_exchange))
        .route("/api/v2/portal/record", get(portal_record))
        .route(
            "/api/v2/portal/comments",
            get(comments_get).post(comments_post),
        )
        .route("/api/v2/admin/audit", get(list_audit))
        .route("/api/v2/admin/settings", get(get_settings))
        .route("/api/v2/admin/settings/{key}", put(put_setting))
        .route(
            "/api/v2/admin/connectors",
            get(list_connectors).post(create_connector),
        )
        .route(
            "/api/v2/admin/connectors/{id}",
            get(get_connector)
                .patch(patch_connector)
                .delete(delete_connector),
        )
        .route("/api/v2/admin/connectors/{id}/test", post(test_connector))
        .route("/api/v2/admin/connectors/{id}/sync", post(sync_connector))
        .route("/api/v2/knowledge/search", post(search_http))
        .route("/api/v2/knowledge/documents/upload", post(upload))
        .route("/api/v2/knowledge/documents/{id}/file", get(download))
        .route("/api/v2/knowledge/documents/{id}/reindex", post(reindex))
        .route("/api/v2/actions", get(list_actions))
        .route("/api/v2/actions/{action_id}", post(invoke_action))
        .route("/api/v2/action-runs", get(list_action_runs))
        .route("/api/v2/action-runs/{id}", get(get_action_run))
        .route("/api/v2/schema/objects", get(schema_objects))
        .route("/api/v2/realtime/sse", get(realtime::sse))
        .route("/api/v2/openapi.json", get(openapi_json))
        .route(
            "/api/v2/objects/{module}/{object}",
            get(list_objects).post(create_object),
        )
        .route(
            "/api/v2/objects/{module}/{object}/aggregate",
            get(aggregate),
        )
        .route(
            "/api/v2/objects/{module}/{object}/semantic-search",
            post(semantic_search),
        )
        .route(
            "/api/v2/objects/{module}/{object}/{id}",
            get(get_object).patch(patch_object).delete(delete_object),
        )
        .route(
            "/api/v2/objects/{module}/{object}/{id}/attachments",
            get(list_for_record).post(upload_for_record),
        )
        .route(
            "/api/v2/objects/{module}/{object}/{id}/share-links",
            get(list_shares),
        )
        .route(
            "/api/v2/objects/{module}/{object}/{id}/comments",
            get(object_comments_get).post(object_comments_post),
        )
        .route(
            "/api/v2/attachments/{id}/download",
            get(download_attachment),
        )
        .route("/api/v2/attachments/{id}", delete(delete_attachment))
        .route("/api/v2/attachments/{id}/to-knowledge", post(to_knowledge))
        .nest_service("/mcp", mcp::service(state.clone()))
        .route("/", get(crate::spa::index))
        .fallback(crate::spa::fallback)
        .with_state(state.clone())
        .layer(middleware::from_fn_with_state(state, mcp::mcp_auth))
        .layer(middleware::from_fn(csrf_middleware))
        .layer(rate)
        .layer(middleware::from_fn(request_id::scope))
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(X_REQUEST_ID))
        .layer(SetRequestIdLayer::new(X_REQUEST_ID, MakeRequestV7))
}
