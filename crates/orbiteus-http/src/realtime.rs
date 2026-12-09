//! `GET /api/v2/realtime/sse` and Redis fan-out (T19).

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::extract::{Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use futures::StreamExt;
use futures::stream::unfold;
use orbiteus_core::realtime::{self as rt, CHANNEL_PATTERN};
use orbiteus_core::{Principal, new_id};
use orbiteus_rbac::Op;
use redis::aio::ConnectionManager;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

/// In-process fan-out of tenant realtime envelopes.
pub struct RealtimeHub {
    tx: broadcast::Sender<Arc<Value>>,
    ready: AtomicBool,
}

impl RealtimeHub {
    /// Bounded broadcast (lagged clients skip).
    pub fn new() -> Arc<Self> {
        let (tx, _) = broadcast::channel(1024);
        Arc::new(Self {
            tx,
            ready: AtomicBool::new(false),
        })
    }

    /// Redis `PSUBSCRIBE` is connected.
    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst)
    }

    fn fanout(&self, v: Arc<Value>) {
        let _ = self.tx.send(v);
    }

    /// Same-process SSE (HTTP replica) without waiting for Redis round-trip.
    pub fn emit(&self, envelope: &Value) {
        self.fanout(Arc::new(envelope.clone()));
    }

    /// Subscribe to `orb:rt:*` until the process exits.
    pub fn spawn_subscriber(self: &Arc<Self>, redis_url: String) {
        let hub = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                match subscribe_once(&hub, &redis_url).await {
                    Ok(()) => tracing::warn!("realtime subscriber ended; reconnecting"),
                    Err(e) => tracing::warn!(error = %e, "realtime subscriber failed"),
                }
                hub.ready.store(false, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }
}

async fn subscribe_once(hub: &RealtimeHub, redis_url: &str) -> Result<(), redis::RedisError> {
    let client = redis::Client::open(redis_url)?;
    let mut pubsub = client.get_async_pubsub().await?;
    pubsub.psubscribe(CHANNEL_PATTERN).await?;
    hub.ready.store(true, Ordering::SeqCst);
    let mut stream = pubsub.on_message();
    while let Some(msg) = StreamExt::next(&mut stream).await {
        let payload: String = msg.get_payload().unwrap_or_default();
        if let Ok(v) = serde_json::from_str::<Value>(&payload) {
            hub.fanout(Arc::new(v));
        }
    }
    Ok(())
}

/// `PUBLISH` after a committed write (fail-open).
pub async fn publish(redis: &mut ConnectionManager, envelope: &Value) {
    let Some(tid) = envelope
        .get("tenant_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
    else {
        return;
    };
    let ch = rt::channel(tid);
    let body = rt::encode(envelope);
    if let Err(e) = redis::cmd("PUBLISH")
        .arg(&ch)
        .arg(&body)
        .query_async::<isize>(redis)
        .await
    {
        tracing::warn!(error = %e, "realtime publish failed");
    }
}

/// Same-process emit plus Redis so every replica and local SSE see the write.
pub async fn fanout_object(
    hub: &RealtimeHub,
    redis: &mut ConnectionManager,
    tenant_id: Uuid,
    object: &str,
    record_id: Option<Uuid>,
    op: &str,
) {
    let env = rt::object_envelope(tenant_id, object, record_id, op);
    hub.emit(&env);
    publish(redis, &env).await;
}

#[derive(Clone)]
enum Topic {
    ObjectStar,
    Object(String),
    Record { object: String, id: Uuid },
    ActionRun(Uuid),
    AgentRunStar,
    AgentRun(Uuid),
}

fn parse_topics(raw: &str) -> Result<Vec<Topic>, ApiError> {
    let mut out = Vec::new();
    for part in raw.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some(rest) = part.strip_prefix("object:") {
            if rest == "*" {
                out.push(Topic::ObjectStar);
                continue;
            }
            if rest.split('.').count() < 2 {
                return Err(ApiError::Query(format!("invalid topic `{part}`")));
            }
            out.push(Topic::Object(rest.to_string()));
            continue;
        }
        if let Some(rest) = part.strip_prefix("action-run:") {
            let id = Uuid::parse_str(rest)
                .map_err(|_| ApiError::Query(format!("invalid topic `{part}`")))?;
            out.push(Topic::ActionRun(id));
            continue;
        }
        if let Some(rest) = part.strip_prefix("agent-run:") {
            if rest == "*" {
                out.push(Topic::AgentRunStar);
                continue;
            }
            let id = Uuid::parse_str(rest)
                .map_err(|_| ApiError::Query(format!("invalid topic `{part}`")))?;
            out.push(Topic::AgentRun(id));
            continue;
        }
        if let Some(rest) = part.strip_prefix("record:") {
            let Some((object, id_s)) = rest.rsplit_once(':') else {
                return Err(ApiError::Query(format!("invalid topic `{part}`")));
            };
            let id = Uuid::parse_str(id_s)
                .map_err(|_| ApiError::Query(format!("invalid topic `{part}`")))?;
            if object.split('.').count() < 2 {
                return Err(ApiError::Query(format!("invalid topic `{part}`")));
            }
            out.push(Topic::Record {
                object: object.to_string(),
                id,
            });
            continue;
        }
        return Err(ApiError::Query(format!("invalid topic `{part}`")));
    }
    Ok(out)
}

fn sse_event(env: &Value) -> Option<Event> {
    let name = env.get("event")?.as_str()?;
    let sse_id = env
        .get("sse_id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| new_id().to_string());
    let data = match name {
        "object.created" | "object.updated" | "object.deleted" => {
            let mut o = json!({
                "object": env.get("object"),
                "op": env.get("op"),
                "at": env.get("at"),
            });
            if let Some(id) = env.get("record_id") {
                o["id"] = id.clone();
            }
            o
        }
        "action-run.updated" => json!({
            "id": env.get("run_id"),
            "status": env.get("status"),
            "at": env.get("at"),
        }),
        "agent-run.updated" => {
            let mut o = json!({
                "id": env.get("run_id"),
                "status": env.get("status"),
                "at": env.get("at"),
            });
            for k in ["kind", "text", "name", "code", "tokens_in", "tokens_out"] {
                if let Some(v) = env.get(k) {
                    o[k] = v.clone();
                }
            }
            o
        }
        _ => return None,
    };
    let text = serde_json::to_string(&data).ok()?;
    Some(Event::default().event(name).id(sse_id).data(text))
}

fn object_visible(object: &str, is_admin: bool, can_read: impl Fn(&str) -> bool) -> bool {
    if object.starts_with("kernel.") {
        return is_admin;
    }
    can_read(object)
}

fn matches(
    topics: &[Topic],
    env: &Value,
    principal: &Principal,
    is_admin: bool,
    can_read: impl Fn(&str) -> bool,
) -> bool {
    let Some(event) = env.get("event").and_then(Value::as_str) else {
        return false;
    };
    let tid = env
        .get("tenant_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok());
    if tid != Some(principal.tenant_id) {
        return false;
    }
    for t in topics {
        match t {
            Topic::ObjectStar => {
                if event.starts_with("object.")
                    && let Some(obj) = env.get("object").and_then(Value::as_str)
                    && object_visible(obj, is_admin, &can_read)
                {
                    return true;
                }
            }
            Topic::Object(obj) => {
                if event.starts_with("object.")
                    && env.get("object").and_then(Value::as_str) == Some(obj.as_str())
                    && object_visible(obj, is_admin, &can_read)
                {
                    return true;
                }
            }
            Topic::Record { object, id } => {
                if event.starts_with("object.")
                    && env.get("object").and_then(Value::as_str) == Some(object.as_str())
                    && env
                        .get("record_id")
                        .and_then(Value::as_str)
                        .and_then(|s| Uuid::parse_str(s).ok())
                        == Some(*id)
                    && object_visible(object, is_admin, &can_read)
                {
                    return true;
                }
            }
            Topic::ActionRun(id) => {
                if event == "action-run.updated"
                    && env
                        .get("run_id")
                        .and_then(Value::as_str)
                        .and_then(|s| Uuid::parse_str(s).ok())
                        == Some(*id)
                {
                    return true;
                }
            }
            Topic::AgentRunStar => {
                if event == "agent-run.updated" {
                    return true;
                }
            }
            Topic::AgentRun(id) => {
                if event == "agent-run.updated"
                    && env
                        .get("run_id")
                        .and_then(Value::as_str)
                        .and_then(|s| Uuid::parse_str(s).ok())
                        == Some(*id)
                {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Deserialize)]
pub struct SseQuery {
    #[serde(default)]
    topics: String,
}

/// Cookie or bearer SSE stream.
#[utoipa::path(get, path = "/api/v2/realtime/sse", operation_id = "get_api_v2_realtime_sse", tag = "system", summary = "Realtime SSE", responses((status = 200, description = "ok")))]
pub async fn sse(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<SseQuery>,
) -> Result<Sse<impl futures::Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let topics = parse_topics(&q.topics)?;
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let rx = state.realtime.tx.subscribe();
    let policies = state.policies.clone();
    let principal = user.principal.clone();
    let is_admin = policies.is_kernel_admin(&principal, &roles);
    let stream = unfold(rx, move |mut rx| {
        let topics = topics.clone();
        let policies = policies.clone();
        let principal = principal.clone();
        let roles = roles.clone();
        async move {
            loop {
                match rx.recv().await {
                    Ok(env) => {
                        let can_read =
                            |object: &str| policies.can(&principal, &roles, object, Op::Read);
                        if matches(&topics, env.as_ref(), &principal, is_admin, can_read)
                            && let Some(ev) = sse_event(env.as_ref())
                        {
                            return Some((Ok(ev), rx));
                        }
                    }
                    Err(broadcast::error::RecvError::Closed) => return None,
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                }
            }
        }
    });
    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(state.sse_keepalive).text("ping")))
}
