//! `GET /api/v2/system/status` — engine tiles (ADR-0033/0034/0035). No Python.

use std::time::Instant;

use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use redis::aio::ConnectionManager;
use serde::Serialize;
use sqlx::PgPool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::error::ApiError;
use crate::state::AppState;

#[derive(Serialize)]
struct Component {
    id: &'static str,
    name: &'static str,
    group: &'static str,
    status: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    latency_ms: Option<f64>,
}

#[derive(Serialize)]
pub(crate) struct StatusBody {
    status: &'static str,
    version: &'static str,
    checked_at: String,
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

fn tile(
    id: &'static str,
    name: &'static str,
    group: &'static str,
    status: &'static str,
    message: impl Into<String>,
    latency_ms: Option<f64>,
) -> Component {
    Component {
        id,
        name,
        group,
        status,
        message: message.into(),
        latency_ms,
    }
}

fn nginx_tile(headers: &HeaderMap) -> Component {
    let proxied =
        headers.get("x-forwarded-for").is_some() || headers.get("x-forwarded-proto").is_some();
    if proxied {
        tile(
            "nginx",
            "nginx",
            "infra",
            "ok",
            "Reverse proxy · X-Forwarded-* present",
            None,
        )
    } else {
        tile(
            "nginx",
            "nginx",
            "infra",
            "skipped",
            "Direct kernel listener (no reverse proxy detected)",
            None,
        )
    }
}

fn ms(started: Instant) -> f64 {
    (started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0
}

async fn count(pool: &PgPool, sql: &'static str) -> Option<i64> {
    sqlx::query_scalar::<_, i64>(sql).fetch_one(pool).await.ok()
}

async fn probe_postgres(pool: &PgPool) -> (Component, Component) {
    let started = Instant::now();
    let ver: Result<String, _> = sqlx::query_scalar("SELECT version()").fetch_one(pool).await;
    let latency = Some(ms(started));
    let (pg_status, pg_msg) = match ver {
        Ok(v) => {
            let short = v.split(',').next().unwrap_or(&v).trim();
            ("ok", short.to_string())
        }
        Err(e) => ("down", format!("probe failed: {e}")),
    };
    let pg = tile("postgres", "PostgreSQL", "data", pg_status, pg_msg, latency);

    let started = Instant::now();
    let ext: Option<String> =
        sqlx::query_scalar("SELECT extversion FROM pg_extension WHERE extname = 'vector'")
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
    let vec_lat = Some(ms(started));
    let pgvector = match ext {
        Some(v) => tile(
            "pgvector",
            "pgvector",
            "data",
            "ok",
            format!("v{v} · embeddings / semantic search"),
            vec_lat,
        ),
        None => tile(
            "pgvector",
            "pgvector",
            "data",
            "skipped",
            "Extension not installed on this database",
            vec_lat,
        ),
    };

    (pg, pgvector)
}

fn cache_tile(redis_ok: bool, latency: Option<f64>) -> Component {
    if redis_ok {
        tile(
            "cache",
            "Cache",
            "data",
            "ok",
            "Redis PING · RBAC TTL 60s · PAT 30s · rate limits",
            latency,
        )
    } else {
        tile(
            "cache",
            "Cache",
            "data",
            "degraded",
            "Redis PING failed; identity caches RAM-only until TTL",
            latency,
        )
    }
}

async fn probe_redis(redis: &ConnectionManager) -> (Component, Component) {
    let mut conn = redis.clone();
    let started = Instant::now();
    let pong: Result<String, _> = redis::cmd("PING").query_async(&mut conn).await;
    let latency = Some(ms(started));
    let info: Result<String, _> = redis::cmd("INFO")
        .arg("server")
        .query_async(&mut conn)
        .await;
    let ver = info.ok().and_then(|blob| {
        blob.lines()
            .find_map(|l| l.strip_prefix("redis_version:"))
            .map(str::trim)
            .map(ToOwned::to_owned)
    });
    let (status, msg) = match (pong, ver) {
        (Ok(_), Some(v)) => ("ok", format!("v{v} · PONG")),
        (Ok(_), None) => ("ok", "PONG".into()),
        (Err(e), _) => ("down", format!("probe failed: {e}")),
    };
    let redis_tile = tile("redis", "Redis", "data", status, msg, latency);
    let bus = tile(
        "event_bus",
        "EventBus",
        "engine",
        if status == "ok" { "ok" } else { "degraded" },
        "Redis pub/sub · domain events + SSE fan-out",
        None,
    );
    (redis_tile, bus)
}

/// Engine tiles: rust/axum/seaorm/sqlx/postgres/redis/vite. Never Python or Next.js.
#[utoipa::path(get, path = "/api/v2/system/status", operation_id = "get_api_v2_system_status", tag = "system", summary = "System status", responses((status = 200, description = "ok")))]
pub async fn system_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<StatusBody>, ApiError> {
    let (pg, pgvector) = probe_postgres(&state.sqlx).await;
    let (redis_tile, event_bus) = probe_redis(&state.redis).await;
    let cache = cache_tile(redis_tile.status == "ok", redis_tile.latency_ms);
    let overall = if pg.status == "ok" && redis_tile.status == "ok" {
        "ok"
    } else {
        "degraded"
    };

    let n_mod = state.registry.order.len();
    let n_models: usize = state
        .registry
        .modules
        .values()
        .map(|m| m.models.len())
        .sum();
    let n_actions: usize = state
        .registry
        .modules
        .values()
        .map(|m| m.actions.action.len())
        .sum();
    let n_schedules: usize = state
        .registry
        .modules
        .values()
        .map(|m| m.actions.schedule.len())
        .sum();
    let module_list: Vec<String> = state
        .registry
        .order
        .iter()
        .filter_map(|n| {
            state
                .registry
                .modules
                .get(n)
                .map(|m| format!("{n} v{}", m.version))
        })
        .collect();
    let grants = state.policies.grant_matrix().len();
    let rules = state.policies.rule_summaries().len();
    let n_roles = state.policies.roles.len();

    let audit_n = count(&state.sqlx, "SELECT COUNT(*) FROM kernel_audit_log").await;
    let outbox_n = count(
        &state.sqlx,
        "SELECT COUNT(*) FROM kernel_outbox WHERE status = 'pending'",
    )
    .await;
    let agents_n = count(
        &state.sqlx,
        "SELECT COUNT(*) FROM kernel_agents WHERE active",
    )
    .await;
    let creds_n = count(
        &state.sqlx,
        "SELECT COUNT(*) FROM kernel_ai_credentials WHERE is_active",
    )
    .await;
    let runs_n = count(&state.sqlx, "SELECT COUNT(*) FROM kernel_agent_runs").await;

    let mode = if state.cfg.embeddings_url.is_some() {
        "vector"
    } else {
        "fulltext"
    };
    let embed_msg = match &state.cfg.embeddings_model {
        Some(m) => format!("{mode} · model {m}"),
        None => format!("{mode} · no remote embeddings URL"),
    };
    let knowledge = crate::knowledge::stale_chunks(&state).await;
    let stale = knowledge
        .as_ref()
        .and_then(|v| v.get("stale_chunks"))
        .and_then(serde_json::Value::as_i64);
    let embed_msg = match stale {
        Some(n) => format!("{embed_msg} · {n} stale chunk(s)"),
        None => embed_msg,
    };

    let in_docker = std::path::Path::new("/.dockerenv").exists();
    let oidc = state.cfg.oidc.is_some();
    let kernel_ver = env!("CARGO_PKG_VERSION");
    let checked_at = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default();

    let components = vec![
        tile(
            "orbiteus",
            "Orbiteus",
            "runtime",
            "ok",
            format!("Kernel v{kernel_ver}"),
            None,
        ),
        tile(
            "rust",
            "Rust",
            "runtime",
            "ok",
            "stable · rust-toolchain.toml",
            None,
        ),
        tile(
            "axum",
            "Axum",
            "runtime",
            "ok",
            "v0.8 · HTTP + MCP router",
            None,
        ),
        tile(
            "tokio",
            "Tokio",
            "runtime",
            "ok",
            "v1.54 · multi-thread runtime",
            None,
        ),
        tile(
            "seaorm",
            "SeaORM",
            "persistence",
            "ok",
            "v2.0 · PostgreSQL via sqlx",
            None,
        ),
        tile(
            "sqlx",
            "sqlx",
            "persistence",
            "ok",
            "v0.9 · async PostgreSQL driver",
            None,
        ),
        tile(
            "sea_orm_migration",
            "sea-orm-migration",
            "persistence",
            "ok",
            "Model TOML → SQL migrations",
            None,
        ),
        tile(
            "serde",
            "serde",
            "persistence",
            "ok",
            "v1.0 · JSON in/out",
            None,
        ),
        pg,
        pgvector,
        redis_tile,
        cache,
        tile(
            "module_registry",
            "Module Registry",
            "engine",
            "ok",
            format!(
                "{n_mod} modules · {n_models} models · {}",
                module_list.join(", ")
            ),
            None,
        ),
        tile(
            "rbac",
            "RBAC",
            "engine",
            "ok",
            format!("{grants} access rows · {rules} record rules · {n_roles} roles"),
            None,
        ),
        tile(
            "audit",
            "Audit log",
            "engine",
            "ok",
            match audit_n {
                Some(n) => format!("{n} entries · mandatory mutation trail"),
                None => "mandatory mutation trail".into(),
            },
            None,
        ),
        event_bus,
        tile(
            "realtime",
            "Realtime (SSE)",
            "engine",
            "ok",
            "Tenant-scoped workplace live updates",
            None,
        ),
        tile(
            "auth",
            "Auth (cookies + TOTP)",
            "engine",
            "ok",
            if oidc {
                "httpOnly cookies · TOTP · PAT · OIDC on"
            } else {
                "httpOnly cookies · TOTP · PAT · OIDC off"
            },
            None,
        ),
        tile(
            "prometheus",
            "Prometheus",
            "engine",
            "ok",
            "GET /metrics",
            None,
        ),
        tile(
            "ai_module_config",
            "Module AI config",
            "ai",
            "ok",
            format!("{n_mod} module(s) · {n_models} model(s)"),
            None,
        ),
        tile(
            "ai_action_palette",
            "Command palette",
            "ai",
            "ok",
            format!("{n_actions} action(s) across {n_mod} module(s)"),
            None,
        ),
        tile(
            "ai_agents",
            "Agent definitions",
            "ai",
            "ok",
            match agents_n {
                Some(0) => "No active agents".into(),
                Some(n) => format!("{n} active agent(s)"),
                None => "kernel_agents".into(),
            },
            None,
        ),
        tile(
            "ai_credentials",
            "BYOK credentials",
            "ai",
            "ok",
            match creds_n {
                Some(0) => "No active provider credentials".into(),
                Some(n) => format!("{n} stored credential(s) · secrets write-only"),
                None => "kernel_ai_credentials".into(),
            },
            None,
        ),
        tile(
            "ai_secret_key",
            "Credential encryption",
            "ai",
            "ok",
            "aes-gcm at rest · keys never returned on GET",
            None,
        ),
        tile(
            "ai_embeddings",
            "Embeddings pipeline",
            "ai",
            "ok",
            embed_msg,
            None,
        ),
        tile(
            "ai_agent_runs",
            "Agent run ledger",
            "ai",
            "ok",
            match runs_n {
                Some(0) => "No agent runs recorded yet".into(),
                Some(n) => format!("{n} run(s) in kernel_agent_runs"),
                None => "kernel_agent_runs".into(),
            },
            None,
        ),
        tile(
            "ai_providers",
            "Provider adapters",
            "ai",
            "ok",
            "ready: anthropic, openai, ollama, gemini · reqwest",
            None,
        ),
        tile(
            "ai_tooling",
            "Agent tooling",
            "ai",
            "ok",
            format!("{n_actions} action(s) = MCP tools"),
            None,
        ),
        tile(
            "outbox",
            "Outbox",
            "async",
            "ok",
            match outbox_n {
                Some(n) => format!("{n} pending"),
                None => "kernel_outbox".into(),
            },
            None,
        ),
        tile(
            "kernel_worker",
            "Kernel worker",
            "async",
            "ok",
            "orbiteusd worker · outbox drain",
            None,
        ),
        tile(
            "scheduler",
            "Scheduler",
            "async",
            "ok",
            format!("orbiteusd scheduler · {n_schedules} job(s) in TOML"),
            None,
        ),
        nginx_tile(&headers),
        tile(
            "docker",
            "Docker Compose",
            "infra",
            if in_docker { "ok" } else { "skipped" },
            if in_docker {
                "Running inside a container"
            } else {
                "Host process · compose optional"
            },
            None,
        ),
        tile(
            "vite",
            "Vite",
            "frontend",
            "ok",
            "orbiteus-web bundler · SPA from dist/",
            None,
        ),
    ];

    Ok(Json(StatusBody {
        status: overall,
        version: kernel_ver,
        checked_at,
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
        components,
        kernel_worker: "ok",
        embeddings: EmbeddingsInfo {
            mode,
            model: state.cfg.embeddings_model.clone(),
        },
        knowledge,
        outbox: outbox_n.map(|n| serde_json::json!({ "pending": n })),
        oidc,
    }))
}
