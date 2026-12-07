//! Built-in connector types.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::ctx::Connector;
use crate::http_json::HttpJson;

/// Type id → implementation.
#[derive(Clone, Default)]
pub struct ConnectorRegistry {
    inner: BTreeMap<String, Arc<dyn Connector>>,
}

impl ConnectorRegistry {
    /// Empty.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Product built-ins.
    pub fn product() -> Self {
        let mut r = Self::empty();
        r.insert(Arc::new(HttpJson));
        r
    }

    /// Register a type.
    pub fn insert(&mut self, c: Arc<dyn Connector>) {
        self.inner.insert(c.connector_type().to_string(), c);
    }

    /// Lookup.
    pub fn get(&self, connector_type: &str) -> Option<&Arc<dyn Connector>> {
        self.inner.get(connector_type)
    }
}
