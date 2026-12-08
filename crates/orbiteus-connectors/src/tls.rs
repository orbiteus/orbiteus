//! rustls **aws-lc-rs** for outbound HTTPS (chapter 45).

use std::sync::Once;
use std::time::Duration;

use crate::error::ConnectorError;

static INSTALL: Once = Once::new();

/// Install aws-lc-rs as the process rustls provider (idempotent).
pub fn install_crypto() {
    INSTALL.call_once(|| {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    });
}

/// Shared HTTP client (HTTP + rustls).
pub fn http_client() -> Result<reqwest::Client, ConnectorError> {
    install_crypto();
    reqwest::Client::builder()
        .use_rustls_tls()
        .connect_timeout(Duration::from_secs(10))
        .pool_idle_timeout(Duration::from_secs(90))
        .tcp_nodelay(true)
        .build()
        .map_err(|e| ConnectorError::Internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rustls_default_provider_is_aws_lc() {
        install_crypto();
        let want = rustls::crypto::aws_lc_rs::default_provider();
        let got = rustls::crypto::CryptoProvider::get_default().expect("installed");
        assert_eq!(want.cipher_suites, got.cipher_suites);
    }
}
