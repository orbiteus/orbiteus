//! Topological module registry.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::error::ModuleError;
use crate::parse::{ParsedModule, parse_modules_dir};
use crate::types::ObjectModel;
use crate::validate::{self, LoadedModule};

/// Parsed modules in dependency order.
#[derive(Debug, Clone, Default)]
pub struct ModuleRegistry {
    /// Ordered names (deps first, ties by name).
    pub order: Vec<String>,
    /// By name.
    pub modules: BTreeMap<String, LoadedModule>,
}

impl ModuleRegistry {
    /// Load `root` (missing dir ⇒ empty). `enabled` = None means all.
    pub fn load(root: &Path, enabled: Option<&[String]>) -> Result<Self, ModuleError> {
        let parsed = parse_modules_dir(root)?;
        let mut by_name: HashMap<String, ParsedModule> = HashMap::new();
        for p in parsed {
            if p.manifest.name != p.dir_name {
                return Err(ModuleError::NameMismatch {
                    name: p.manifest.name,
                    dir: p.dir_name,
                });
            }
            by_name.insert(p.manifest.name.clone(), p);
        }
        if let Some(list) = enabled {
            for name in list {
                if !by_name.contains_key(name) {
                    return Err(ModuleError::Enabled {
                        message: format!("enabled module `{name}` not found under {root:?}"),
                    });
                }
            }
            let allow: HashSet<&str> = list.iter().map(String::as_str).collect();
            by_name.retain(|k, _| allow.contains(k.as_str()));
            for (name, p) in &by_name {
                for dep in &p.manifest.depends_on {
                    if !allow.contains(dep.as_str()) {
                        return Err(ModuleError::Enabled {
                            message: format!(
                                "module `{name}` depends on `{dep}` which is not enabled"
                            ),
                        });
                    }
                }
            }
        }
        let names: Vec<String> = by_name.keys().cloned().collect();
        for p in by_name.values() {
            for dep in &p.manifest.depends_on {
                if !by_name.contains_key(dep) {
                    return Err(ModuleError::MissingDep {
                        module: p.manifest.name.clone(),
                        dep: dep.clone(),
                    });
                }
            }
        }
        let order = topo_sort(&by_name)?;
        let mut loaded = BTreeMap::new();
        for name in &order {
            let p = by_name.remove(name).ok_or_else(|| ModuleError::Enabled {
                message: format!("internal: missing module `{name}` after topo sort"),
            })?;
            let lm = validate::validate_module(&p, &names)?;
            loaded.insert(name.clone(), lm);
        }
        validate::validate_cross_module(&loaded)?;
        Ok(Self {
            order,
            modules: loaded,
        })
    }

    /// Lookup action by `module.snake` id.
    pub fn action(&self, id: &str) -> Option<&crate::types::ActionDef> {
        self.modules
            .values()
            .flat_map(|m| m.actions.action.iter())
            .find(|a| a.id == id)
    }

    /// Lookup `module` / `object`.
    pub fn object(&self, module: &str, object: &str) -> Option<(&LoadedModule, &ObjectModel)> {
        let m = self.modules.get(module)?;
        let model = m.models.iter().find(|o| o.object == object)?;
        Some((m, model))
    }

    /// `(module name, migrations dir)` in topo order.
    pub fn migration_dirs(&self) -> Vec<(String, PathBuf)> {
        self.order
            .iter()
            .filter_map(|n| {
                let m = self.modules.get(n)?;
                m.migrations_dir.as_ref().map(|d| (n.clone(), d.clone()))
            })
            .collect()
    }
}

fn topo_sort(by_name: &HashMap<String, ParsedModule>) -> Result<Vec<String>, ModuleError> {
    let mut indeg: BTreeMap<String, usize> = BTreeMap::new();
    let mut rev: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in by_name.keys() {
        indeg.insert(name.clone(), 0);
        rev.insert(name.clone(), Vec::new());
    }
    for (name, p) in by_name {
        for dep in &p.manifest.depends_on {
            if let Some(d) = indeg.get_mut(name) {
                *d += 1;
            }
            if let Some(r) = rev.get_mut(dep) {
                r.push(name.clone());
            }
        }
    }
    let mut ready: BTreeSet<String> = indeg
        .iter()
        .filter(|(_, d)| **d == 0)
        .map(|(n, _)| n.clone())
        .collect();
    let mut out = Vec::new();
    while let Some(n) = ready.iter().next().cloned() {
        ready.remove(&n);
        out.push(n.clone());
        for m in rev.get(&n).cloned().unwrap_or_default() {
            if let Some(d) = indeg.get_mut(&m) {
                *d -= 1;
                if *d == 0 {
                    ready.insert(m);
                }
            }
        }
    }
    if out.len() != by_name.len() {
        let mut left: Vec<_> = by_name
            .keys()
            .filter(|k| !out.contains(k))
            .cloned()
            .collect();
        left.sort();
        return Err(ModuleError::Cycle {
            modules: left.join(", "),
        });
    }
    Ok(out)
}
