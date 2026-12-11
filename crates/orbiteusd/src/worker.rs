//! Outbox drain, mail.send, crash reset, daily audit prune.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use lettre::message::{Mailbox, Message, MultiPart};
use lettre::transport::smtp::AsyncSmtpTransport;
use lettre::{AsyncTransport, Tokio1Executor};
use orbiteus_connectors::ConnectorRegistry;
use orbiteus_core::Config;
use orbiteus_http::connect_redis;
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self as store_migrate};
use orbiteus_store::{OutboxRow, claim, defer_unhandled, finish_claimed, reset_stale_running};
use redis::aio::ConnectionManager;
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::serve::refuse_if_pending;

/// SMTP settings from env.
#[derive(Clone)]
pub struct MailCfg {
    smtp_url: Option<String>,
    mail_from: Option<String>,
}

impl MailCfg {
    fn from_config(cfg: &Config) -> Self {
        Self {
            smtp_url: cfg.smtp_url.clone(),
            mail_from: cfg.mail_from.clone(),
        }
    }
}

/// Deliver `mail.send`. Empty SMTP ⇒ log + success.
pub async fn deliver_mail(payload: &Value, cfg: &MailCfg) -> Result<(), String> {
    let to = payload
        .get("to")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let subject = payload
        .get("subject")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let text = payload
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(url) = cfg.smtp_url.as_deref().filter(|s| !s.is_empty()) else {
        tracing::info!(?to, subject, "mail.send skipped (no SMTP)");
        return Ok(());
    };
    if to.is_empty() {
        return Err("mail.send has no recipients".into());
    }
    let from = cfg
        .mail_from
        .as_deref()
        .ok_or_else(|| "ORB_MAIL_FROM is required when SMTP is set".to_string())?;
    let mut builder = Message::builder()
        .from(
            from.parse::<Mailbox>()
                .map_err(|e| format!("mail from: {e}"))?,
        )
        .subject(subject);
    let mut n_to = 0usize;
    for addr in &to {
        let Some(s) = addr.as_str() else { continue };
        builder = builder.to(s
            .parse::<Mailbox>()
            .map_err(|e| format!("mail to `{s}`: {e}"))?);
        n_to += 1;
    }
    if n_to == 0 {
        return Err("mail.send has no recipients".into());
    }
    if let Some(rt) = payload.get("reply_to").and_then(Value::as_str) {
        builder = builder.reply_to(
            rt.parse::<Mailbox>()
                .map_err(|e| format!("reply-to: {e}"))?,
        );
    }
    let msg = if let Some(html) = payload.get("html").and_then(Value::as_str) {
        builder
            .multipart(MultiPart::alternative_plain_html(
                text.to_string(),
                html.to_string(),
            ))
            .map_err(|e| e.to_string())?
    } else {
        builder.body(text.to_string()).map_err(|e| e.to_string())?
    };
    let mailer = AsyncSmtpTransport::<Tokio1Executor>::from_url(url)
        .map_err(|e| e.to_string())?
        .build();
    mailer.send(msg).await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Outbound connector runtime for drain + scheduler.
#[derive(Clone)]
pub struct ConnectorRuntime {
    /// Config (secrets key).
    pub cfg: Arc<Config>,
    /// Modules (sync mappings).
    pub modules: Arc<ModuleRegistry>,
    /// Types.
    pub connectors: Arc<ConnectorRegistry>,
    /// HTTP client.
    pub http: reqwest::Client,
    /// RBAC for scheduled actions.
    pub policies: Arc<orbiteus_rbac::PolicySet>,
    /// Module handlers.
    pub handlers: Arc<orbiteus_actions::HandlerRegistry>,
    /// Realtime / invoke.
    pub redis: redis::aio::ConnectionManager,
}

enum DrainJob {
    Finish(Result<(), String>),
    Defer,
}

async fn deliver_connector(
    pool: &PgPool,
    row: &OutboxRow,
    rt: &ConnectorRuntime,
) -> Result<(), String> {
    let ty = row
        .payload
        .get("connector_type")
        .and_then(Value::as_str)
        .ok_or_else(|| "connector.call missing connector_type".to_string())?;
    let op = row
        .payload
        .get("operation")
        .and_then(Value::as_str)
        .ok_or_else(|| "connector.call missing operation".to_string())?;
    let input = row.payload.get("input").cloned().unwrap_or(Value::Null);
    let name = row
        .payload
        .get("connector_instance")
        .and_then(Value::as_str);
    orbiteus_connectors::execute_call(
        pool,
        &rt.cfg,
        &rt.connectors,
        &rt.http,
        row.tenant_id,
        ty,
        name,
        op,
        input,
        &row.id.to_string(),
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

async fn deliver_knowledge(
    pool: &PgPool,
    row: &OutboxRow,
    rt: &ConnectorRuntime,
) -> Result<(), String> {
    let Some(did) = row
        .payload
        .get("document_id")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
    else {
        return Err("knowledge.ingest missing document_id".into());
    };
    let store =
        orbiteus_knowledge::LocalFileStore::new(rt.cfg.files_path.clone(), rt.cfg.files_max_bytes);
    match orbiteus_knowledge::ingest(pool, &rt.http, &rt.cfg, &store, row.tenant_id, did).await {
        orbiteus_knowledge::IngestResult::Ready
        | orbiteus_knowledge::IngestResult::Permanent(_) => Ok(()),
        orbiteus_knowledge::IngestResult::Retry(e) => Err(e),
    }
}

async fn deliver_webhook_row(
    pool: &PgPool,
    row: &OutboxRow,
    rt: &ConnectorRuntime,
) -> Result<(), String> {
    let url = row
        .payload
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| "webhook missing url".to_string())?;
    let event = row
        .payload
        .get("event")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let body = serde_json::to_vec(row.payload.get("body").unwrap_or(&row.payload))
        .map_err(|e| e.to_string())?;
    let secret = row
        .payload
        .get("secret")
        .and_then(Value::as_str)
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_default();
    let mut secret = secret;
    if secret.is_empty()
        && let Some(wid) = row
            .payload
            .get("webhook_id")
            .and_then(Value::as_str)
            .and_then(|s| Uuid::parse_str(s).ok())
        && let Ok(Some(enc)) = sqlx::query_scalar::<_, Vec<u8>>(
            "SELECT secret_enc FROM kernel_webhooks WHERE id = $1 AND tenant_id = $2",
        )
        .bind(wid)
        .bind(row.tenant_id)
        .fetch_optional(pool)
        .await
        && let Ok(bytes) = orbiteus_auth::crypto::decrypt(&rt.cfg, &enc)
    {
        secret = bytes;
    }
    orbiteus_http::deliver_webhook(&rt.http, &rt.cfg, url, &secret, event, &body).await
}

async fn deliver_embed(
    pool: &PgPool,
    row: &OutboxRow,
    rt: &ConnectorRuntime,
) -> Result<(), String> {
    let object = row
        .payload
        .get("object")
        .and_then(Value::as_str)
        .ok_or_else(|| "embed missing object".to_string())?;
    let rid = row
        .payload
        .get("record_id")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| "embed missing record_id".to_string())?;
    let fields: Vec<String> = row
        .payload
        .get("fields")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let (module, name) = object
        .split_once('.')
        .ok_or_else(|| "embed object".to_string())?;
    let table = orbiteus_modules::table_name(module, name);
    orbiteus_knowledge::embed_record(
        pool,
        &rt.http,
        &rt.cfg,
        row.tenant_id,
        object,
        rid,
        &fields,
        &table,
    )
    .await
    .map_err(|e| e.to_string())
}

async fn deliver_eval(pool: &PgPool, row: &OutboxRow) -> Result<(), String> {
    let suite_id = row
        .payload
        .get("suite_id")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| "eval.run missing suite_id".to_string())?;
    orbiteus_http::replay_eval_suite(pool, row.tenant_id, suite_id)
        .await
        .map(|_| ())
}

async fn deliver_agent(
    pool: &PgPool,
    row: &OutboxRow,
    rt: &ConnectorRuntime,
) -> Result<(), String> {
    let rid = row
        .payload
        .get("run_id")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| "agent.run missing run_id".to_string())?;
    let mut redis = rt.redis.clone();
    let env = orbiteus_http::AgentLoopEnv {
        pool,
        cfg: rt.cfg.as_ref(),
        http: &rt.http,
        registry: rt.modules.as_ref(),
        policies: rt.policies.as_ref(),
        handlers: rt.handlers.as_ref(),
        connectors: rt.connectors.as_ref(),
        redis: rt.redis.clone(),
        app: None,
    };
    orbiteus_http::execute_agent_run(&env, &mut redis, row.tenant_id, rid)
        .await
        .map(|_| ())
}

async fn deliver_schedule(
    pool: &PgPool,
    row: &OutboxRow,
    rt: &ConnectorRuntime,
) -> Result<(), String> {
    let action = row
        .payload
        .get("action")
        .and_then(Value::as_str)
        .ok_or_else(|| "schedule.run missing action".to_string())?;
    let input = crate::schedules::expand_schedule_vars(
        row.payload.get("input").cloned().unwrap_or(json!({})),
    );
    let principal = orbiteus_core::Principal {
        user_id: Uuid::nil(),
        tenant_id: row.tenant_id,
        actor: orbiteus_core::Actor::System,
        auth: orbiteus_core::AuthMethod::Bearer,
        is_superadmin: true,
        request_id: row.id.to_string(),
    };
    let roles = vec!["kernel.admin".to_string()];
    let ctx = orbiteus_actions::InvokeContext {
        pool,
        registry: &rt.modules,
        policies: &rt.policies,
        roles: &roles,
        principal: &principal,
        timeout: std::time::Duration::from_millis(rt.cfg.action_timeout_ms),
        handlers: &rt.handlers,
        connectors: &rt.connectors,
        http: &rt.http,
        cfg: &rt.cfg,
        mcp_client: None,
        redis: rt.redis.clone(),
        llm: None,
    };
    orbiteus_actions::invoke(&ctx, action, input, None)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

async fn handle_kind(
    pool: &PgPool,
    row: &OutboxRow,
    mail: &MailCfg,
    rt: &ConnectorRuntime,
) -> DrainJob {
    match row.kind.as_str() {
        "mail.send" => DrainJob::Finish(deliver_mail(&row.payload, mail).await),
        "connector.call" => DrainJob::Finish(deliver_connector(pool, row, rt).await),
        "knowledge.ingest" => DrainJob::Finish(deliver_knowledge(pool, row, rt).await),
        "knowledge.embed_record" => DrainJob::Finish(deliver_embed(pool, row, rt).await),
        "webhook.deliver" => DrainJob::Finish(deliver_webhook_row(pool, row, rt).await),
        "agent.run" => DrainJob::Finish(deliver_agent(pool, row, rt).await),
        "eval.run" => DrainJob::Finish(deliver_eval(pool, row).await),
        "schedule.run" => DrainJob::Finish(deliver_schedule(pool, row, rt).await),
        _ => DrainJob::Defer,
    }
}

/// Claim ≤50, process max 8 concurrent.
pub async fn drain_once(
    pool: &PgPool,
    mail: &MailCfg,
    rt: &ConnectorRuntime,
) -> anyhow::Result<usize> {
    let rows = claim(pool, 50).await?;
    let n = rows.len();
    let sem = Arc::new(Semaphore::new(8));
    let mut set = JoinSet::new();
    for row in rows {
        let pool = pool.clone();
        let mail = mail.clone();
        let rt = rt.clone();
        let permit = sem.clone().acquire_owned().await.ok();
        set.spawn(async move {
            let _permit = permit;
            match handle_kind(&pool, &row, &mail, &rt).await {
                DrainJob::Defer => {
                    if let Err(e) = defer_unhandled(&pool, row.id).await {
                        tracing::error!(error = %e, id = %row.id, "outbox defer failed");
                    }
                }
                DrainJob::Finish(result) => {
                    let retry_fail = result.is_err() && row.kind == "knowledge.ingest";
                    match finish_claimed(&pool, &row, result).await {
                        Ok(st) if retry_fail && st == "dead" => {
                            if let Some(did) = row
                                .payload
                                .get("document_id")
                                .and_then(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()))
                            {
                                let _ = orbiteus_knowledge::fail_doc(
                                    &pool,
                                    row.tenant_id,
                                    did,
                                    "knowledge.embedding_unavailable",
                                )
                                .await;
                            }
                        }
                        Err(e) => {
                            tracing::error!(error = %e, id = %row.id, "outbox finish failed");
                        }
                        _ => {}
                    }
                }
            }
        });
    }
    while set.join_next().await.is_some() {}
    Ok(n)
}

enum PruneAttempt {
    /// This process pruned (or confirmed another holder).
    Settled,
    /// Redis/SQL failed; try again this minute.
    Retry,
}

async fn try_prune_locked(pool: &PgPool, redis: &mut ConnectionManager) -> PruneAttempt {
    let got: Result<Option<String>, _> = redis::cmd("SET")
        .arg("orb:lock:audit-prune")
        .arg("1")
        .arg("NX")
        .arg("EX")
        .arg(3600)
        .query_async(redis)
        .await;
    match got {
        Err(e) => {
            tracing::error!(error = %e, "audit prune lock failed");
            return PruneAttempt::Retry;
        }
        Ok(ref s) if s.as_deref() != Some("OK") => return PruneAttempt::Settled,
        Ok(_) => {}
    }
    match orbiteus_store::prune_all(pool, None).await {
        Ok(n) => {
            tracing::info!(deleted = n, "audit prune");
            PruneAttempt::Settled
        }
        Err(e) => {
            tracing::error!(error = %e, "audit prune failed");
            let _: Result<i64, _> = redis::cmd("DEL")
                .arg("orb:lock:audit-prune")
                .query_async(redis)
                .await;
            PruneAttempt::Retry
        }
    }
}

/// Background loops (HTTP replicas and `orbiteusd worker`).
pub fn spawn_loops(
    pool: PgPool,
    mut redis: ConnectionManager,
    mail: MailCfg,
    rt: ConnectorRuntime,
) {
    let drain_pool = pool.clone();
    let drain_mail = mail;
    let drain_rt = rt.clone();
    tokio::spawn(async move {
        let mut iv = tokio::time::interval(Duration::from_secs(1));
        loop {
            iv.tick().await;
            if let Err(e) = drain_once(&drain_pool, &drain_mail, &drain_rt).await {
                tracing::warn!(error = %e, "outbox drain failed");
            }
        }
    });
    let reset_pool = pool.clone();
    tokio::spawn(async move {
        if let Err(e) = reset_stale_running(&reset_pool).await {
            tracing::warn!(error = %e, "outbox stale reset failed");
        }
        let mut iv = tokio::time::interval(Duration::from_secs(60));
        loop {
            iv.tick().await;
            if let Err(e) = reset_stale_running(&reset_pool).await {
                tracing::warn!(error = %e, "outbox stale reset failed");
            }
        }
    });
    let sync_pool = pool.clone();
    let mut sync_redis = redis.clone();
    let sync_rt = rt.clone();
    tokio::spawn(async move {
        let mut iv = tokio::time::interval(Duration::from_secs(30));
        loop {
            iv.tick().await;
            if let Err(e) = orbiteus_connectors::tick(
                &sync_pool,
                &mut sync_redis,
                &sync_rt.cfg,
                &sync_rt.modules,
                &sync_rt.connectors,
                &sync_rt.http,
            )
            .await
            {
                tracing::warn!(error = %e, "connector sync tick failed");
            }
        }
    });
    let sched_pool = pool.clone();
    let mut sched_redis = redis.clone();
    let sched_rt = rt.clone();
    tokio::spawn(async move {
        let mut iv = tokio::time::interval(Duration::from_secs(30));
        loop {
            iv.tick().await;
            crate::schedules::tick(&sched_pool, &mut sched_redis, &sched_rt).await;
        }
    });
    let prune_pool = pool;
    tokio::spawn(async move {
        let mut last_day: Option<time::Date> = None;
        let mut iv = tokio::time::interval(Duration::from_secs(30));
        loop {
            iv.tick().await;
            let now = time::OffsetDateTime::now_utc();
            if now.hour() == 2 && now.minute() == 30 {
                let d = now.date();
                if last_day != Some(d) {
                    match try_prune_locked(&prune_pool, &mut redis).await {
                        PruneAttempt::Settled => last_day = Some(d),
                        PruneAttempt::Retry => {}
                    }
                }
            }
        }
    });
}

/// `orbiteusd worker`: drain + prune, no HTTP.
pub async fn run(cfg: Config) -> anyhow::Result<()> {
    let sqlx =
        orbiteus_store::connect_sqlx(&cfg.database_url, cfg.database_max_connections).await?;
    let dirs = crate::modules_check::dirs_for(&cfg).context("modules")?;
    let pending = store_migrate::pending(&sqlx, &dirs).await?;
    refuse_if_pending(pending.len())?;
    let redis = connect_redis(&cfg.redis_url)
        .await
        .with_context(|| format!("redis {}", cfg.redis_url))?;
    let modules = ModuleRegistry::load(&cfg.modules_path, cfg.modules_enabled.as_deref())
        .context("load modules")?;
    let policies = Arc::new(
        orbiteus_rbac::PolicySet::from_registry(&modules)
            .unwrap_or_else(|_| orbiteus_rbac::PolicySet::kernel_only()),
    );
    let rt = ConnectorRuntime {
        cfg: Arc::new(cfg.clone()),
        modules: Arc::new(modules),
        connectors: Arc::new(ConnectorRegistry::product()),
        http: orbiteus_connectors::http_client()
            .unwrap_or_else(|e| panic!("outbound HTTP client (aws-lc-rs rustls) failed: {e}")),
        policies,
        handlers: Arc::new(orbiteus_actions::HandlerRegistry::product()),
        redis: redis.clone(),
    };
    spawn_loops(sqlx, redis, MailCfg::from_config(&cfg), rt);
    tracing::info!("orbiteusd worker running");
    tokio::signal::ctrl_c().await.ok();
    Ok(())
}

/// CLI `audit prune`.
pub async fn prune_cli(cfg: &Config, tenant_slug: Option<&str>) -> anyhow::Result<()> {
    let pool =
        orbiteus_store::connect_sqlx(&cfg.database_url, cfg.database_max_connections).await?;
    let only = if let Some(slug) = tenant_slug {
        let id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM kernel_tenants WHERE slug = $1")
            .bind(slug)
            .fetch_optional(&pool)
            .await?;
        Some(id.with_context(|| format!("unknown tenant `{slug}`"))?)
    } else {
        None
    };
    let n = prune_on(&pool, only).await?;
    println!("audit prune: deleted {n} row(s)");
    Ok(())
}

/// Apply retention on an open pool (tests + CLI).
pub async fn prune_on(pool: &PgPool, only_tenant: Option<Uuid>) -> anyhow::Result<u64> {
    Ok(orbiteus_store::prune_all(pool, only_tenant).await?)
}

/// Used by `serve`.
pub fn mail_from_config(cfg: &Config) -> MailCfg {
    MailCfg::from_config(cfg)
}

#[cfg(test)]
mod tests {
    use super::{MailCfg, deliver_mail};
    use serde_json::json;

    #[tokio::test]
    async fn empty_smtp_is_done() {
        let cfg = MailCfg {
            smtp_url: None,
            mail_from: None,
        };
        deliver_mail(
            &json!({"to": ["a@b.c"], "subject": "hi", "text": "body"}),
            &cfg,
        )
        .await
        .expect("log+ok");
    }

    #[tokio::test]
    async fn smtp_set_without_recipients_fails() {
        let cfg = MailCfg {
            smtp_url: Some("smtps://u:p@smtp.example.com:465".into()),
            mail_from: Some("from@acme.test".into()),
        };
        let err = deliver_mail(&json!({"subject": "hi", "text": "body"}), &cfg)
            .await
            .expect_err("no to");
        assert!(err.contains("no recipients"), "{err}");
        let err = deliver_mail(&json!({"to": [1], "subject": "hi", "text": "x"}), &cfg)
            .await
            .expect_err("non-string to");
        assert!(err.contains("no recipients"), "{err}");
    }
}
