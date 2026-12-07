//! Admin principal extractor.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

/// Caller may use `/admin/*`.
pub struct AdminUser(pub AuthUser);

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        let roles = state
            .role_cache
            .get(user.principal.tenant_id, user.principal.user_id)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        if !state.policies.is_kernel_admin(&user.principal, &roles) {
            return Err(ApiError::Forbidden);
        }
        Ok(AdminUser(user))
    }
}
