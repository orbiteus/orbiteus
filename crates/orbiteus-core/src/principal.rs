//! Request principal passed to every data-touching handler.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Who initiated the request (audit `actor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    /// Human user in the SPA or API.
    User,
    /// Assistant acting as the user (D26).
    Ai,
    /// Kernel / operator CLI / scheduler.
    System,
    /// External share-link visitor.
    Portal,
}

/// How the principal authenticated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthMethod {
    /// HttpOnly cookies `orb_at` / `orb_rt`.
    Cookie,
    /// `Authorization: Bearer` access JWT.
    Bearer,
    /// Personal access token `orb_pat_…`.
    Pat,
}

/// Authenticated actor for the current request. No global current-user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal {
    /// User row id.
    pub user_id: Uuid,
    /// Tenant the request is scoped to.
    pub tenant_id: Uuid,
    /// Actor kind written to the audit log.
    pub actor: Actor,
    /// Credential type used for this request.
    pub auth: AuthMethod,
    /// Superadmin bypasses tenant RBAC checks in the engine.
    pub is_superadmin: bool,
    /// Correlation id (UUIDv7 string or incoming `X-Request-Id`).
    pub request_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::new_id;

    #[test]
    fn actor_serializes_snake_case() {
        let json = serde_json::to_string(&Actor::Ai).expect("json");
        assert_eq!(json, "\"ai\"");
    }

    #[test]
    fn principal_holds_ids() {
        let p = Principal {
            user_id: new_id(),
            tenant_id: new_id(),
            actor: Actor::User,
            auth: AuthMethod::Cookie,
            is_superadmin: false,
            request_id: new_id().to_string(),
        };
        assert!(!p.is_superadmin);
        assert_eq!(p.auth, AuthMethod::Cookie);
    }
}
