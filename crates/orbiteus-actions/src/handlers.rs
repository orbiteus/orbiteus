//! Compiled `module:` handler table.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use orbiteus_core::Principal;
use orbiteus_modules::ModuleRegistry;
use orbiteus_rbac::PolicySet;
use orbiteus_store::PgTransaction;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::base;
use crate::error::ActionError;
use crate::sample_okmod;

/// Result of a `module:` function.
#[derive(Debug)]
pub struct HandlerResult {
    /// JSON returned to the client.
    pub output: Value,
    /// Kernel effects applied in the same transaction.
    pub effects: Vec<Value>,
}

/// Per-invoke data for a module function (no globals).
pub struct ModuleCall<'a> {
    /// sqlx pool for reads.
    pub pool: &'a PgPool,
    /// Modules.
    pub modules: &'a ModuleRegistry,
    /// RBAC.
    pub policies: &'a PolicySet,
    /// Roles.
    pub roles: &'a [String],
    /// Caller.
    pub principal: &'a Principal,
    /// Action params.
    pub params: &'a Value,
    /// Validated input.
    pub input: &'a Value,
    /// Run id.
    pub run_id: Uuid,
    /// Action id.
    pub action_id: &'a str,
    /// BYOK material when `needs_llm` (plaintext key; do not log).
    pub llm: Option<&'a Value>,
}

/// One compiled `module:<path>` function.
#[async_trait]
pub trait ModuleFn: Send + Sync {
    /// Execute; mutations go through `tx` / returned effects.
    async fn invoke(
        &self,
        tx: &mut PgTransaction<'_>,
        call: ModuleCall<'_>,
    ) -> Result<HandlerResult, ActionError>;
}

/// Paths compiled into this `orbiteusd` binary.
#[derive(Clone, Default)]
pub struct HandlerRegistry {
    inner: BTreeMap<String, Arc<dyn ModuleFn>>,
}

impl HandlerRegistry {
    /// Empty (kernel-only tests).
    pub fn empty() -> Self {
        Self::default()
    }

    /// Handlers shipped in the kernel binary (fixture + product stubs).
    pub fn product() -> Self {
        let mut r = Self::empty();
        r.insert("okmod.ping", Arc::new(sample_okmod::Ping));
        r.insert("okmod.emit_mail", Arc::new(sample_okmod::EmitMail));
        r.insert("okmod.atomic_fail", Arc::new(sample_okmod::AtomicFail));
        r.insert("base.flag_company", Arc::new(base::FlagCompany));
        r.insert("base.note_company", Arc::new(base::NoteCompany));
        r
    }

    /// Register `path` (without `module:` prefix).
    pub fn insert(&mut self, path: impl Into<String>, f: Arc<dyn ModuleFn>) {
        self.inner.insert(path.into(), f);
    }

    /// Lookup `okmod.ping`.
    pub fn get(&self, path: &str) -> Option<&Arc<dyn ModuleFn>> {
        self.inner.get(path)
    }

    /// Sorted compiled paths for `orbiteusd check`.
    pub fn paths(&self) -> Vec<String> {
        self.inner.keys().cloned().collect()
    }

    /// Whether `module:<path>` is compiled.
    pub fn contains_path(&self, path: &str) -> bool {
        self.inner.contains_key(path)
    }
}
