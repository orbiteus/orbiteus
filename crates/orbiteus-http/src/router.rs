//! Axum router: health, metrics, system status, auth, 404 problem+json.

use axum::Router;
use axum::http::{HeaderName, HeaderValue, Request};
use axum::middleware;
use axum::routing::get;
use orbiteus_core::new_id;
use tower_http::request_id::{
    MakeRequestId, PropagateRequestIdLayer, RequestId, SetRequestIdLayer,
};
use tower_http::trace::TraceLayer;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::auth::csrf_middleware;
use crate::cache_headers;
use crate::mcp;
use crate::rate_layer::RateLimitLayer;
use crate::request_id;
use crate::state::AppState;

const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

#[derive(Clone, Default)]
struct MakeRequestV7;

impl MakeRequestId for MakeRequestV7 {
    fn make_request_id<B>(&mut self, _request: &Request<B>) -> Option<RequestId> {
        let id = new_id().to_string();
        HeaderValue::from_str(&id).ok().map(RequestId::from)
    }
}

/// Kernel HTTP surface (T03 + T04). Paths come from `#[utoipa::path]` via `routes!()`.
pub fn router(state: AppState) -> Router {
    let rate = RateLimitLayer {
        state: state.clone(),
    };
    let api =
        OpenApiRouter::<AppState>::with_openapi(utoipa::openapi::OpenApiBuilder::new().build())
            .routes(routes!(crate::health::live))
            .routes(routes!(crate::health::ready))
            .routes(routes!(crate::metrics::metrics))
            .routes(routes!(crate::status::system_status))
            .routes(routes!(crate::oauth::protected_resource))
            .routes(routes!(crate::oauth::authorization_server))
            .routes(routes!(crate::oauth::register))
            .routes(routes!(crate::oauth::authorize))
            .routes(routes!(crate::oauth::decision))
            .routes(routes!(crate::oauth::token))
            .routes(routes!(crate::oauth::list_grants))
            .routes(routes!(crate::oauth::revoke_grant))
            .routes(routes!(crate::branding::branding))
            .routes(routes!(crate::branding::branding_logo))
            .routes(routes!(
                crate::branding::admin_get,
                crate::branding::admin_put
            ))
            .routes(routes!(crate::oidc::oidc_config))
            .routes(routes!(crate::oidc::start))
            .routes(routes!(crate::oidc::callback))
            .routes(routes!(crate::auth::login::login))
            .routes(routes!(crate::auth::refresh::refresh))
            .routes(routes!(crate::auth::handlers::logout))
            .routes(routes!(
                crate::auth::handlers::me,
                crate::auth::handlers::patch_me
            ))
            .routes(routes!(crate::auth::handlers::change_password))
            .routes(routes!(crate::password_reset::forgot))
            .routes(routes!(crate::password_reset::reset))
            .routes(routes!(crate::auth::totp::enroll))
            .routes(routes!(crate::auth::totp::confirm))
            .routes(routes!(crate::auth::totp::disable))
            .routes(routes!(
                crate::auth::tokens::list_tokens,
                crate::auth::tokens::create_token
            ))
            .routes(routes!(crate::auth::tokens::revoke_token))
            .routes(routes!(
                crate::admin::users::list_users,
                crate::admin::users::create_user
            ))
            .routes(routes!(
                crate::admin::users::get_user,
                crate::admin::users::patch_user
            ))
            .routes(routes!(crate::admin::users::put_roles))
            .routes(routes!(crate::admin::users::put_companies))
            .routes(routes!(crate::admin::roles::list_roles))
            .routes(routes!(crate::admin::access::list_access))
            .routes(routes!(crate::admin::access::list_rules))
            .routes(routes!(crate::admin::modules::list))
            .routes(routes!(crate::admin::modules::put))
            .routes(routes!(crate::admin::mail::get, crate::admin::mail::put))
            .routes(routes!(crate::admin::mail::test_send))
            .routes(routes!(crate::admin::schedules::list))
            .routes(routes!(crate::admin::schedules::patch))
            .routes(routes!(crate::admin::schedules::run_now))
            .routes(routes!(crate::admin::sequences::list))
            .routes(routes!(crate::webhooks::list, crate::webhooks::create))
            .routes(routes!(crate::webhooks::patch, crate::webhooks::delete))
            .routes(routes!(crate::webhooks::test))
            .routes(routes!(crate::webhooks::deliveries))
            .routes(routes!(crate::attachments::admin_list))
            .routes(routes!(
                crate::agents::list_credentials,
                crate::agents::create_credential
            ))
            .routes(routes!(crate::agents::delete_credential))
            .routes(routes!(crate::agents::test_credential))
            .routes(routes!(crate::agents::list, crate::agents::create_agent))
            .routes(routes!(
                crate::agents::admin_list,
                crate::agents::admin_create_agent
            ))
            .routes(routes!(
                crate::agents::get_agent,
                crate::agents::patch_agent,
                crate::agents::delete_agent
            ))
            .routes(routes!(crate::agents::start_run))
            .routes(routes!(crate::agents::list_runs))
            .routes(routes!(crate::agents::get_run))
            .routes(routes!(crate::agents::cancel))
            .routes(routes!(crate::evals::eval_draft))
            .routes(routes!(
                crate::evals::list_suites,
                crate::evals::create_suite
            ))
            .routes(routes!(crate::evals::list_cases, crate::evals::add_case))
            .routes(routes!(crate::evals::run_suite))
            .routes(routes!(crate::evals::results))
            .routes(routes!(crate::intelligence::export))
            .routes(routes!(crate::portal::create_share))
            .routes(routes!(crate::portal::revoke_share))
            .routes(routes!(crate::portal::exchange))
            .routes(routes!(crate::portal::record))
            .routes(routes!(
                crate::portal::comments_get,
                crate::portal::comments_post
            ))
            .routes(routes!(
                crate::portal::attachments_get,
                crate::portal::attachments_post
            ))
            .routes(routes!(crate::portal::attachments_download))
            .routes(routes!(crate::admin::audit::list_audit))
            .routes(routes!(crate::admin::settings::get_settings))
            .routes(routes!(crate::admin::settings::put_setting))
            .routes(routes!(
                crate::admin::connectors::list_connectors,
                crate::admin::connectors::create_connector
            ))
            .routes(routes!(
                crate::admin::connectors::get_connector,
                crate::admin::connectors::patch_connector,
                crate::admin::connectors::delete_connector
            ))
            .routes(routes!(crate::admin::connectors::test_connector))
            .routes(routes!(crate::admin::connectors::sync_connector))
            .routes(routes!(crate::knowledge::search_http))
            .routes(routes!(crate::knowledge::upload))
            .routes(routes!(crate::knowledge::download))
            .routes(routes!(crate::knowledge::reindex))
            .routes(routes!(crate::actions::list_actions))
            .routes(routes!(crate::actions::invoke_action))
            .routes(routes!(crate::actions::list_runs))
            .routes(routes!(crate::actions::get_run))
            .routes(routes!(crate::actions::reject_run))
            .routes(routes!(crate::objects::schema::schema_objects))
            .routes(routes!(crate::realtime::sse))
            .routes(routes!(crate::openapi::openapi_json))
            .routes(routes!(crate::openapi::swagger_ui))
            .routes(routes!(crate::openapi::redoc_ui))
            .routes(routes!(
                crate::objects::handlers::list_objects,
                crate::objects::handlers::create_object
            ))
            .routes(routes!(crate::objects::aggregate::aggregate))
            .routes(routes!(crate::objects::semantic::semantic_search))
            .routes(routes!(
                crate::objects::handlers::get_object,
                crate::objects::handlers::patch_object,
                crate::objects::handlers::delete_object
            ))
            .routes(routes!(
                crate::attachments::list_for_record,
                crate::attachments::upload_for_record
            ))
            .routes(routes!(crate::portal::list_shares))
            .routes(routes!(
                crate::portal::object_comments_get,
                crate::portal::object_comments_post
            ))
            .routes(routes!(crate::attachments::download))
            .routes(routes!(crate::attachments::delete))
            .routes(routes!(crate::attachments::to_knowledge));
    crate::openapi::install_kernel_spec(api.get_openapi().clone());
    let (inner, _) = api
        .nest_service("/mcp", mcp::service(state.clone()))
        .route("/", get(crate::spa::index))
        .fallback(crate::spa::fallback)
        .split_for_parts();
    inner
        .with_state(state.clone())
        .layer(middleware::from_fn_with_state(state, mcp::mcp_auth))
        .layer(middleware::from_fn(csrf_middleware))
        .layer(rate)
        .layer(middleware::from_fn(request_id::scope))
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(X_REQUEST_ID))
        .layer(SetRequestIdLayer::new(X_REQUEST_ID, MakeRequestV7))
        .layer(middleware::from_fn(cache_headers::attach))
}
