//! F1 — model TOML → CREATE/ALTER SQL (`orbiteusd make-migration`).

use std::collections::{BTreeMap, BTreeSet};

use crate::types::{FieldDef, FieldType, ObjectModel};
use crate::validate::{ident_ok, table_name};

/// One column in `information_schema`.
#[derive(Debug, Clone)]
pub struct CatalogColumn {
    /// Column name.
    pub name: String,
    /// `udt_name`.
    pub udt: String,
}

/// Diff result.
#[derive(Debug, Clone, Default)]
pub struct MigrationPlan {
    /// SQL to write (empty ⇒ no file).
    pub sql: String,
    /// Warnings (drops / type changes).
    pub warnings: Vec<String>,
}

/// CREATE TABLE + indexes for one object (no catalog).
pub fn create_table_sql(module: &str, model: &ObjectModel) -> Result<String, String> {
    if !ident_ok(module) || !ident_ok(&model.object) {
        return Err("invalid identifier".into());
    }
    let table = table_name(module, model.object.as_str());
    let mut out = String::new();
    out.push_str(&format!("CREATE TABLE {table} (\n"));
    out.push_str("  id uuid PRIMARY KEY,\n");
    out.push_str("  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),\n");
    out.push_str("  created_at timestamptz NOT NULL DEFAULT now(),\n");
    out.push_str("  updated_at timestamptz NOT NULL DEFAULT now(),\n");
    out.push_str("  created_by uuid, updated_by uuid,\n");
    out.push_str("  active boolean NOT NULL DEFAULT true,\n");
    out.push_str("  source_system text, source_id text, source_synced_at timestamptz");
    for f in &model.field {
        out.push_str(",\n");
        out.push_str("  ");
        out.push_str(&column_ddl(module, f)?);
    }
    out.push_str(",\n  UNIQUE (tenant_id, source_system, source_id)");
    for f in &model.field {
        if f.unique {
            out.push_str(&format!(",\n  UNIQUE (tenant_id, {})", f.name));
        }
    }
    out.push_str("\n);\n");
    out.push_str(&format!(
        "CREATE INDEX ON {table} (tenant_id, created_at DESC) WHERE active;\n"
    ));
    for f in &model.field {
        if f.ty == FieldType::Ref {
            out.push_str(&format!("CREATE INDEX ON {table} ({});\n", f.name));
        }
        if f.searchable {
            out.push_str(&format!(
                "CREATE INDEX ON {table} USING gin ({0} gin_trgm_ops);\n",
                f.name
            ));
        }
        if btree_eq_index(model, f) {
            out.push_str(&format!(
                "CREATE INDEX ON {table} (tenant_id, {});\n",
                f.name
            ));
        }
    }
    for col in &model.index_for_grouping {
        if ident_ok(col) {
            out.push_str(&format!(
                "CREATE INDEX ON {table} (tenant_id, {col}, updated_at DESC) WHERE active;\n"
            ));
        }
    }
    Ok(out)
}

fn btree_eq_index(model: &ObjectModel, f: &FieldDef) -> bool {
    if f.unique {
        return false;
    }
    if f.searchable {
        return true;
    }
    let sort = model.default_sort.trim_start_matches('-');
    if f.name == sort && !matches!(sort, "created_at" | "updated_at" | "id") {
        return true;
    }
    match f.ty {
        FieldType::String => f.max_length.is_some(),
        FieldType::Text
        | FieldType::Enum
        | FieldType::Int
        | FieldType::Decimal
        | FieldType::Bool
        | FieldType::Date
        | FieldType::Datetime
        | FieldType::Uuid
        | FieldType::Ref
        | FieldType::Json => false,
    }
}

fn column_ddl(module: &str, f: &FieldDef) -> Result<String, String> {
    if !ident_ok(&f.name) {
        return Err(format!("invalid field {}", f.name));
    }
    let ty = match f.ty {
        FieldType::String | FieldType::Text | FieldType::Enum => "text",
        FieldType::Int => "bigint",
        FieldType::Decimal => "numeric(18,4)",
        FieldType::Bool => "boolean",
        FieldType::Date => "date",
        FieldType::Datetime => "timestamptz",
        FieldType::Uuid | FieldType::Ref => "uuid",
        FieldType::Json => "jsonb",
    };
    let mut s = format!("{} {ty}", f.name);
    if f.required {
        s.push_str(" NOT NULL");
    }
    if let Some(def) = &f.default {
        s.push_str(" DEFAULT ");
        s.push_str(&sql_default(def, f.ty));
    }
    if f.ty == FieldType::Enum {
        let vals = f.values.as_ref().ok_or("enum without values")?;
        let list: Vec<String> = vals.iter().map(|v| format!("'{v}'")).collect();
        s.push_str(&format!(" CHECK ({} IN ({}))", f.name, list.join(",")));
    }
    if f.ty == FieldType::Ref {
        let target = f
            .ref_target
            .as_deref()
            .ok_or_else(|| format!("{} missing ref", f.name))?;
        if target == "kernel.user" {
            s.push_str(" REFERENCES kernel_users(id)");
        } else if let Some((m, o)) = target.split_once('.')
            && (m == module || ident_ok(m))
        {
            s.push_str(&format!(" REFERENCES {}(id)", table_name(m, o)));
        }
    }
    Ok(s)
}

fn sql_default(v: &serde_json::Value, ty: FieldType) -> String {
    if ty == FieldType::Json {
        return format!("'{v}'::jsonb");
    }
    match v {
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => format!("'{s}'"),
        serde_json::Value::Null => "NULL".into(),
        _ => format!("'{v}'"),
    }
}

/// Diff models against a catalog map `table → columns`.
pub fn plan(
    module: &str,
    models: &[ObjectModel],
    catalog: &BTreeMap<String, Vec<CatalogColumn>>,
) -> Result<MigrationPlan, String> {
    let mut sql = String::new();
    let mut warnings = Vec::new();
    let mut need_trgm = false;
    for model in models {
        if model.field.iter().any(|f| f.searchable)
            && !catalog.contains_key(&table_name(module, &model.object))
        {
            need_trgm = true;
        }
        if model.field.iter().any(|f| f.searchable) {
            let t = table_name(module, &model.object);
            if let Some(cols) = catalog.get(&t) {
                let names: BTreeSet<_> = cols.iter().map(|c| c.name.as_str()).collect();
                for f in &model.field {
                    if f.searchable && !names.contains(f.name.as_str()) {
                        need_trgm = true;
                    }
                }
            } else {
                need_trgm = true;
            }
        }
    }
    if need_trgm {
        sql.push_str("CREATE EXTENSION IF NOT EXISTS pg_trgm;\n\n");
    }
    for model in models {
        let table = table_name(module, &model.object);
        match catalog.get(&table) {
            None => {
                sql.push_str(&create_table_sql(module, model)?);
                sql.push('\n');
            }
            Some(cols) => {
                let existing: BTreeMap<_, _> = cols
                    .iter()
                    .map(|c| (c.name.as_str(), c.udt.as_str()))
                    .collect();
                for f in &model.field {
                    match existing.get(f.name.as_str()) {
                        None => {
                            if f.required && f.default.is_none() {
                                return Err(format!(
                                    "new required field `{}.{}` needs a default in TOML",
                                    model.object, f.name
                                ));
                            }
                            sql.push_str(&format!(
                                "ALTER TABLE {table} ADD COLUMN {};\n",
                                column_ddl(module, f)?
                            ));
                            if f.ty == FieldType::Ref {
                                sql.push_str(&format!("CREATE INDEX ON {table} ({});\n", f.name));
                            }
                            if f.searchable {
                                sql.push_str(&format!(
                                    "CREATE INDEX ON {table} USING gin ({0} gin_trgm_ops);\n",
                                    f.name
                                ));
                            }
                            if btree_eq_index(model, f) {
                                sql.push_str(&format!(
                                    "CREATE INDEX ON {table} (tenant_id, {});\n",
                                    f.name
                                ));
                            }
                        }
                        Some(udt) => {
                            let want = crate::types::postgres_udt(f.ty);
                            if !udt_matches(udt, want) {
                                warnings.push(format!(
                                    "type change {}.{}: {udt} → {want} (manual)",
                                    model.object, f.name
                                ));
                            }
                        }
                    }
                }
                for name in existing.keys() {
                    if SYSTEM.contains(name) {
                        continue;
                    }
                    if !model.field.iter().any(|f| f.name == *name) {
                        warnings.push(format!(
                            "removed field {table}.{name} — suggested: ALTER TABLE {table} DROP COLUMN {name};"
                        ));
                    }
                }
            }
        }
    }
    Ok(MigrationPlan { sql, warnings })
}

const SYSTEM: &[&str] = &[
    "id",
    "tenant_id",
    "created_at",
    "updated_at",
    "created_by",
    "updated_by",
    "active",
    "source_system",
    "source_id",
    "source_synced_at",
];

fn udt_matches(have: &str, want: &str) -> bool {
    have == want
        || (want == "int8" && have == "int8")
        || (want == "timestamptz" && have == "timestamptz")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ObjectModel;

    fn inbound_models() -> Vec<ObjectModel> {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../modules/inbound/model");
        let mut out = Vec::new();
        for name in ["supplier.toml", "delivery.toml", "shortage.toml"] {
            let t = std::fs::read_to_string(dir.join(name)).expect("toml");
            out.push(toml::from_str(&t).expect("parse"));
        }
        out
    }

    #[test]
    fn inbound_create_matches_golden() {
        let mut sql = String::from("CREATE EXTENSION IF NOT EXISTS pg_trgm;\n\n");
        for m in inbound_models() {
            sql.push_str(&create_table_sql("inbound", &m).expect("sql"));
            sql.push('\n');
        }
        let golden = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden/inbound_make_migration.sql");
        if !golden.exists() {
            std::fs::create_dir_all(golden.parent().unwrap()).ok();
            std::fs::write(&golden, &sql).expect("write golden");
        }
        let expected = std::fs::read_to_string(&golden).expect("read");
        assert_eq!(sql, expected);
        assert!(sql.contains("CREATE INDEX ON m_inbound_supplier (tenant_id, name);"));
        assert!(sql.contains("CREATE INDEX ON m_inbound_supplier (tenant_id, email);"));
        assert!(sql.contains("CREATE INDEX ON m_inbound_shortage (tenant_id, sku);"));
    }

    #[test]
    fn add_field_is_add_column_only() {
        let models = inbound_models();
        let mut cat = BTreeMap::new();
        for m in &models {
            let t = table_name("inbound", &m.object);
            let mut cols: Vec<CatalogColumn> = SYSTEM
                .iter()
                .map(|n| CatalogColumn {
                    name: (*n).into(),
                    udt: "text".into(),
                })
                .collect();
            for f in &m.field {
                cols.push(CatalogColumn {
                    name: f.name.clone(),
                    udt: crate::types::postgres_udt(f.ty).into(),
                });
            }
            cat.insert(t, cols);
        }
        let mut extra = models.clone();
        extra[0].field.push(FieldDef {
            name: "notes".into(),
            ty: FieldType::Text,
            label: String::new(),
            description: String::new(),
            required: false,
            unique: false,
            default: None,
            max_length: None,
            values: None,
            ref_target: None,
            searchable: false,
            sensitive: false,
            readonly: false,
            sequence: None,
            portal_visible: false,
        });
        let plan = plan("inbound", &extra, &cat).expect("plan");
        assert!(plan.sql.contains("ADD COLUMN notes text"), "{}", plan.sql);
        assert!(!plan.sql.contains("CREATE TABLE"), "{}", plan.sql);
        assert!(plan.warnings.is_empty());
    }

    #[test]
    fn remove_field_warns_no_drop_sql() {
        let models = inbound_models();
        let mut cat = BTreeMap::new();
        for m in &models {
            let t = table_name("inbound", &m.object);
            let mut cols: Vec<_> = SYSTEM
                .iter()
                .map(|n| CatalogColumn {
                    name: (*n).into(),
                    udt: "text".into(),
                })
                .collect();
            for f in &m.field {
                cols.push(CatalogColumn {
                    name: f.name.clone(),
                    udt: crate::types::postgres_udt(f.ty).into(),
                });
            }
            cols.push(CatalogColumn {
                name: "gone".into(),
                udt: "text".into(),
            });
            cat.insert(t, cols);
        }
        let plan = plan("inbound", &models, &cat).expect("plan");
        assert!(!plan.sql.to_ascii_uppercase().contains("DROP COLUMN"));
        assert!(plan.warnings.iter().any(|w| w.contains("gone")));
    }

    #[test]
    fn matching_catalog_is_empty() {
        let models = inbound_models();
        let mut cat = BTreeMap::new();
        for m in &models {
            let t = table_name("inbound", &m.object);
            let mut cols: Vec<_> = SYSTEM
                .iter()
                .map(|n| CatalogColumn {
                    name: (*n).into(),
                    udt: "text".into(),
                })
                .collect();
            for f in &m.field {
                cols.push(CatalogColumn {
                    name: f.name.clone(),
                    udt: crate::types::postgres_udt(f.ty).into(),
                });
            }
            cat.insert(t, cols);
        }
        let plan = plan("inbound", &models, &cat).expect("plan");
        assert!(plan.sql.trim().is_empty(), "{}", plan.sql);
    }
}
