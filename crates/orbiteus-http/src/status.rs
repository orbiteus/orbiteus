//! `GET /api/v2/system/status` — engine tiles (ADR-0033/0034/0035). No Python.

use axum::Json;
use axum::extract::State;
use serde::Serialize;

use crate::error::ApiError;
use crate::state::AppState;

#[derive(Serialize)]
struct Component {
    id: &'static str,
    status: &'static str,
}

#[derive(Serialize)]
pub(crate) struct StatusBody {
    version: &'static str,
    modules: Vec<ModuleInfo>,
    components: Vec<Component>,
    kernel_worker: &'static str,
    embeddings: EmbeddingsInfo,
    /// Superadmin-only later; T03 has no auth ⇒ null.
    knowledge: Option<serde_json::Value>,
    /// Superadmin-only later; T03 has no auth ⇒ null.
    outbox: Option<serde_json::Value>,
    oidc: bool,
}

#[derive(Serialize)]
struct ModuleInfo {
    name: String,
    version: String,
}

#[derive(Serialize)]
struct EmbeddingsInfo {
    mode: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
}

/// Engine tiles: rust/axum/seaorm/sqlx/postgres/redis/vite. Never Python or Next.js.
pub async fn system_status(State(state): State<AppState>) -> Result<Json<StatusBody>, ApiError> {
    let ready = state.ready_probe().await;
    let (pg, redis) = match &ready {
        Ok(()) => ("ok", "ok"),
        Err(ApiError::NotReady { db, redis }) => (*db, *redis),
        Err(_) => ("down", "down"),
    };
    let mode = if state.cfg.embeddings_url.is_some() {
        "vector"
    } else {
        "fulltext"
    };
    Ok(Json(StatusBody {
        version: env!("CARGO_PKG_VERSION"),
        modules: state
            .registry
            .order
            .iter()
            .filter_map(|n| {
                state.registry.modules.get(n).map(|m| ModuleInfo {
                    name: m.name.clone(),
                    version: m.version.clone(),
                })
            })
            .collect(),
        components: vec![
            Component {
                id: "rust",
                status: "ok",
            },
            Component {
                id: "axum",
                status: "ok",
            },
            Component {
                id: "tokio",
                status: "ok",
            },
            Component {
                id: "seaorm",
                status: "ok",
            },
            Component {
                id: "sqlx",
                status: "ok",
            },
            Component {
                id: "postgres",
                status: pg,
            },
            Component {
                id: "redis",
                status: redis,
            },
            Component {
                id: "vite",
                status: "ok",
            },
        ],
        kernel_worker: "ok",
        embeddings: EmbeddingsInfo {
            mode,
            model: state.cfg.embeddings_model.clone(),
        },
        knowledge: crate::knowledge::stale_chunks(&state).await,
        outbox: None,
        oidc: state.cfg.oidc.is_some(),
    }))
}
