//! `PolicySet`, `can`, `row_filter`.

use std::collections::{HashMap, HashSet};

use orbiteus_core::Principal;
use orbiteus_modules::ModuleRegistry;

use crate::error::RbacError;
use crate::filter::{Filter, RowFilter, and_sql, compile_clause, eval_and, or_sql};
use crate::op::{Op, OpSet, Scope};

/// Compiled grants and rules (immutable after boot).
#[derive(Debug, Clone, Default)]
pub struct PolicySet {
    grants: HashMap<(String, String), OpSet>,
    rules: HashMap<(String, String, Op), Vec<Vec<Filter>>>,
    /// Known role codes including `kernel.admin`.
    pub roles: HashSet<String>,
    /// `code` → title for `/admin/roles`.
    pub role_titles: HashMap<String, String>,
}

impl PolicySet {
    /// Kernel-only (tests without modules).
    pub fn kernel_only() -> Self {
        let mut s = Self::default();
        s.roles.insert("kernel.admin".into());
        s.role_titles
            .insert("kernel.admin".into(), "Administrator".into());
        s.roles.insert("kernel.agent.share".into());
        s.role_titles
            .insert("kernel.agent.share".into(), "Share team agents".into());
        s
    }

    /// Compile access.toml from the registry + built-in `kernel.admin`.
    pub fn from_registry(reg: &ModuleRegistry) -> Result<Self, RbacError> {
        let mut s = Self::kernel_only();
        let mut objects = Vec::new();
        for m in reg.modules.values() {
            for model in &m.models {
                objects.push(format!("{}.{}", m.name, model.object));
            }
            for r in &m.access.role {
                s.roles.insert(r.code.clone());
                s.role_titles.insert(r.code.clone(), r.title.clone());
            }
            for g in &m.access.grant {
                let e = s
                    .grants
                    .entry((g.role.clone(), g.object.clone()))
                    .or_default();
                for op in &g.ops {
                    if let Some(op) = Op::parse(op) {
                        e.insert(op);
                    }
                }
            }
            for rule in &m.access.rule {
                let mut compiled = Vec::new();
                for c in &rule.filter {
                    compiled.push(compile_clause(&c.field, &c.op, c.value.as_ref())?);
                }
                for op in &rule.ops {
                    let Some(op) = Op::parse(op) else {
                        continue;
                    };
                    s.rules
                        .entry((rule.role.clone(), rule.object.clone(), op))
                        .or_default()
                        .push(compiled.clone());
                }
            }
        }
        for obj in &objects {
            let e = s
                .grants
                .entry(("kernel.admin".into(), obj.clone()))
                .or_default();
            for op in Op::all() {
                e.insert(op);
            }
        }
        Ok(s)
    }

    /// Chapter 21 `can`.
    pub fn can(&self, principal: &Principal, roles: &[String], object: &str, op: Op) -> bool {
        if principal.is_superadmin {
            return true;
        }
        roles.iter().any(|r| {
            self.grants
                .get(&(r.clone(), object.to_string()))
                .is_some_and(|s| s.contains(op))
        })
    }

    /// Superadmin or `kernel.admin` role.
    /// Role × object × ops for `/admin/access`.
    pub fn grant_matrix(&self) -> Vec<(String, String, Vec<&'static str>)> {
        let mut rows: Vec<_> = self
            .grants
            .iter()
            .map(|((role, object), ops)| {
                let names: Vec<&'static str> = Op::all()
                    .into_iter()
                    .filter(|o| ops.contains(*o))
                    .map(Op::as_str)
                    .collect();
                (role.clone(), object.clone(), names)
            })
            .collect();
        rows.sort();
        rows
    }

    /// Compiled row-filter rules for `/admin/rules`.
    pub fn rule_summaries(&self) -> Vec<(String, String, &'static str)> {
        let mut rows: Vec<_> = self
            .rules
            .keys()
            .map(|(role, object, op)| (role.clone(), object.clone(), op.as_str()))
            .collect();
        rows.sort();
        rows
    }

    pub fn is_kernel_admin(&self, principal: &Principal, roles: &[String]) -> bool {
        principal.is_superadmin || roles.iter().any(|r| r == "kernel.admin")
    }

    /// Superadmin, `kernel.admin`, or `kernel.agent.share`.
    pub fn can_share_agents(&self, principal: &Principal, roles: &[String]) -> bool {
        self.is_kernel_admin(principal, roles) || roles.iter().any(|r| r == "kernel.agent.share")
    }

    /// Structured scope for SQL builders.
    pub fn scope(&self, principal: &Principal, roles: &[String], object: &str, op: Op) -> Scope {
        if principal.is_superadmin {
            return Scope::Unrestricted;
        }
        let allowed: Vec<&String> = roles
            .iter()
            .filter(|r| {
                self.grants
                    .get(&((*r).clone(), object.to_string()))
                    .is_some_and(|s| s.contains(op))
            })
            .collect();
        if allowed.is_empty() {
            return Scope::Deny;
        }
        let mut branches: Vec<Vec<Filter>> = Vec::new();
        for r in allowed {
            let rs = self
                .rules
                .get(&(r.clone(), object.to_string(), op))
                .cloned()
                .unwrap_or_default();
            if rs.is_empty() {
                return Scope::Unrestricted;
            }
            branches.extend(rs);
        }
        Scope::Restricted(branches)
    }

    /// Chapter 21 `row_filter`.
    pub fn row_filter(
        &self,
        principal: &Principal,
        roles: &[String],
        object: &str,
        op: Op,
    ) -> RowFilter {
        match self.scope(principal, roles, object, op) {
            Scope::Unrestricted => RowFilter::Unrestricted,
            Scope::Deny => RowFilter::Deny,
            Scope::Restricted(branches) => RowFilter::Sql(or_sql(
                branches
                    .into_iter()
                    .map(|f| and_sql(&f, principal, roles))
                    .collect(),
            )),
        }
    }

    /// Create/update payload must stay in scope.
    pub fn payload_allowed(
        &self,
        principal: &Principal,
        roles: &[String],
        object: &str,
        op: Op,
        row: &serde_json::Map<String, serde_json::Value>,
    ) -> bool {
        if principal.is_superadmin {
            return true;
        }
        if !self.can(principal, roles, object, op) {
            return false;
        }
        match self.row_filter(principal, roles, object, op) {
            RowFilter::Unrestricted => true,
            RowFilter::Deny => false,
            RowFilter::Sql(_) => {
                let allowed: Vec<&String> = roles
                    .iter()
                    .filter(|r| {
                        self.grants
                            .get(&((*r).clone(), object.to_string()))
                            .is_some_and(|s| s.contains(op))
                    })
                    .collect();
                for r in allowed {
                    let rs = self
                        .rules
                        .get(&(r.clone(), object.to_string(), op))
                        .cloned()
                        .unwrap_or_default();
                    if rs.is_empty() {
                        return true;
                    }
                    if rs.iter().any(|f| eval_and(f, row, principal, roles)) {
                        return true;
                    }
                }
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::compile_clause;
    use orbiteus_core::new_id;
    use orbiteus_core::{Actor, AuthMethod, Principal};
    use serde_json::json;
    use uuid::Uuid;

    fn principal(user: Uuid, tenant: Uuid, superadmin: bool) -> Principal {
        Principal {
            user_id: user,
            tenant_id: tenant,
            actor: Actor::User,
            auth: AuthMethod::Cookie,
            is_superadmin: superadmin,
            request_id: "t".into(),
        }
    }

    fn set_own_rule() -> PolicySet {
        let mut s = PolicySet::kernel_only();
        s.roles.insert("clerk".into());
        s.roles.insert("mgr".into());
        let mut ops = OpSet::empty();
        ops.insert(Op::Read);
        ops.insert(Op::Update);
        s.grants.insert(("clerk".into(), "stock.item".into()), ops);
        s.grants.insert(("mgr".into(), "stock.item".into()), ops);
        let f = compile_clause("created_by", "eq", Some(&json!("$user_id"))).expect("f");
        s.rules.insert(
            ("clerk".into(), "stock.item".into(), Op::Read),
            vec![vec![f.clone()]],
        );
        s.rules.insert(
            ("clerk".into(), "stock.item".into(), Op::Update),
            vec![vec![f]],
        );
        s
    }

    #[test]
    fn grant_no_rule_is_unrestricted() {
        let mut s = PolicySet::kernel_only();
        s.roles.insert("clerk".into());
        let mut ops = OpSet::empty();
        ops.insert(Op::Read);
        s.grants.insert(("clerk".into(), "stock.item".into()), ops);
        let p = principal(new_id(), new_id(), false);
        let roles = vec!["clerk".into()];
        assert!(s.can(&p, &roles, "stock.item", Op::Read));
        assert!(matches!(
            s.row_filter(&p, &roles, "stock.item", Op::Read),
            RowFilter::Unrestricted
        ));
    }

    #[test]
    fn own_rows_rule() {
        let s = set_own_rule();
        let uid = new_id();
        let p = principal(uid, new_id(), false);
        let roles = vec!["clerk".into()];
        match s.row_filter(&p, &roles, "stock.item", Op::Read) {
            RowFilter::Sql(frag) => {
                assert!(frag.sql.contains("created_by"));
                assert!(matches!(frag.binds.first(), Some(crate::SqlValue::Uuid(u)) if *u == uid));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn unrestricted_role_wins() {
        let s = set_own_rule();
        let p = principal(new_id(), new_id(), false);
        let roles = vec!["clerk".into(), "mgr".into()];
        assert!(matches!(
            s.row_filter(&p, &roles, "stock.item", Op::Read),
            RowFilter::Unrestricted
        ));
    }

    #[test]
    fn two_rules_union() {
        let mut s = set_own_rule();
        let f2 = compile_clause("status", "eq", Some(&json!("open"))).expect("f2");
        s.rules.insert(
            ("mgr".into(), "stock.item".into(), Op::Read),
            vec![vec![f2]],
        );
        let p = principal(new_id(), new_id(), false);
        let roles = vec!["clerk".into(), "mgr".into()];
        match s.row_filter(&p, &roles, "stock.item", Op::Read) {
            RowFilter::Sql(frag) => {
                assert!(frag.sql.contains(" OR "));
                assert!(frag.sql.contains("created_by"));
                assert!(frag.sql.contains("status"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn update_escape_scope_denied() {
        let s = set_own_rule();
        let uid = new_id();
        let other = new_id();
        let p = principal(uid, new_id(), false);
        let roles = vec!["clerk".into()];
        let mut row = serde_json::Map::new();
        row.insert("created_by".into(), json!(other.to_string()));
        assert!(!s.payload_allowed(&p, &roles, "stock.item", Op::Update, &row));
        row.insert("created_by".into(), json!(uid.to_string()));
        assert!(s.payload_allowed(&p, &roles, "stock.item", Op::Update, &row));
    }

    #[test]
    fn no_role_deny() {
        let s = PolicySet::kernel_only();
        let p = principal(new_id(), new_id(), false);
        assert!(!s.can(&p, &[], "stock.item", Op::Read));
        assert!(matches!(
            s.row_filter(&p, &[], "stock.item", Op::Read),
            RowFilter::Deny
        ));
    }
}
