//! Validations 1–2 and 4–6 from chapter 18 (schema/tables are 3, in orbiteusd).

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use crate::error::ModuleError;
use crate::parse::ParsedModule;
use crate::types::{
    AccessFile, ActionDef, ActionsFile, ConnectorMapping, FieldDef, FieldType, ObjectModel,
};

/// Implicit object columns (chapter 17).
const SYSTEM_FIELDS: &[&str] = &[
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

const OPS: &[&str] = &["read", "create", "update", "delete"];

const FILTER_OPS: &[&str] = &[
    "eq", "ne", "gt", "gte", "lt", "lte", "in", "contains", "is_null", "overlaps",
];

const VALUE_VARS: &[&str] = &["$user_id", "$tenant_id", "$now", "$user_roles"];

const BUILTINS: &[&str] = &[
    "search",
    "get",
    "create",
    "update",
    "connector_call",
    "mail_send",
];

/// Module after intra-file checks.
#[derive(Debug, Clone)]
pub struct LoadedModule {
    /// Manifest name.
    pub name: String,
    /// Root path.
    pub root: PathBuf,
    /// Semver string.
    pub version: String,
    /// Depends on.
    pub depends_on: Vec<String>,
    /// Models.
    pub models: Vec<ObjectModel>,
    /// Access.
    pub access: AccessFile,
    /// Actions.
    pub actions: ActionsFile,
    /// Connector files.
    pub connectors: Vec<(PathBuf, ConnectorMapping)>,
    /// Migrations dir.
    pub migrations_dir: Option<PathBuf>,
}

/// Validate one module against the set of module names (not yet other models).
pub fn validate_module(
    parsed: &ParsedModule,
    all_module_names: &[String],
) -> Result<LoadedModule, ModuleError> {
    let m = &parsed.manifest.name;
    if !ident_ok(m) {
        return Err(ModuleError::NameMismatch {
            name: m.clone(),
            dir: parsed.dir_name.clone(),
        });
    }
    for model in &parsed.models {
        validate_model(m, model)?;
    }
    validate_access(m, &parsed.access, &parsed.models, all_module_names)?;
    validate_actions(m, &parsed.actions, &parsed.models)?;
    for (path, c) in &parsed.connectors {
        validate_connector(m, path, c, &parsed.models)?;
    }
    Ok(LoadedModule {
        name: m.clone(),
        root: parsed.root.clone(),
        version: parsed.manifest.version.clone(),
        depends_on: parsed.manifest.depends_on.clone(),
        models: parsed.models.clone(),
        access: parsed.access.clone(),
        actions: parsed.actions.clone(),
        connectors: parsed.connectors.clone(),
        migrations_dir: parsed.migrations_dir.clone(),
    })
}

/// Cross-module refs, grants, connector objects (needs full registry).
pub fn validate_cross_module(loaded: &BTreeMap<String, LoadedModule>) -> Result<(), ModuleError> {
    let mut objects: HashSet<String> = HashSet::new();
    objects.insert("kernel.user".into());
    for m in loaded.values() {
        for o in &m.models {
            objects.insert(format!("{}.{}", m.name, o.object));
        }
    }
    for m in loaded.values() {
        let allowed_mods: HashSet<&str> = m
            .depends_on
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(m.name.as_str()))
            .collect();
        for model in &m.models {
            for f in &model.field {
                if f.ty == FieldType::Ref {
                    let target = f.ref_target.as_deref().unwrap_or("");
                    if target == "kernel.user" {
                        continue;
                    }
                    if !objects.contains(target) {
                        return Err(ModuleError::FieldConstraint {
                            module: m.name.clone(),
                            object: model.object.clone(),
                            field: f.name.clone(),
                            message: format!("unknown ref `{target}`"),
                        });
                    }
                    let Some((tm, _)) = target.split_once('.') else {
                        return Err(ModuleError::FieldConstraint {
                            module: m.name.clone(),
                            object: model.object.clone(),
                            field: f.name.clone(),
                            message: format!("ref `{target}` must be module.object"),
                        });
                    };
                    if tm != m.name && !allowed_mods.contains(tm) {
                        return Err(ModuleError::FieldConstraint {
                            module: m.name.clone(),
                            object: model.object.clone(),
                            field: f.name.clone(),
                            message: format!("ref `{target}` requires `{tm}` in depends_on"),
                        });
                    }
                }
            }
        }
        for g in &m.access.grant {
            check_object_ref(m, &g.object, &objects, &allowed_mods, "grant")?;
        }
        for r in &m.access.rule {
            check_object_ref(m, &r.object, &objects, &allowed_mods, "rule")?;
        }
        for a in &m.actions.action {
            if let Some(obj) = &a.object {
                check_object_ref(m, obj, &objects, &allowed_mods, "action.object")?;
            }
            for req in &a.requires {
                let (obj, op) = split_perm(req).ok_or_else(|| ModuleError::Action {
                    module: m.name.clone(),
                    message: format!("invalid permission `{req}`"),
                })?;
                if !OPS.contains(&op) {
                    return Err(ModuleError::Action {
                        module: m.name.clone(),
                        message: format!("unknown op `{op}` in `{req}`"),
                    });
                }
                if !objects.contains(obj) && obj != "kernel.user" {
                    return Err(ModuleError::Action {
                        module: m.name.clone(),
                        message: format!("requires `{req}` references unknown object"),
                    });
                }
            }
        }
    }
    Ok(())
}

fn check_object_ref(
    m: &LoadedModule,
    object: &str,
    objects: &HashSet<String>,
    allowed_mods: &HashSet<&str>,
    kind: &str,
) -> Result<(), ModuleError> {
    if object == "kernel.user" {
        return Ok(());
    }
    if !objects.contains(object) {
        return Err(ModuleError::Access {
            module: m.name.clone(),
            message: format!("{kind} unknown object `{object}`"),
        });
    }
    if let Some((tm, _)) = object.split_once('.')
        && tm != m.name
        && tm != "kernel"
        && !allowed_mods.contains(tm)
    {
        return Err(ModuleError::Access {
            module: m.name.clone(),
            message: format!("{kind} object `{object}` requires `{tm}` in depends_on"),
        });
    }
    Ok(())
}

fn validate_model(module: &str, model: &ObjectModel) -> Result<(), ModuleError> {
    if !ident_ok(&model.object) {
        return Err(ModuleError::InvalidFieldName {
            module: module.into(),
            object: model.object.clone(),
            field: model.object.clone(),
        });
    }
    let mut names = HashSet::new();
    for f in &model.field {
        if !ident_ok(&f.name) || SYSTEM_FIELDS.contains(&f.name.as_str()) {
            return Err(ModuleError::InvalidFieldName {
                module: module.into(),
                object: model.object.clone(),
                field: f.name.clone(),
            });
        }
        if !names.insert(f.name.clone()) {
            return Err(ModuleError::InvalidFieldName {
                module: module.into(),
                object: model.object.clone(),
                field: f.name.clone(),
            });
        }
        field_keys(module, &model.object, f)?;
    }
    let field_names: HashSet<&str> = model.field.iter().map(|f| f.name.as_str()).collect();
    if !field_names.contains(model.title_field.as_str())
        && !SYSTEM_FIELDS.contains(&model.title_field.as_str())
    {
        return Err(ModuleError::FieldConstraint {
            module: module.into(),
            object: model.object.clone(),
            field: model.title_field.clone(),
            message: "title_field is not a declared field".into(),
        });
    }
    let sort = model
        .default_sort
        .strip_prefix('-')
        .unwrap_or(&model.default_sort);
    if !field_names.contains(sort) && !SYSTEM_FIELDS.contains(&sort) {
        return Err(ModuleError::FieldConstraint {
            module: module.into(),
            object: model.object.clone(),
            field: sort.into(),
            message: "default_sort is not a declared field".into(),
        });
    }
    for f in &model.embed_fields {
        if !field_names.contains(f.as_str()) {
            return Err(ModuleError::FieldConstraint {
                module: module.into(),
                object: model.object.clone(),
                field: f.clone(),
                message: "embed_fields entry is not a declared field".into(),
            });
        }
    }
    Ok(())
}

fn field_keys(module: &str, object: &str, f: &FieldDef) -> Result<(), ModuleError> {
    let err = |message: String| ModuleError::FieldConstraint {
        module: module.into(),
        object: object.into(),
        field: f.name.clone(),
        message,
    };
    match f.ty {
        FieldType::String => {
            if f.values.is_some() || f.ref_target.is_some() {
                return Err(err("values/ref only on enum/ref".into()));
            }
        }
        FieldType::Text => {
            if f.max_length.is_some() {
                return Err(err("max_length is string only".into()));
            }
            if f.sequence.is_some() {
                return Err(err("sequence is string only".into()));
            }
        }
        FieldType::Enum => {
            if f.values.as_ref().is_none_or(|v| v.is_empty()) {
                return Err(err("enum requires values".into()));
            }
        }
        FieldType::Ref => {
            if f.ref_target.as_ref().is_none_or(|s| s.is_empty()) {
                return Err(err("ref requires ref = \"module.object\"".into()));
            }
        }
        FieldType::Int
        | FieldType::Decimal
        | FieldType::Bool
        | FieldType::Date
        | FieldType::Datetime
        | FieldType::Uuid
        | FieldType::Json => {
            if f.max_length.is_some() || f.values.is_some() || f.ref_target.is_some() {
                return Err(err("type-specific keys do not apply".into()));
            }
            if f.searchable {
                return Err(err("searchable is string/text only".into()));
            }
        }
    }
    if f.searchable && !matches!(f.ty, FieldType::String | FieldType::Text) {
        return Err(err("searchable is string/text only".into()));
    }
    if f.sequence.is_some() && f.ty != FieldType::String {
        return Err(err("sequence is string only".into()));
    }
    Ok(())
}

fn validate_access(
    module: &str,
    access: &AccessFile,
    models: &[ObjectModel],
    _all_modules: &[String],
) -> Result<(), ModuleError> {
    let mut roles = HashSet::new();
    for r in &access.role {
        if !r.code.starts_with(&format!("{module}.")) {
            return Err(ModuleError::Access {
                module: module.into(),
                message: format!("role `{code}` prefix must be `{module}.`", code = r.code),
            });
        }
        if !roles.insert(r.code.clone()) {
            return Err(ModuleError::Access {
                module: module.into(),
                message: format!("duplicate role `{}`", r.code),
            });
        }
    }
    let local: HashSet<String> = models
        .iter()
        .map(|o| format!("{module}.{}", o.object))
        .collect();
    for g in &access.grant {
        if !roles.contains(&g.role) {
            return Err(ModuleError::Access {
                module: module.into(),
                message: format!("grant role `{}` is unknown", g.role),
            });
        }
        for op in &g.ops {
            if !OPS.contains(&op.as_str()) {
                return Err(ModuleError::Access {
                    module: module.into(),
                    message: format!("invalid op `{op}`"),
                });
            }
        }
        if g.object.starts_with(&format!("{module}.")) && !local.contains(&g.object) {
            return Err(ModuleError::Access {
                module: module.into(),
                message: format!("grant unknown object `{}`", g.object),
            });
        }
    }
    for rule in &access.rule {
        if !roles.contains(&rule.role) {
            return Err(ModuleError::Access {
                module: module.into(),
                message: format!("rule role `{}` is unknown", rule.role),
            });
        }
        for op in &rule.ops {
            if !OPS.contains(&op.as_str()) {
                return Err(ModuleError::Access {
                    module: module.into(),
                    message: format!("invalid op `{op}`"),
                });
            }
        }
        for c in &rule.filter {
            if !FILTER_OPS.contains(&c.op.as_str()) {
                return Err(ModuleError::Access {
                    module: module.into(),
                    message: format!("unknown filter op `{}`", c.op),
                });
            }
            if let Some(serde_json::Value::String(s)) = &c.value
                && s.starts_with('$')
                && !VALUE_VARS.contains(&s.as_str())
            {
                return Err(ModuleError::Access {
                    module: module.into(),
                    message: format!("unknown filter variable `{s}`"),
                });
            }
        }
    }
    Ok(())
}

fn validate_actions(
    module: &str,
    actions: &ActionsFile,
    models: &[ObjectModel],
) -> Result<(), ModuleError> {
    let local: HashSet<String> = models
        .iter()
        .map(|o| format!("{module}.{}", o.object))
        .collect();
    let mut ids = HashSet::new();
    for a in &actions.action {
        if !ids.insert(a.id.clone()) {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("duplicate action id `{}`", a.id),
            });
        }
        let prefix = format!("{module}.");
        if !a.id.starts_with(&prefix) || a.id.len() <= prefix.len() {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("action id `{}` prefix must equal module name", a.id),
            });
        }
        if a.runtime != "rust" {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("runtime `{}` is not allowed (rust only)", a.runtime),
            });
        }
        if a.requires.is_empty() {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("action `{}` requires must not be empty", a.id),
            });
        }
        validate_handler(module, a)?;
        if let Some(obj) = &a.object
            && obj.starts_with(&prefix)
            && !local.contains(obj)
        {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("action `{}` unknown object `{obj}`", a.id),
            });
        }
        compile_schema(module, &a.id, "input_schema", &a.input_schema)?;
        if let Some(out) = &a.output_schema {
            compile_schema(module, &a.id, "output_schema", out)?;
        }
    }
    for s in &actions.schedule {
        let Some(sid) = s.get("id").and_then(|v| v.as_str()) else {
            return Err(ModuleError::Action {
                module: module.into(),
                message: "schedule missing id".into(),
            });
        };
        let Some(aid) = s.get("action").and_then(|v| v.as_str()) else {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("schedule `{sid}` missing action"),
            });
        };
        if !ids.contains(aid) {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("schedule `{sid}` unknown action `{aid}`"),
            });
        }
        let Some(cron) = s.get("cron").and_then(|v| v.as_str()) else {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("schedule `{sid}` missing cron"),
            });
        };
        if cron.split_whitespace().count() != 5 {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("schedule `{sid}` cron must have 5 fields"),
            });
        }
    }
    Ok(())
}

fn validate_handler(module: &str, a: &ActionDef) -> Result<(), ModuleError> {
    if let Some(name) = a.handler.strip_prefix("builtin:") {
        if !BUILTINS.contains(&name) {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("unknown builtin handler `{}`", a.handler),
            });
        }
        if matches!(name, "search" | "get" | "create" | "update") && a.object.is_none() {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("action `{}` builtin CRUD requires object", a.id),
            });
        }
        if name == "mail_send" {
            let params_to = a.params.get("to").is_some_and(|v| !v.is_null());
            let input_to = a
                .input_schema
                .get("required")
                .and_then(|v| v.as_array())
                .is_some_and(|arr| arr.iter().any(|x| x.as_str() == Some("to")));
            if !params_to && !input_to {
                return Err(ModuleError::Action {
                    module: module.into(),
                    message: format!(
                        "action `{}` mail_send needs params.to or input_schema required `to`",
                        a.id
                    ),
                });
            }
        }
        return Ok(());
    }
    if let Some(path) = a.handler.strip_prefix("module:") {
        let expect = format!("{module}.");
        if !path.starts_with(&expect) {
            return Err(ModuleError::Action {
                module: module.into(),
                message: format!("module handler `{}` must start with `{expect}`", a.handler),
            });
        }
        return Ok(());
    }
    Err(ModuleError::Action {
        module: module.into(),
        message: format!("handler `{}` must be builtin: or module:", a.handler),
    })
}

fn compile_schema(
    module: &str,
    id: &str,
    which: &str,
    schema: &serde_json::Value,
) -> Result<(), ModuleError> {
    jsonschema::validator_for(schema).map_err(|e| ModuleError::Action {
        module: module.into(),
        message: format!("action `{id}` {which} is not a valid JSON Schema: {e}"),
    })?;
    Ok(())
}

fn validate_connector(
    module: &str,
    path: &std::path::Path,
    c: &ConnectorMapping,
    models: &[ObjectModel],
) -> Result<(), ModuleError> {
    let local: HashSet<String> = models
        .iter()
        .map(|o| format!("{module}.{}", o.object))
        .collect();
    for s in &c.sync {
        if s.object.starts_with(&format!("{module}.")) && !local.contains(&s.object) {
            return Err(ModuleError::Connector {
                path: path.display().to_string(),
                message: format!("unknown object `{}`", s.object),
            });
        }
    }
    Ok(())
}

fn split_perm(req: &str) -> Option<(&str, &str)> {
    let (obj, op) = req.rsplit_once(':')?;
    Some((obj, op))
}

/// Safe SQL identifier.
pub fn ident_ok(s: &str) -> bool {
    let mut c = s.chars();
    match c.next() {
        Some(ch) if ch.is_ascii_lowercase() => {
            c.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
        }
        _ => false,
    }
}

/// SQL table name `m_<module>_<object>`.
pub fn table_name(module: &str, object: &str) -> String {
    format!("m_{module}_{object}")
}

/// System columns required on every object table.
pub fn system_columns() -> &'static [&'static str] {
    SYSTEM_FIELDS
}

#[cfg(test)]
mod ident_tests {
    use super::ident_ok;

    #[test]
    fn ident_rules() {
        assert!(ident_ok("delivery"));
        assert!(!ident_ok("Delivery"));
        assert!(!ident_ok("1foo"));
    }
}

#[cfg(test)]
mod mail_send_check {
    use super::validate_handler;
    use crate::types::ActionDef;
    use serde_json::json;
    use std::collections::HashMap;

    fn action(params: HashMap<String, serde_json::Value>, schema: serde_json::Value) -> ActionDef {
        ActionDef {
            id: "okmod.notify".into(),
            title: "n".into(),
            description: String::new(),
            runtime: "rust".into(),
            handler: "builtin:mail_send".into(),
            object: None,
            requires: vec!["okmod.item:read".into()],
            confirm: false,
            timeout_ms: None,
            input_schema: schema,
            output_schema: None,
            params,
            needs_llm: false,
        }
    }

    #[test]
    fn mail_send_needs_to() {
        let a = action(HashMap::new(), json!({"type": "object"}));
        let err = validate_handler("okmod", &a).unwrap_err();
        assert!(err.to_string().contains("mail_send"));
    }

    #[test]
    fn mail_send_input_to_ok() {
        let a = action(
            HashMap::new(),
            json!({"type": "object", "required": ["to"]}),
        );
        validate_handler("okmod", &a).expect("ok");
    }
}
