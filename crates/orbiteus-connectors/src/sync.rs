//! Scheduled pull → canonical upsert (chapter 27).

use std::collections::HashMap;
use std::time::Duration;

use orbiteus_core::realtime as rt;
use orbiteus_core::{Actor, AuthMethod, Config, Principal, new_id};
use orbiteus_modules::{FieldType, ModuleRegistry, SyncBlock, table_name};
use orbiteus_store::objects::{SqlType, SyncWrite, WriteCol};
use orbiteus_store::{AuditEntry, Outcome};
use redis::aio::ConnectionManager;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::call::decrypt_secrets;
use crate::ctx::{ConnectorCtx, PullPage};
use crate::error::ConnectorError;
use crate::registry::ConnectorRegistry;

async fn publish_object_coalesced(redis: &mut ConnectionManager, tenant_id: Uuid, object: &str) {
    let key = rt::coalesce_key(tenant_id, object);
    let ok: Result<Option<String>, _> = redis::cmd("SET")
        .arg(&key)
        .arg("1")
        .arg("NX")
        .arg("PX")
        .arg(5000)
        .query_async(redis)
        .await;
    match ok {
        Ok(Some(_)) => {}
        Ok(None) => return,
        Err(e) => {
            tracing::warn!(error = %e, "realtime coalesce SET failed");
            return;
        }
    }
    let env = rt::object_envelope(tenant_id, object, None, "update");
    let ch = rt::channel(tenant_id);
    let body = rt::encode(&env);
    if let Err(e) = redis::cmd("PUBLISH")
        .arg(&ch)
        .arg(&body)
        .query_async::<isize>(redis)
        .await
    {
        tracing::warn!(error = %e, "realtime publish failed");
    }
}

fn sql_of(ty: FieldType) -> SqlType {
    match ty {
        FieldType::Bool => SqlType::Bool,
        FieldType::Int => SqlType::Int,
        FieldType::Uuid | FieldType::Ref => SqlType::Uuid,
        FieldType::Datetime => SqlType::Ts,
        FieldType::Json => SqlType::Json,
        FieldType::Date => SqlType::Date,
        FieldType::Decimal => SqlType::Numeric,
        FieldType::String | FieldType::Text | FieldType::Enum => SqlType::Text,
    }
}

fn remote_get(rec: &serde_json::Map<String, Value>, path: &str) -> Value {
    let mut cur = Value::Object(rec.clone());
    for part in path.split('.') {
        match cur {
            Value::Object(ref m) => {
                cur = m.get(part).cloned().unwrap_or(Value::Null);
            }
            _ => return Value::Null,
        }
    }
    cur
}

fn as_source_id(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Run one instance to completion (or error). Caller holds the Redis lock.
pub async fn run_instance(
    pool: &PgPool,
    redis: &mut ConnectionManager,
    cfg: &Config,
    modules: &ModuleRegistry,
    registry: &ConnectorRegistry,
    http: &reqwest::Client,
    inst: &orbiteus_store::connectors::ConnectorInstance,
) -> Result<Value, ConnectorError> {
    let fun = registry.get(&inst.connector_type).ok_or_else(|| {
        ConnectorError::InvalidInput(format!("unknown type `{}`", inst.connector_type))
    })?;
    let secrets = decrypt_secrets(cfg, inst.secret_enc.as_deref())?;
    let ctx = ConnectorCtx {
        tenant_id: inst.tenant_id,
        instance_id: inst.id,
        instance_name: inst.name.clone(),
        config: inst.config.clone(),
        secrets,
        http: http.clone(),
        request_id: new_id().to_string(),
    };
    let mappings = mappings_for(modules, &inst.connector_type, &inst.config);
    let mut counts = json!({});
    for block in mappings {
        let page_counts =
            sync_object(pool, redis, modules, fun.as_ref(), &ctx, inst, &block).await?;
        counts[block.object.clone()] = page_counts;
    }
    Ok(counts)
}

fn mappings_for(modules: &ModuleRegistry, connector_type: &str, config: &Value) -> Vec<SyncBlock> {
    let allow: Option<std::collections::HashSet<&str>> = config
        .get("resources")
        .and_then(Value::as_object)
        .map(|o| o.keys().map(String::as_str).collect());
    let mut out = Vec::new();
    for name in &modules.order {
        let Some(m) = modules.modules.get(name) else {
            continue;
        };
        for (_, c) in &m.connectors {
            if c.connector_type != connector_type {
                continue;
            }
            for block in &c.sync {
                if let Some(allow) = &allow
                    && !allow.contains(block.remote.as_str())
                {
                    continue;
                }
                out.push(block.clone());
            }
        }
    }
    out
}

async fn sync_object(
    pool: &PgPool,
    redis: &mut ConnectionManager,
    modules: &ModuleRegistry,
    connector: &dyn crate::ctx::Connector,
    ctx: &ConnectorCtx,
    inst: &orbiteus_store::connectors::ConnectorInstance,
    block: &SyncBlock,
) -> Result<Value, ConnectorError> {
    let (module, object) = block
        .object
        .split_once('.')
        .ok_or_else(|| ConnectorError::InvalidInput(format!("bad object {}", block.object)))?;
    let Some((_lm, model)) = modules.object(module, object) else {
        return Err(ConnectorError::InvalidInput(format!(
            "unknown object {}",
            block.object
        )));
    };
    let table = table_name(module, object);
    let mut cursor = orbiteus_store::connectors::get_cursor(pool, inst.id, &block.object)
        .await
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
    let started_at_head = cursor.is_none();
    let mut inserted = 0u64;
    let mut updated = 0u64;
    let mut unchanged = 0u64;
    let mut unresolved = 0u64;
    let mut deactivated = 0u64;
    let mut seen: Vec<String> = Vec::new();
    loop {
        let page = pull_with_429(connector, ctx, &block.remote, cursor.clone()).await?;
        let writes = map_page(pool, modules, inst, model, block, &page, &mut unresolved).await?;
        for w in &writes {
            seen.push(w.source_id.clone());
        }
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| ConnectorError::Internal(e.to_string()))?;
        let c = orbiteus_store::objects::sync_upsert_page(
            &mut tx,
            &table,
            inst.tenant_id,
            &inst.name,
            &writes,
        )
        .await
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
        orbiteus_store::connectors::save_cursor(
            &mut tx,
            inst.id,
            &block.object,
            page.next_cursor.as_deref(),
        )
        .await
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
        tx.commit()
            .await
            .map_err(|e| ConnectorError::Internal(e.to_string()))?;
        if c.inserted + c.updated > 0 {
            publish_object_coalesced(redis, inst.tenant_id, &block.object).await;
        }
        inserted += c.inserted;
        updated += c.updated;
        unchanged += c.unchanged;
        cursor = page.next_cursor.clone();
        if page.next_cursor.is_none() {
            break;
        }
    }
    if block.deactivate_missing && started_at_head {
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| ConnectorError::Internal(e.to_string()))?;
        deactivated = orbiteus_store::objects::deactivate_unseen(
            &mut tx,
            &table,
            inst.tenant_id,
            &inst.name,
            &seen,
        )
        .await
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
        tx.commit()
            .await
            .map_err(|e| ConnectorError::Internal(e.to_string()))?;
    }
    Ok(json!({
        "inserted": inserted,
        "updated": updated,
        "unchanged": unchanged,
        "unresolved": unresolved,
        "deactivated": deactivated,
    }))
}

async fn pull_with_429(
    connector: &dyn crate::ctx::Connector,
    ctx: &ConnectorCtx,
    remote: &str,
    cursor: Option<String>,
) -> Result<PullPage, ConnectorError> {
    loop {
        match connector.pull(ctx, remote, cursor.clone()).await {
            Err(ConnectorError::RateLimited { retry_after_secs }) => {
                tokio::time::sleep(Duration::from_secs(retry_after_secs.unwrap_or(1).max(1))).await;
            }
            Err(ConnectorError::Timeout) => {
                tokio::time::sleep(Duration::from_secs(1)).await;
                match connector.pull(ctx, remote, cursor.clone()).await {
                    Err(ConnectorError::Timeout) => {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        return connector.pull(ctx, remote, cursor.clone()).await;
                    }
                    other => return other,
                }
            }
            other => return other,
        }
    }
}

async fn map_page(
    pool: &PgPool,
    modules: &ModuleRegistry,
    inst: &orbiteus_store::connectors::ConnectorInstance,
    model: &orbiteus_modules::ObjectModel,
    block: &SyncBlock,
    page: &PullPage,
    unresolved: &mut u64,
) -> Result<Vec<SyncWrite>, ConnectorError> {
    let mut ref_cache: HashMap<(String, String), Option<Uuid>> = HashMap::new();
    let mut out = Vec::new();
    for rec in &page.records {
        let Some(sid) = as_source_id(&remote_get(rec, &block.id_field)) else {
            *unresolved += 1;
            continue;
        };
        let mut cols = Vec::new();
        for f in &model.field {
            if let Some(remote_field) = block.fields.get(&f.name) {
                cols.push(WriteCol {
                    name: f.name.clone(),
                    sql: sql_of(f.ty),
                    value: remote_get(rec, remote_field),
                });
            } else if let Some(rf) = block.refs.get(&f.name) {
                let remote_id = as_source_id(&remote_get(rec, &rf.remote_field));
                let id = match remote_id {
                    Some(rid) => {
                        resolve_ref(pool, modules, inst, &rf.object, &rid, &mut ref_cache).await?
                    }
                    None => None,
                };
                if id.is_none() {
                    *unresolved += 1;
                }
                cols.push(WriteCol {
                    name: f.name.clone(),
                    sql: SqlType::Uuid,
                    value: id
                        .map(|u| Value::String(u.to_string()))
                        .unwrap_or(Value::Null),
                });
            } else if let Some(def) = block.defaults.get(&f.name) {
                cols.push(WriteCol {
                    name: f.name.clone(),
                    sql: sql_of(f.ty),
                    value: def.clone(),
                });
            }
        }
        out.push(SyncWrite {
            id: new_id(),
            source_id: sid,
            cols,
        });
    }
    Ok(out)
}

async fn resolve_ref(
    pool: &PgPool,
    modules: &ModuleRegistry,
    inst: &orbiteus_store::connectors::ConnectorInstance,
    object: &str,
    source_id: &str,
    cache: &mut HashMap<(String, String), Option<Uuid>>,
) -> Result<Option<Uuid>, ConnectorError> {
    let key = (object.to_string(), source_id.to_string());
    if let Some(v) = cache.get(&key) {
        return Ok(*v);
    }
    let (module, name) = object
        .split_once('.')
        .ok_or_else(|| ConnectorError::InvalidInput(format!("bad ref object {object}")))?;
    let table = table_name(module, name);
    if !orbiteus_store::objects::ident_ok(&table) {
        return Err(ConnectorError::InvalidInput("bad table".into()));
    }
    let mut qb: sqlx::QueryBuilder<sqlx::Postgres> = sqlx::QueryBuilder::new("SELECT id FROM ");
    qb.push(format!("\"{table}\""));
    qb.push(" WHERE tenant_id = ");
    qb.push_bind(inst.tenant_id);
    qb.push(" AND source_system = ");
    qb.push_bind(&inst.name);
    qb.push(" AND source_id = ");
    qb.push_bind(source_id);
    let id: Option<Uuid> = qb
        .build_query_scalar()
        .fetch_optional(pool)
        .await
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
    cache.insert(key, id);
    let _ = modules;
    Ok(id)
}

const LOCK_PX_MS: i64 = 300_000;

/// Try Redis lock; `None` = another replica holds it.
pub async fn acquire_lock(
    redis: &mut ConnectionManager,
    instance_id: Uuid,
    token: &str,
) -> Result<bool, ConnectorError> {
    let key = format!("orb:lock:sync:{instance_id}");
    let got: Option<String> = redis::cmd("SET")
        .arg(&key)
        .arg(token)
        .arg("NX")
        .arg("PX")
        .arg(LOCK_PX_MS)
        .query_async(redis)
        .await
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
    Ok(got.as_deref() == Some("OK"))
}

/// Heartbeat: extend TTL only if we still own the lock.
pub async fn heartbeat(
    redis: &mut ConnectionManager,
    instance_id: Uuid,
    token: &str,
) -> Result<bool, ConnectorError> {
    let key = format!("orb:lock:sync:{instance_id}");
    let script = r#"
        if redis.call('GET', KEYS[1]) == ARGV[1] then
            return redis.call('PEXPIRE', KEYS[1], ARGV[2])
        else
            return 0
        end
    "#;
    let n: i64 = redis::cmd("EVAL")
        .arg(script)
        .arg(1)
        .arg(&key)
        .arg(token)
        .arg(LOCK_PX_MS.to_string())
        .query_async(redis)
        .await
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
    Ok(n == 1)
}

/// Release if we own it.
pub async fn release_lock(
    redis: &mut ConnectionManager,
    instance_id: Uuid,
    token: &str,
) -> Result<(), ConnectorError> {
    let key = format!("orb:lock:sync:{instance_id}");
    let script = r#"
        if redis.call('GET', KEYS[1]) == ARGV[1] then
            return redis.call('DEL', KEYS[1])
        else
            return 0
        end
    "#;
    let _: i64 = redis::cmd("EVAL")
        .arg(script)
        .arg(1)
        .arg(&key)
        .arg(token)
        .query_async(redis)
        .await
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
    Ok(())
}

/// One scheduler tick: due instances, lock, sync, audit.
pub async fn tick(
    pool: &PgPool,
    redis: &mut ConnectionManager,
    cfg: &Config,
    modules: &ModuleRegistry,
    registry: &ConnectorRegistry,
    http: &reqwest::Client,
) -> Result<usize, ConnectorError> {
    let due = orbiteus_store::connectors::due_for_sync(pool)
        .await
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
    let mut n = 0usize;
    for inst in due {
        let token = new_id().to_string();
        if !acquire_lock(redis, inst.id, &token).await? {
            continue;
        }
        n += 1;
        let pool_hb = pool.clone();
        let inst_id = inst.id;
        let token_hb = token.clone();
        let mut redis_hb = redis.clone();
        let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel::<()>();
        let hb = tokio::spawn(async move {
            let mut iv = tokio::time::interval(Duration::from_secs(60));
            loop {
                tokio::select! {
                    _ = &mut stop_rx => break,
                    _ = iv.tick() => {
                        match heartbeat(&mut redis_hb, inst_id, &token_hb).await {
                            Ok(true) => {}
                            Ok(false) | Err(_) => break,
                        }
                    }
                }
            }
            let _ = pool_hb;
        });
        let result = run_instance(pool, redis, cfg, modules, registry, http, &inst).await;
        let _ = stop_tx.send(());
        let _ = hb.await;
        let (err, counts) = match &result {
            Ok(c) => (None, c.clone()),
            Err(e) => (Some(e.to_string()), json!({})),
        };
        if let Err(e) =
            orbiteus_store::connectors::set_sync_result(pool, inst.id, err.as_deref()).await
        {
            tracing::error!(error = %e, "set_sync_result");
        }
        let principal = Principal {
            user_id: inst.tenant_id,
            tenant_id: inst.tenant_id,
            actor: Actor::System,
            auth: AuthMethod::Cookie,
            is_superadmin: true,
            request_id: new_id().to_string(),
        };
        if let Err(e) = orbiteus_store::record_standalone(
            pool,
            AuditEntry {
                principal: &principal,
                object: None,
                record_id: None,
                operation: "connector.sync",
                action_id: None,
                outcome: if err.is_none() {
                    Outcome::Ok
                } else {
                    Outcome::Error
                },
                diff: None,
                metadata: json!({
                    "instance_id": inst.id,
                    "counts": counts,
                    "error": err,
                }),
            },
        )
        .await
        {
            tracing::error!(error = %e, "connector.sync audit");
        }
        let _ = release_lock(redis, inst.id, &token).await;
    }
    Ok(n)
}

#[cfg(test)]
mod mapping_tests {
    use super::*;

    #[test]
    fn filters_sync_blocks_by_instance_resources() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../orbiteus-modules/tests/fixtures/valid");
        let reg = ModuleRegistry::load(&dir, None).expect("load");
        let only = mappings_for(&reg, "http_json", &json!({ "resources": { "items": {} } }));
        assert!(!only.is_empty());
        assert!(only.iter().all(|b| b.remote == "items"));
        let none = mappings_for(&reg, "http_json", &json!({ "resources": { "nope": {} } }));
        assert!(none.is_empty());
        let all = mappings_for(&reg, "http_json", &json!({}));
        assert!(all.len() >= only.len());
    }
}
