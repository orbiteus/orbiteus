//! Dynamic object SQL. Identifiers are validated; never interpolated from
//! user strings that fail `ident_ok`.

use serde_json::{Map, Value};
use sqlx::postgres::PgQueryResult;
use sqlx::types::Json;
use sqlx::{PgPool, Postgres, QueryBuilder};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::StoreError;

/// Safe SQL identifier (`[a-z][a-z0-9_]*`).
pub fn ident_ok(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        }
        _ => false,
    }
}

fn quote(ident: &str) -> Result<String, StoreError> {
    if !ident_ok(ident) {
        return Err(StoreError::InvalidIdent);
    }
    Ok(format!("\"{ident}\""))
}

/// Comparison / membership operator on a column.
#[derive(Debug, Clone, Copy)]
pub enum Cmp {
    /// `=`.
    Eq,
    /// `<>`.
    Ne,
    /// `>`.
    Gt,
    /// `>=`.
    Gte,
    /// `<`.
    Lt,
    /// `<=`.
    Lte,
    /// `ILIKE %v%`.
    Contains,
    /// `ILIKE v%`.
    StartsWith,
    /// `IN`.
    In,
    /// `IS NULL`.
    IsNull,
    /// `IS NOT NULL`.
    IsNotNull,
    /// jsonb `?|`.
    Overlaps,
}

/// Bound value.
#[derive(Debug, Clone)]
pub enum Cell {
    /// JSON null.
    Null,
    /// Boolean.
    Bool(bool),
    /// Integer.
    I64(i64),
    /// Text / date / decimal as text.
    Text(String),
    /// UUID.
    Uuid(Uuid),
    /// JSON.
    Json(Value),
    /// Text array.
    Texts(Vec<String>),
    /// Timestamptz.
    Ts(OffsetDateTime),
}

/// One AND clause.
#[derive(Debug, Clone)]
pub struct Clause {
    /// Validated column.
    pub column: String,
    /// Operator.
    pub op: Cmp,
    /// Bind (ignored for null checks).
    pub value: Cell,
}

/// OR of AND-groups. Empty inner vec is TRUE.
#[derive(Debug, Clone, Default)]
pub struct ScopeSql {
    /// `None` = unrestricted (no extra predicate).
    pub deny: bool,
    /// Restricted branches; empty = unrestricted.
    pub branches: Option<Vec<Vec<Clause>>>,
}

/// Sort column.
#[derive(Debug, Clone)]
pub struct SortSpec {
    /// Column.
    pub column: String,
    /// DESC.
    pub desc: bool,
}

/// List query.
pub struct ListQuery<'a> {
    /// `m_module_object`.
    pub table: &'a str,
    /// Tenant.
    pub tenant_id: Uuid,
    /// `Some(true)` default active; `Some(false)` inactive only.
    pub active: Option<bool>,
    /// User filters (AND).
    pub filters: Vec<Clause>,
    /// Search OR.
    pub q: Option<(Vec<String>, String)>,
    /// RBAC.
    pub scope: ScopeSql,
    /// Order.
    pub sort: Vec<SortSpec>,
    /// Page.
    pub limit: i64,
    /// Skip.
    pub offset: i64,
    /// Count mode.
    pub count: CountMode,
}

/// `count` query param.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountMode {
    /// Full `COUNT(*)`.
    Exact,
    /// Cap at 10_000.
    Capped,
    /// Skip.
    None,
}

/// List payload.
pub struct ListResult {
    /// Records without `tenant_id`, with `etag`.
    pub items: Vec<Value>,
    /// Total or capped or none.
    pub total: Option<i64>,
    /// `true` when capped and hit the ceiling.
    pub total_capped: bool,
}

fn push_cell(qb: &mut QueryBuilder<Postgres>, cell: &Cell) {
    match cell {
        Cell::Null => {
            qb.push("NULL");
        }
        Cell::Bool(v) => {
            qb.push_bind(*v);
        }
        Cell::I64(v) => {
            qb.push_bind(*v);
        }
        Cell::Text(v) => {
            qb.push_bind(v.clone());
        }
        Cell::Uuid(v) => {
            qb.push_bind(*v);
        }
        Cell::Json(v) => {
            qb.push_bind(v.clone());
        }
        Cell::Texts(v) => {
            qb.push_bind(v.clone());
        }
        Cell::Ts(v) => {
            qb.push_bind(*v);
        }
    }
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn push_clause(qb: &mut QueryBuilder<Postgres>, c: &Clause) -> Result<(), StoreError> {
    let col = quote(&c.column)?;
    match c.op {
        Cmp::IsNull => {
            qb.push(&col);
            qb.push(" IS NULL");
        }
        Cmp::IsNotNull => {
            qb.push(&col);
            qb.push(" IS NOT NULL");
        }
        Cmp::Contains => {
            let Cell::Text(s) = &c.value else {
                return Err(StoreError::InvalidIdent);
            };
            qb.push(&col);
            qb.push(" ILIKE ");
            qb.push_bind(format!("%{}%", escape_like(s)));
            qb.push(" ESCAPE '\\'");
        }
        Cmp::StartsWith => {
            let Cell::Text(s) = &c.value else {
                return Err(StoreError::InvalidIdent);
            };
            qb.push(&col);
            qb.push(" ILIKE ");
            qb.push_bind(format!("{}%", escape_like(s)));
            qb.push(" ESCAPE '\\'");
        }
        Cmp::In => {
            qb.push(&col);
            qb.push(" IN (");
            match &c.value {
                Cell::Texts(vals) => {
                    if vals.is_empty() {
                        qb.push("NULL");
                    } else {
                        let mut sep = qb.separated(",");
                        for v in vals {
                            sep.push_bind(v.clone());
                        }
                    }
                }
                Cell::Text(s) => {
                    qb.push_bind(s.clone());
                }
                other => {
                    push_cell(qb, other);
                }
            }
            qb.push(")");
        }
        Cmp::Overlaps => {
            qb.push(&col);
            qb.push(" ?| ");
            push_cell(qb, &c.value);
            qb.push("::text[]");
        }
        Cmp::Eq | Cmp::Ne | Cmp::Gt | Cmp::Gte | Cmp::Lt | Cmp::Lte => {
            let op = match c.op {
                Cmp::Eq => " = ",
                Cmp::Ne => " <> ",
                Cmp::Gt => " > ",
                Cmp::Gte => " >= ",
                Cmp::Lt => " < ",
                Cmp::Lte => " <= ",
                _ => unreachable!(),
            };
            qb.push(&col);
            qb.push(op);
            push_cell(qb, &c.value);
        }
    }
    Ok(())
}

fn push_and(qb: &mut QueryBuilder<Postgres>, clauses: &[Clause]) -> Result<(), StoreError> {
    if clauses.is_empty() {
        qb.push("TRUE");
        return Ok(());
    }
    qb.push("(");
    for (i, c) in clauses.iter().enumerate() {
        if i > 0 {
            qb.push(" AND ");
        }
        push_clause(qb, c)?;
    }
    qb.push(")");
    Ok(())
}

fn push_where(qb: &mut QueryBuilder<Postgres>, q: &ListQuery<'_>) -> Result<(), StoreError> {
    let table = quote(q.table)?;
    qb.push(" FROM ");
    qb.push(&table);
    qb.push(" t WHERE t.tenant_id = ");
    qb.push_bind(q.tenant_id);
    if let Some(active) = q.active {
        qb.push(" AND t.active = ");
        qb.push_bind(active);
    }
    for f in &q.filters {
        qb.push(" AND ");
        push_clause(qb, f)?;
    }
    if let Some((cols, needle)) = &q.q {
        qb.push(" AND (");
        for (i, col) in cols.iter().enumerate() {
            if i > 0 {
                qb.push(" OR ");
            }
            push_clause(
                qb,
                &Clause {
                    column: col.clone(),
                    op: Cmp::Contains,
                    value: Cell::Text(needle.clone()),
                },
            )?;
        }
        if cols.is_empty() {
            qb.push("FALSE");
        }
        qb.push(")");
    }
    if q.scope.deny {
        qb.push(" AND FALSE");
        return Ok(());
    }
    if let Some(branches) = &q.scope.branches {
        qb.push(" AND (");
        for (i, br) in branches.iter().enumerate() {
            if i > 0 {
                qb.push(" OR ");
            }
            push_and(qb, br)?;
        }
        if branches.is_empty() {
            qb.push("TRUE");
        }
        qb.push(")");
    }
    Ok(())
}

/// ETag from `updated_at` (microseconds since epoch, quoted).
pub fn etag_of(ts: OffsetDateTime) -> String {
    let us = ts.unix_timestamp_nanos() / 1_000;
    format!("\"{us}\"")
}

/// Parse `If-Match` / JSON etag into `updated_at`.
pub fn parse_etag(raw: &str) -> Option<OffsetDateTime> {
    let s = raw.trim().trim_matches('"');
    let us: i128 = s.parse().ok()?;
    OffsetDateTime::from_unix_timestamp_nanos(us.checked_mul(1_000)?).ok()
}

fn attach_etag(mut rec: Value, ts: OffsetDateTime) -> Value {
    if let Value::Object(map) = &mut rec {
        map.remove("tenant_id");
        map.insert("etag".into(), Value::String(etag_of(ts)));
    }
    rec
}

/// List rows.
pub async fn list(pool: &PgPool, q: ListQuery<'_>) -> Result<ListResult, StoreError> {
    let table = quote(q.table)?;
    let mut data_qb: QueryBuilder<Postgres> =
        QueryBuilder::new("SELECT to_jsonb(t) AS rec, t.updated_at");
    push_where(&mut data_qb, &q)?;
    if q.sort.is_empty() {
        data_qb.push(" ORDER BY t.created_at DESC");
    } else {
        data_qb.push(" ORDER BY ");
        for (i, s) in q.sort.iter().enumerate() {
            if i > 0 {
                data_qb.push(", ");
            }
            data_qb.push(&quote(&s.column)?);
            if s.desc {
                data_qb.push(" DESC");
            } else {
                data_qb.push(" ASC");
            }
        }
    }
    data_qb.push(" LIMIT ");
    data_qb.push_bind(q.limit);
    data_qb.push(" OFFSET ");
    data_qb.push_bind(q.offset);
    let rows: Vec<(Json<Value>, OffsetDateTime)> = data_qb.build_query_as().fetch_all(pool).await?;
    let mut items = Vec::with_capacity(rows.len());
    for (rec, ts) in rows {
        items.push(attach_etag(rec.0, ts));
    }

    let (total, total_capped) = match q.count {
        CountMode::None => (None, false),
        CountMode::Exact => {
            let mut cqb: QueryBuilder<Postgres> = QueryBuilder::new("SELECT count(*)::bigint AS n");
            push_where(&mut cqb, &q)?;
            let n: i64 = cqb.build_query_as::<(i64,)>().fetch_one(pool).await?.0;
            (Some(n), false)
        }
        CountMode::Capped => {
            let mut cqb: QueryBuilder<Postgres> =
                QueryBuilder::new("SELECT count(*)::bigint AS n FROM (SELECT 1");
            push_where(&mut cqb, &q)?;
            cqb.push(" LIMIT 10001) s");
            let n: i64 = cqb.build_query_as::<(i64,)>().fetch_one(pool).await?.0;
            let _ = table;
            if n > 10_000 {
                (Some(10_000), true)
            } else {
                (Some(n), false)
            }
        }
    };
    Ok(ListResult {
        items,
        total,
        total_capped,
    })
}

fn map_db(e: sqlx::Error) -> StoreError {
    if let sqlx::Error::Database(d) = &e
        && d.code().as_deref() == Some("23505")
    {
        return StoreError::Unique;
    }
    StoreError::Sqlx(e)
}

/// Fetch one row by id (tenant + scope). `None` if not visible.
pub async fn get(
    pool: &PgPool,
    table: &str,
    tenant_id: Uuid,
    id: Uuid,
    scope: &ScopeSql,
) -> Result<Option<Value>, StoreError> {
    let mut q = ListQuery {
        table,
        tenant_id,
        active: None,
        filters: vec![Clause {
            column: "id".into(),
            op: Cmp::Eq,
            value: Cell::Uuid(id),
        }],
        q: None,
        scope: scope.clone(),
        sort: vec![],
        limit: 1,
        offset: 0,
        count: CountMode::None,
    };
    if scope.deny {
        q.scope.deny = true;
    }
    let res = list(pool, q).await?;
    Ok(res.items.into_iter().next())
}

/// Insert and return the row.
pub async fn insert(
    pool: &PgPool,
    table: &str,
    tenant_id: Uuid,
    id: Uuid,
    user_id: Uuid,
    fields: &Map<String, Value>,
) -> Result<Value, StoreError> {
    let table_q = quote(table)?;
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("INSERT INTO ");
    qb.push(&table_q);
    qb.push(" (id, tenant_id, created_by, updated_by");
    for k in fields.keys() {
        qb.push(", ");
        qb.push(&quote(k)?);
    }
    qb.push(") VALUES (");
    qb.push_bind(id);
    qb.push(", ");
    qb.push_bind(tenant_id);
    qb.push(", ");
    qb.push_bind(user_id);
    qb.push(", ");
    qb.push_bind(user_id);
    for v in fields.values() {
        qb.push(", ");
        push_json_bind(&mut qb, v);
    }
    qb.push(") RETURNING to_jsonb(");
    qb.push(&table_q);
    qb.push(".*) AS rec, updated_at");
    let (rec, ts): (Json<Value>, OffsetDateTime) =
        qb.build_query_as().fetch_one(pool).await.map_err(map_db)?;
    Ok(attach_etag(rec.0, ts))
}

fn push_json_bind(qb: &mut QueryBuilder<Postgres>, v: &Value) {
    match v {
        Value::Null => {
            qb.push("NULL");
        }
        Value::Bool(b) => {
            qb.push_bind(*b);
        }
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                qb.push_bind(i);
            } else if let Some(f) = n.as_f64() {
                qb.push_bind(f);
            } else {
                qb.push_bind(n.to_string());
            }
        }
        Value::String(s) => {
            if let Ok(u) = Uuid::parse_str(s) {
                qb.push_bind(u);
            } else {
                qb.push_bind(s.clone());
            }
        }
        other => {
            qb.push_bind(other.clone());
        }
    }
}

/// Patch writable columns. `if_match` is optional `updated_at`.
#[allow(clippy::too_many_arguments)]
pub async fn update(
    pool: &PgPool,
    table: &str,
    tenant_id: Uuid,
    id: Uuid,
    user_id: Uuid,
    fields: &Map<String, Value>,
    if_match: Option<OffsetDateTime>,
    scope: &ScopeSql,
) -> Result<Value, StoreError> {
    if fields.is_empty() {
        return get(pool, table, tenant_id, id, scope)
            .await?
            .ok_or(StoreError::ObjectNotFound);
    }
    let table_q = quote(table)?;
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("UPDATE ");
    qb.push(&table_q);
    qb.push(" SET updated_at = now(), updated_by = ");
    qb.push_bind(user_id);
    for (k, v) in fields {
        qb.push(", ");
        qb.push(&quote(k)?);
        qb.push(" = ");
        push_json_bind(&mut qb, v);
    }
    qb.push(" WHERE tenant_id = ");
    qb.push_bind(tenant_id);
    qb.push(" AND id = ");
    qb.push_bind(id);
    if let Some(ts) = if_match {
        qb.push(" AND updated_at = ");
        qb.push_bind(ts);
    }
    push_scope_and(&mut qb, scope)?;
    qb.push(" RETURNING to_jsonb(");
    qb.push(&table_q);
    qb.push(".*) AS rec, updated_at");
    let row: Option<(Json<Value>, OffsetDateTime)> = qb
        .build_query_as()
        .fetch_optional(pool)
        .await
        .map_err(map_db)?;
    match row {
        Some((rec, ts)) => Ok(attach_etag(rec.0, ts)),
        None => {
            if if_match.is_some() && get(pool, table, tenant_id, id, scope).await?.is_some() {
                return Err(StoreError::Precondition);
            }
            Err(StoreError::ObjectNotFound)
        }
    }
}

fn push_scope_and(qb: &mut QueryBuilder<Postgres>, scope: &ScopeSql) -> Result<(), StoreError> {
    if scope.deny {
        qb.push(" AND FALSE");
        return Ok(());
    }
    if let Some(branches) = &scope.branches {
        qb.push(" AND (");
        for (i, br) in branches.iter().enumerate() {
            if i > 0 {
                qb.push(" OR ");
            }
            push_and(qb, br)?;
        }
        if branches.is_empty() {
            qb.push("TRUE");
        }
        qb.push(")");
    }
    Ok(())
}

/// Soft-delete (`active = false`).
pub async fn soft_delete(
    pool: &PgPool,
    table: &str,
    tenant_id: Uuid,
    id: Uuid,
    user_id: Uuid,
    if_match: Option<OffsetDateTime>,
    scope: &ScopeSql,
) -> Result<PgQueryResult, StoreError> {
    let table_q = quote(table)?;
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("UPDATE ");
    qb.push(&table_q);
    qb.push(" SET active = false, updated_at = now(), updated_by = ");
    qb.push_bind(user_id);
    qb.push(" WHERE tenant_id = ");
    qb.push_bind(tenant_id);
    qb.push(" AND id = ");
    qb.push_bind(id);
    qb.push(" AND active = true");
    if let Some(ts) = if_match {
        qb.push(" AND updated_at = ");
        qb.push_bind(ts);
    }
    push_scope_and(&mut qb, scope)?;
    let res = qb.build().execute(pool).await.map_err(map_db)?;
    if res.rows_affected() == 0 {
        if if_match.is_some() && get(pool, table, tenant_id, id, scope).await?.is_some() {
            return Err(StoreError::Precondition);
        }
        return Err(StoreError::ObjectNotFound);
    }
    Ok(res)
}

/// Current ETag for 412 responses.
pub async fn current_etag(
    pool: &PgPool,
    table: &str,
    tenant_id: Uuid,
    id: Uuid,
) -> Result<Option<String>, StoreError> {
    let table_q = quote(table)?;
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("SELECT updated_at FROM ");
    qb.push(&table_q);
    qb.push(" WHERE tenant_id = ");
    qb.push_bind(tenant_id);
    qb.push(" AND id = ");
    qb.push_bind(id);
    let ts: Option<(OffsetDateTime,)> = qb.build_query_as().fetch_optional(pool).await?;
    Ok(ts.map(|t| etag_of(t.0)))
}
