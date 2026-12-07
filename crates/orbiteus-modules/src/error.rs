//! Module load and check errors (precise messages for T08 fixtures).

use std::path::PathBuf;

/// Load / validation failure.
#[derive(Debug, thiserror::Error)]
pub enum ModuleError {
    /// Filesystem.
    #[error("{path}: {source}")]
    Io {
        /// Path.
        path: String,
        /// Cause.
        #[source]
        source: std::io::Error,
    },
    /// TOML / unknown key.
    #[error("{path}: {message}")]
    Parse {
        /// File.
        path: String,
        /// toml/serde message.
        message: String,
    },
    /// `module.toml` `name` ≠ directory.
    #[error("module name `{name}` does not equal directory `{dir}`")]
    NameMismatch {
        /// Declared name.
        name: String,
        /// Directory basename.
        dir: String,
    },
    /// `depends_on` names a missing module.
    #[error("unknown module `{dep}` in depends_on of `{module}`")]
    MissingDep {
        /// Module that declared the dep.
        module: String,
        /// Missing name.
        dep: String,
    },
    /// Graph cycle.
    #[error("dependency cycle involving `{modules}`")]
    Cycle {
        /// Involved names, sorted.
        modules: String,
    },
    /// `model/*.toml` stem ≠ `object`.
    #[error("{path}: file name must equal object `{object}`")]
    ObjectFileMismatch {
        /// Path.
        path: String,
        /// `object` key.
        object: String,
    },
    /// Illegal or reserved field name.
    #[error("{module}.{object}: invalid field name `{field}`")]
    InvalidFieldName {
        /// Module.
        module: String,
        /// Object.
        object: String,
        /// Field.
        field: String,
    },
    /// Type-specific key used wrongly.
    #[error("{module}.{object}.{field}: {message}")]
    FieldConstraint {
        /// Module.
        module: String,
        /// Object.
        object: String,
        /// Field.
        field: String,
        /// Why.
        message: String,
    },
    /// Grant/rule/action points at unknown object or role.
    #[error("{module}: {message}")]
    Access {
        /// Module.
        module: String,
        /// Why.
        message: String,
    },
    /// Action id / handler / schema / requires.
    #[error("{module}: {message}")]
    Action {
        /// Module.
        module: String,
        /// Why.
        message: String,
    },
    /// Connector mapping.
    #[error("{path}: {message}")]
    Connector {
        /// File.
        path: String,
        /// Why.
        message: String,
    },
    /// Enabled list.
    #[error("{message}")]
    Enabled {
        /// Why.
        message: String,
    },
    /// Table/column check (rule 3).
    #[error("table `{table}`: {message}")]
    Schema {
        /// `m_module_object`.
        table: String,
        /// Why.
        message: String,
    },
}

impl ModuleError {
    /// IO helper.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into().display().to_string(),
            source,
        }
    }
}
