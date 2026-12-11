//! Connector trait, `http_json`, sync, secrets.

#![forbid(unsafe_code)]

mod call;
mod ctx;
mod error;
mod http_json;
mod registry;
mod ssrf;
mod sync;
mod tls;

pub use call::{decrypt_secrets, execute_call, execute_health, resolve_instance};
pub use ctx::{Connector, ConnectorCtx, PullPage, SecretJson};
pub use error::ConnectorError;
pub use registry::ConnectorRegistry;
pub use ssrf::{SsrfMode, assert_url, reject_absolute_path};
pub use sync::{acquire_lock, heartbeat, release_lock, run_instance, tick};
pub use tls::{http_client, install_crypto};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_links() {
        assert!(ConnectorRegistry::product().get("http_json").is_some());
        install_crypto();
    }
}
