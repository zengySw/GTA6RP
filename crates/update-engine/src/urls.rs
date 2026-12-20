//! URL policy for update traffic.
//!
//! Release metadata and release packages are fetched over the network, so
//! both URLs are checked before use: only TLS-protected URLs are accepted,
//! and plain HTTP is allowed for loopback hosts so that a local development
//! server can serve them.

use reqwest::Url;

use crate::UpdateError;

/// Check that a URL may be used for update traffic.
///
/// # Errors
/// Returns [`UpdateError::InvalidUrl`] when the URL does not use TLS and
/// does not point at a loopback address.
pub fn validate_secure_url(url: &Url) -> Result<(), UpdateError> {
    if url.scheme() == "https" {
        return Ok(());
    }
    if url.scheme() == "http" && is_loopback_host(url) {
        return Ok(());
    }
    Err(UpdateError::InvalidUrl(format!(
        "update URL must use https: {url}"
    )))
}

/// Check that a URL string may be used for update traffic.
///
/// # Errors
/// Returns [`UpdateError::InvalidUrl`] when the string is not a URL or the
/// URL does not pass the policy of [`validate_secure_url`].
pub fn validate_secure_url_str(value: &str) -> Result<(), UpdateError> {
    let url = Url::parse(value)
        .map_err(|error| UpdateError::InvalidUrl(format!("{value} is not a URL: {error}")))?;
    validate_secure_url(&url)
}

/// Whether the URL points at a loopback address.
#[must_use]
pub fn is_loopback_host(url: &Url) -> bool {
    match url.host_str() {
        Some("localhost") => true,
        Some(host) => {
            // IPv6 hosts are reported with their brackets.
            let host = host.strip_prefix('[').unwrap_or(host);
            let host = host.strip_suffix(']').unwrap_or(host);
            host.parse::<std::net::IpAddr>()
                .is_ok_and(|address| address.is_loopback())
        }
        None => false,
    }
}

/// The host of a URL without brackets or port.
#[must_use]
pub fn host_of(url: &Url) -> Option<String> {
    let host = url.host_str()?;
    let host = host.strip_prefix('[').unwrap_or(host);
    let host = host.strip_suffix(']').unwrap_or(host);
    Some(host.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_https_urls() {
        let url = Url::parse("https://cdn.example.invalid/objects/launcher.zip").expect("URL");
        assert!(validate_secure_url(&url).is_ok());
    }

    #[test]
    fn rejects_plain_http_for_public_hosts() {
        let url = Url::parse("http://cdn.example.invalid/objects/launcher.zip").expect("URL");
        assert!(validate_secure_url(&url).is_err());
    }

    #[test]
    fn accepts_plain_http_for_loopback() {
        for host in ["127.0.0.1", "localhost", "[::1]"] {
            let url = Url::parse(&format!("http://{host}:8080/launcher.zip")).expect("URL");
            assert!(
                validate_secure_url(&url).is_ok(),
                "{host} should be allowed for local development"
            );
        }
    }

    #[test]
    fn rejects_other_schemes() {
        for url in [
            "file:///etc/passwd",
            "ftp://cdn.example.invalid/launcher.zip",
            "data:text/plain;base64,AAAA",
        ] {
            let url = Url::parse(url).expect("URL");
            assert!(
                validate_secure_url(&url).is_err(),
                "{url} must not be accepted"
            );
        }
    }

    #[test]
    fn reads_the_host_without_brackets_or_port() {
        let url = Url::parse("https://[::1]:8443/launcher.zip").expect("URL");
        assert_eq!(host_of(&url).as_deref(), Some("::1"));
        let url = Url::parse("https://CDN.Example.invalid:443/launcher.zip").expect("URL");
        assert_eq!(host_of(&url).as_deref(), Some("cdn.example.invalid"));
    }
}
