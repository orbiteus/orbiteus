//! Read module directories from disk.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::ModuleError;
use crate::types::{AccessFile, ActionsFile, ConnectorMapping, ModuleManifest, ObjectModel};

/// One module folder after TOML parse (not yet graph-validated).
#[derive(Debug, Clone)]
pub struct ParsedModule {
    /// Directory basename.
    pub dir_name: String,
    /// Absolute module root.
    pub root: PathBuf,
    /// Manifest.
    pub manifest: ModuleManifest,
    /// Models keyed by object id.
    pub models: Vec<ObjectModel>,
    /// Access file (empty if missing).
    pub access: AccessFile,
    /// Actions (empty if missing).
    pub actions: ActionsFile,
    /// Connector mappings.
    pub connectors: Vec<(PathBuf, ConnectorMapping)>,
    /// `migrations/` if present.
    pub migrations_dir: Option<PathBuf>,
}

/// Parse every subdirectory of `root` that contains `module.toml`.
pub fn parse_modules_dir(root: &Path) -> Result<Vec<ParsedModule>, ModuleError> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    let rd = fs::read_dir(root).map_err(|e| ModuleError::io(root, e))?;
    for ent in rd {
        let ent = ent.map_err(|e| ModuleError::io(root, e))?;
        let path = ent.path();
        if !path.is_dir() {
            continue;
        }
        let name = ent.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if path.join("module.toml").is_file() {
            names.push(name);
        }
    }
    names.sort();
    let mut out = Vec::new();
    for name in names {
        out.push(parse_one(&root.join(&name), &name)?);
    }
    Ok(out)
}

fn parse_one(dir: &Path, dir_name: &str) -> Result<ParsedModule, ModuleError> {
    let manifest: ModuleManifest = read_toml(&dir.join("module.toml"))?;
    let mut models = Vec::new();
    let model_dir = dir.join("model");
    if model_dir.is_dir() {
        let mut files = Vec::new();
        let rd = fs::read_dir(&model_dir).map_err(|e| ModuleError::io(&model_dir, e))?;
        for ent in rd {
            let ent = ent.map_err(|e| ModuleError::io(&model_dir, e))?;
            let path = ent.path();
            if path.extension().and_then(|e| e.to_str()) != Some("toml") {
                continue;
            }
            files.push(path);
        }
        files.sort();
        for path in files {
            let model: ObjectModel = read_toml(&path)?;
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            if stem != model.object {
                return Err(ModuleError::ObjectFileMismatch {
                    path: path.display().to_string(),
                    object: model.object,
                });
            }
            models.push(model);
        }
    }
    let access = if dir.join("security/access.toml").is_file() {
        read_toml(&dir.join("security/access.toml"))?
    } else {
        AccessFile {
            role: Vec::new(),
            grant: Vec::new(),
            rule: Vec::new(),
        }
    };
    let actions = if dir.join("actions.toml").is_file() {
        read_toml(&dir.join("actions.toml"))?
    } else {
        ActionsFile {
            action: Vec::new(),
            schedule: Vec::new(),
        }
    };
    let mut connectors = Vec::new();
    let conn_dir = dir.join("connectors");
    if conn_dir.is_dir() {
        let mut files = Vec::new();
        let rd = fs::read_dir(&conn_dir).map_err(|e| ModuleError::io(&conn_dir, e))?;
        for ent in rd {
            let ent = ent.map_err(|e| ModuleError::io(&conn_dir, e))?;
            let path = ent.path();
            if path.extension().and_then(|e| e.to_str()) == Some("toml") {
                files.push(path);
            }
        }
        files.sort();
        for path in files {
            let mapping: ConnectorMapping = read_toml(&path)?;
            connectors.push((path, mapping));
        }
    }
    let mig = dir.join("migrations");
    Ok(ParsedModule {
        dir_name: dir_name.to_string(),
        root: dir.to_path_buf(),
        manifest,
        models,
        access,
        actions,
        connectors,
        migrations_dir: mig.is_dir().then_some(mig),
    })
}

fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, ModuleError> {
    let raw = fs::read_to_string(path).map_err(|e| ModuleError::io(path, e))?;
    toml::from_str(&raw).map_err(|e| ModuleError::Parse {
        path: path.display().to_string(),
        message: e.to_string(),
    })
}

#[cfg(test)]
mod needs_llm_parse {
    use super::*;
    use crate::types::ActionsFile;

    #[test]
    fn fixture_ping_sets_needs_llm() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/valid/okmod/actions.toml");
        let file: ActionsFile = read_toml(&path).expect("toml");
        let ping = file
            .action
            .iter()
            .find(|a| a.id == "okmod.ping")
            .expect("ping");
        assert!(ping.needs_llm);
        let list = file
            .action
            .iter()
            .find(|a| a.id == "okmod.list_items")
            .expect("list");
        assert!(!list.needs_llm);
    }
}
