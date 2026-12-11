//! Deny connector fetches that would hit metadata, private nets, or odd schemes.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};

use crate::error::ConnectorError;

/// How strict outbound URL checks are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SsrfMode {
    /// Production: `https` only, public unicast IPs.
    Strict,
    /// Tests / local mocks: `http`/`https` to loopback is allowed; RFC1918 and
    /// link-local (including `169.254.169.254`) are still denied.
    Loopback,
}

impl SsrfMode {
    /// `ORB_CONNECTOR_SSRF=strict|loopback`, else production → strict.
    pub fn from_env() -> Self {
        match std::env::var("ORB_CONNECTOR_SSRF")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "strict" => Self::Strict,
            "loopback" => Self::Loopback,
            _ => match std::env::var("ORB_ENV").unwrap_or_default().as_str() {
                "production" => Self::Strict,
                _ => Self::Loopback,
            },
        }
    }
}

/// Reject absolute URLs used as relative paths (open redirect / SSRF).
pub fn reject_absolute_path(path: &str) -> Result<(), ConnectorError> {
    let p = path.trim();
    if p.contains("://") || p.starts_with("//") {
        return Err(ConnectorError::InvalidInput(
            "path must be relative, not an absolute URL".into(),
        ));
    }
    Ok(())
}

/// Parse and check a connector URL before `reqwest` is used.
pub fn assert_url(raw: &str, mode: SsrfMode) -> Result<(), ConnectorError> {
    let url = reqwest::Url::parse(raw.trim()).map_err(|e| {
        ConnectorError::InvalidInput(format!("invalid url: {e}"))
    })?;
    match url.scheme() {
        "https" => {}
        "http" if mode == SsrfMode::Loopback => {}
        "http" => {
            return Err(ConnectorError::InvalidInput(
                "production connectors require https".into(),
            ));
        }
        other => {
            return Err(ConnectorError::InvalidInput(format!(
                "scheme `{other}` is not allowed"
            )));
        }
    }
    let host = url.host_str().ok_or_else(|| {
        ConnectorError::InvalidInput("url host required".into())
    })?;
    let host_l = host.to_ascii_lowercase();
    if host_l.ends_with(".internal") || host_l.contains("metadata") {
        return Err(ConnectorError::InvalidInput(
            "host is not allowed for connectors".into(),
        ));
    }
    let port = url.port_or_known_default().unwrap_or(443);
    let addrs = (host, port).to_socket_addrs().map_err(|_| {
        ConnectorError::InvalidInput("unresolvable connector host".into())
    })?;
    let mut any = false;
    for addr in addrs {
        any = true;
        if ip_blocked(addr.ip(), mode) {
            return Err(ConnectorError::InvalidInput(
                "connector URL resolved to a blocked address".into(),
            ));
        }
    }
    if !any {
        return Err(ConnectorError::InvalidInput(
            "unresolvable connector host".into(),
        ));
    }
    Ok(())
}

fn ip_blocked(ip: IpAddr, mode: SsrfMode) -> bool {
    match ip {
        IpAddr::V4(v) => v4_blocked(v, mode),
        IpAddr::V6(v) => {
            if let Some(v4) = v.to_ipv4_mapped() {
                return v4_blocked(v4, mode);
            }
            v6_blocked(v, mode)
        }
    }
}

fn v4_blocked(ip: Ipv4Addr, mode: SsrfMode) -> bool {
    let o = ip.octets();
    if ip.is_unspecified() || ip.is_broadcast() || ip.is_multicast() {
        return true;
    }
    if o[0] == 169 && o[1] == 254 {
        return true;
    }
    if ip.is_loopback() {
        return mode == SsrfMode::Strict;
    }
    if o[0] == 10
        || (o[0] == 172 && (16..=31).contains(&o[1]))
        || (o[0] == 192 && o[1] == 168)
        || o[0] == 0
        || o[0] >= 224
    {
        return true;
    }
    false
}

fn v6_blocked(ip: Ipv6Addr, mode: SsrfMode) -> bool {
    if ip.is_unspecified() || ip.is_multicast() {
        return true;
    }
    if ip.is_loopback() {
        return mode == SsrfMode::Strict;
    }
    let s = ip.segments();
    // fe80::/10 link-local, fc00::/7 unique local
    if (s[0] & 0xffc0) == 0xfe80 || (s[0] & 0xfe00) == 0xfc00 {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_and_file_denied() {
        assert!(assert_url("http://169.254.169.254/", SsrfMode::Loopback).is_err());
        assert!(assert_url("file:///etc/passwd", SsrfMode::Loopback).is_err());
        assert!(assert_url("gopher://example.com/", SsrfMode::Loopback).is_err());
        assert!(reject_absolute_path("http://evil.test/x").is_err());
        assert!(reject_absolute_path("/deliveries").is_ok());
    }

    #[test]
    fn strict_https_only_and_no_loopback() {
        assert!(assert_url("http://example.com/", SsrfMode::Strict).is_err());
        assert!(assert_url("http://127.0.0.1:9/", SsrfMode::Strict).is_err());
    }

    #[test]
    fn loopback_http_ok() {
        assert!(assert_url("http://127.0.0.1:9/", SsrfMode::Loopback).is_ok());
    }
}
