//! Download and verification of launcher release packages.
//!
//! The release metadata is signed by the server, so the size and the SHA-256
//! digest in it are trusted once the signature has been verified. This module
//! downloads the package described by that metadata, streams it to disk,
//! verifies the size and the digest, and places it atomically in the
//! destination root.

use std::{path::PathBuf, sync::Arc, time::Duration};

use gta6rp_domain::path::RelativePath;
use gta6rp_download_engine::{
    DownloadProgress, DownloadState, DownloadTask, Downloader, DownloaderConfig, RedirectCheck,
};
use gta6rp_installation::SafeRoot;
use reqwest::Url;

use crate::{ReleaseMetadata, UpdateError, Version, urls::validate_secure_url};

/// The slowest transfer rate the download timeout is calculated for.
const MINIMUM_TRANSFER_RATE: u64 = 64 * 1024;
/// The longest download timeout, regardless of the package size.
const MAXIMUM_TIMEOUT: Duration = Duration::from_hours(6);

/// A verified release package on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleasePackage {
    /// Absolute path of the verified package.
    pub path: PathBuf,
    /// Size of the package in bytes.
    pub size: u64,
    /// SHA-256 digest of the package, lowercase hex.
    pub sha256: String,
    /// Version the package belongs to.
    pub version: String,
}

/// Download the release package described by `metadata` into `root`.
///
/// The download is streamed to disk and never held in memory. The size and
/// the SHA-256 digest are checked against the signed metadata before the
/// package is moved into place, so a partially written or tampered file is
/// never reported as a usable package.
///
/// The package must be served by one of `allowed_hosts`. The list is checked
/// before the download starts, so release metadata cannot point the launcher
/// at an arbitrary host.
///
/// Progress is reported through `on_progress` after every chunk. Returning
/// `false` cancels the download.
///
/// # Errors
/// Returns [`UpdateError`] when the URL is not acceptable, the host is not
/// trusted, the download fails, or the package does not match the signed
/// metadata.
pub async fn download_release_package<F>(
    root: &SafeRoot,
    metadata: &ReleaseMetadata,
    allowed_hosts: &[String],
    mut on_progress: F,
) -> Result<ReleasePackage, UpdateError>
where
    F: FnMut(&DownloadProgress) -> bool,
{
    let url = Url::parse(&metadata.manifest_url)
        .map_err(|error| UpdateError::InvalidUrl(format!("release package URL: {error}")))?;
    validate_secure_url(&url)?;
    validate_package_host(&url, allowed_hosts)?;
    // The scheme of the original request: a redirect must not weaken it.
    let scheme = url.scheme().to_owned();

    let relative_path = RelativePath::parse(&package_file_name(&url, &metadata.version))
        .map_err(|error| UpdateError::InvalidUrl(format!("release package name: {error}")))?;

    let task = DownloadTask {
        id: format!("launcher-{}", metadata.version),
        url,
        relative_path,
        expected_size: metadata.size,
        expected_sha256: metadata.sha256.clone(),
        state: DownloadState::Queued,
        downloaded_bytes: 0,
        attempts: 0,
        last_error: None,
    };

    let downloader = Downloader::with_config(
        DownloaderConfig::default()
            .with_required_free_space(metadata.size)
            .with_timeout(download_timeout(metadata.size))
            .with_redirect_check(redirect_check(allowed_hosts, &scheme)),
    )
    .map_err(|error| UpdateError::Download(error.to_string()))?;

    let result = downloader
        .download(root, &task, |progress| on_progress(progress))
        .await
        .map_err(|error| UpdateError::Download(error.to_string()))?;

    Ok(ReleasePackage {
        path: result.path,
        size: result.size,
        sha256: result.sha256,
        version: metadata.version.to_string(),
    })
}

/// The check for the target of a redirect.
///
/// A redirect is only followed when its target passes the same policy as the
/// URL of the package: the scheme has to be secure and the host has to be in
/// the allowlist. A server cannot move the download to another host. The
/// scheme of the original request is the lower bound: a request over TLS is
/// never continued over plain HTTP.
fn redirect_check(allowed_hosts: &[String], scheme: &str) -> RedirectCheck {
    let allowed_hosts = allowed_hosts.to_vec();
    let scheme = scheme.to_owned();
    Arc::new(move |target: &str| {
        let Ok(url) = Url::parse(target) else {
            return false;
        };
        if scheme == "https" && url.scheme() != "https" {
            return false;
        }
        validate_secure_url(&url).is_ok() && validate_package_host(&url, &allowed_hosts).is_ok()
    })
}

/// The timeout for downloading a package of `size` bytes.
///
/// The timeout covers the whole request, so it is calculated from the signed
/// package size and the slowest transfer rate the launcher accepts.
#[must_use]
pub fn download_timeout(size: u64) -> Duration {
    let seconds = size.div_ceil(MINIMUM_TRANSFER_RATE);
    Duration::from_secs(seconds).clamp(Duration::from_secs(60), MAXIMUM_TIMEOUT)
}

/// Check that the package is served by a trusted host.
///
/// # Errors
/// Returns [`UpdateError::UntrustedHost`] when the host is not in the
/// allowlist.
pub fn validate_package_host(url: &Url, allowed_hosts: &[String]) -> Result<(), UpdateError> {
    let Some(host) = crate::urls::host_of(url) else {
        return Err(UpdateError::InvalidUrl(
            "release package URL has no host".to_owned(),
        ));
    };
    if allowed_hosts
        .iter()
        .any(|allowed| allowed.trim().eq_ignore_ascii_case(&host))
    {
        Ok(())
    } else {
        Err(UpdateError::UntrustedHost(host))
    }
}

/// The file name the package is stored under.
///
/// The name is taken from the last segment of the package URL path and
/// restricted to characters that cannot escape the destination root. When the
/// URL does not provide a usable name, a name is derived from the release
/// version.
fn package_file_name(url: &Url, version: &Version) -> String {
    let candidate = url
        .path_segments()
        .and_then(|mut segments| segments.next_back())
        .unwrap_or_default();

    let safe = !candidate.is_empty()
        && candidate
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character));
    if safe {
        candidate.to_owned()
    } else {
        format!("launcher-{version}.package")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReleaseChannel;
    use crate::Version;
    use sha2::{Digest, Sha256};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn metadata(manifest_url: &str) -> ReleaseMetadata {
        ReleaseMetadata {
            version: Version {
                major: 1,
                minor: 2,
                patch: 3,
                pre: None,
                build: None,
            },
            channel: ReleaseChannel::Stable,
            manifest_url: manifest_url.to_owned(),
            size: 10,
            sha256: "a".repeat(64),
            release_notes_url: None,
            min_supported_version: None,
            signature: None,
        }
    }

    /// The hosts a local development server may use.
    fn loopback_hosts() -> Vec<String> {
        vec!["127.0.0.1".to_owned(), "localhost".to_owned()]
    }

    /// Serve `content` once on a loopback port and return the port.
    async fn serve_once(content: Vec<u8>) -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
        let port = listener.local_addr().expect("address").port();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("accept");
            let mut buffer = Vec::new();
            let mut chunk = [0_u8; 1024];
            loop {
                let read = match stream.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(read) => read,
                };
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                content.len()
            );
            let _ = stream.write_all(header.as_bytes()).await;
            let _ = stream.write_all(&content).await;
            let _ = stream.shutdown().await;
        });
        port
    }

    /// Serve a redirect to `location` once on a loopback port.
    async fn serve_redirect(location: &str) -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
        let port = listener.local_addr().expect("address").port();
        let location = location.to_owned();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("accept");
            let mut buffer = Vec::new();
            let mut chunk = [0_u8; 1024];
            loop {
                let read = match stream.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(read) => read,
                };
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            let header = format!(
                "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(header.as_bytes()).await;
            let _ = stream.shutdown().await;
        });
        port
    }

    /// A temporary directory that is removed when the test ends.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "gta6rp-update-{name}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[tokio::test]
    async fn downloads_and_verifies_the_release_package() {
        let content: Vec<u8> = (0_u8..=255).cycle().take(9_000).collect();
        let digest = hex::encode(Sha256::digest(&content));
        let port = serve_once(content.clone()).await;

        let temp = TempDir::new("package");
        let root = SafeRoot::open(&temp.0).expect("safe root");

        let mut metadata = metadata(&format!("http://127.0.0.1:{port}/launcher-1.2.3.zip"));
        metadata.size = content.len() as u64;
        metadata.sha256 = digest.clone();

        let mut progress_reports = 0_u32;
        let package = download_release_package(&root, &metadata, &loopback_hosts(), |progress| {
            progress_reports += 1;
            assert_eq!(progress.state, DownloadState::Downloading);
            true
        })
        .await
        .expect("download should succeed");

        assert_eq!(package.size, content.len() as u64);
        assert_eq!(package.sha256, digest);
        assert_eq!(package.version, "1.2.3");
        assert!(progress_reports > 0);

        let stored = std::fs::read(&package.path).expect("package on disk");
        assert_eq!(stored, content);
        assert!(package.path.ends_with("launcher-1.2.3.zip"));
    }

    #[tokio::test]
    async fn rejects_a_package_that_does_not_match_the_signed_digest() {
        let content = b"tampered package".to_vec();
        let port = serve_once(content).await;

        let temp = TempDir::new("tampered");
        let root = SafeRoot::open(&temp.0).expect("safe root");

        let mut metadata = metadata(&format!("http://127.0.0.1:{port}/launcher.zip"));
        metadata.size = 16;
        metadata.sha256 = "b".repeat(64);

        let error = download_release_package(&root, &metadata, &loopback_hosts(), |_| true)
            .await
            .expect_err("a tampered package must be rejected");

        assert!(
            matches!(error, UpdateError::Download(_)),
            "unexpected error: {error}"
        );
        // The rejected package must not stay in the destination root.
        let entries: Vec<_> = std::fs::read_dir(&temp.0)
            .expect("read dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert!(entries.is_empty(), "the package must not be kept");
    }

    #[tokio::test]
    async fn rejects_a_package_with_the_wrong_size() {
        let content = b"short package".to_vec();
        let port = serve_once(content.clone()).await;

        let temp = TempDir::new("wrong-size");
        let root = SafeRoot::open(&temp.0).expect("safe root");

        let mut metadata = metadata(&format!("http://127.0.0.1:{port}/launcher.zip"));
        metadata.size = 10_000;
        metadata.sha256 = hex::encode(Sha256::digest(&content));

        let error = download_release_package(&root, &metadata, &loopback_hosts(), |_| true)
            .await
            .expect_err("a package of the wrong size must be rejected");

        assert!(
            matches!(error, UpdateError::Download(_)),
            "unexpected error: {error}"
        );
        let entries: Vec<_> = std::fs::read_dir(&temp.0)
            .expect("read dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert!(entries.is_empty(), "the package must not be kept");
    }

    #[tokio::test]
    async fn rejects_a_package_url_without_tls() {
        let temp = TempDir::new("insecure");
        let root = SafeRoot::open(&temp.0).expect("safe root");

        let metadata = metadata("http://cdn.example.invalid/launcher.zip");
        let error = download_release_package(&root, &metadata, &loopback_hosts(), |_| true)
            .await
            .expect_err("a plain HTTP URL must be rejected");

        assert!(
            matches!(error, UpdateError::InvalidUrl(_)),
            "unexpected error: {error}"
        );
    }

    #[tokio::test]
    async fn rejects_a_package_from_an_untrusted_host() {
        let temp = TempDir::new("untrusted");
        let root = SafeRoot::open(&temp.0).expect("safe root");

        let metadata = metadata("https://cdn.example.invalid/launcher.zip");
        let error =
            download_release_package(&root, &metadata, &["cdn.other.invalid".to_owned()], |_| {
                true
            })
            .await
            .expect_err("a package from an unknown host must be rejected");

        assert!(
            matches!(error, UpdateError::UntrustedHost(_)),
            "unexpected error: {error}"
        );
    }

    #[tokio::test]
    async fn does_not_follow_a_redirect_to_an_untrusted_host() {
        let content = b"redirected package".to_vec();
        let target = serve_once(content.clone()).await;
        // The redirect points at another host: the allowlist has only the
        // host of the first request.
        let port = serve_redirect(&format!("http://localhost:{target}/launcher.zip")).await;

        let temp = TempDir::new("redirect");
        let root = SafeRoot::open(&temp.0).expect("safe root");

        let mut metadata = metadata(&format!("http://127.0.0.1:{port}/launcher.zip"));
        metadata.size = content.len() as u64;
        metadata.sha256 = hex::encode(Sha256::digest(&content));

        let error = download_release_package(&root, &metadata, &["127.0.0.1".to_owned()], |_| true)
            .await
            .expect_err("a redirect to an untrusted host must be rejected");

        assert!(
            matches!(error, UpdateError::Download(_)),
            "unexpected error: {error}"
        );
        let entries: Vec<_> = std::fs::read_dir(&temp.0)
            .expect("read dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert!(entries.is_empty(), "the package must not be kept");
    }

    #[tokio::test]
    async fn rejects_every_host_when_the_allowlist_is_empty() {
        let temp = TempDir::new("no-hosts");
        let root = SafeRoot::open(&temp.0).expect("safe root");

        let metadata = metadata("https://cdn.example.invalid/launcher.zip");
        let error = download_release_package(&root, &metadata, &[], |_| true)
            .await
            .expect_err("without a trusted host nothing may be downloaded");

        assert!(
            matches!(error, UpdateError::UntrustedHost(_)),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn accepts_a_package_from_an_allowed_host() {
        let url = Url::parse("https://cdn.example.invalid/launcher.zip").expect("valid URL");
        assert!(validate_package_host(&url, &["cdn.example.invalid".to_owned()]).is_ok());
        assert!(
            validate_package_host(&url, &[" CDN.Example.Invalid ".to_owned()]).is_ok(),
            "the allowlist must ignore case and surrounding spaces"
        );
        assert!(validate_package_host(&url, &["other.invalid".to_owned()]).is_err());
    }

    #[test]
    fn calculates_the_download_timeout_from_the_package_size() {
        assert_eq!(download_timeout(0), Duration::from_secs(60));
        assert_eq!(download_timeout(10 * 1024 * 1024), Duration::from_secs(160));
        assert_eq!(download_timeout(u64::MAX), MAXIMUM_TIMEOUT);
    }

    #[test]
    fn a_redirect_cannot_weaken_the_scheme_of_the_request() {
        let check = redirect_check(&["127.0.0.1".to_owned()], "https");
        assert!(
            !check("http://127.0.0.1:8080/launcher.zip"),
            "a request over TLS must not continue over plain HTTP"
        );
        assert!(
            check("https://127.0.0.1:8443/launcher.zip"),
            "a target with the same scheme and an allowed host is accepted"
        );

        let check = redirect_check(&["127.0.0.1".to_owned()], "http");
        assert!(
            check("http://127.0.0.1:8080/launcher.zip"),
            "a plain request to a loopback host stays plain"
        );
    }

    #[test]
    fn a_redirect_to_an_untrusted_host_is_not_followed() {
        let check = redirect_check(&["cdn.example.invalid".to_owned()], "https");
        assert!(!check("https://other.example.invalid/launcher.zip"));
        assert!(!check("https://cdn.example.invalid.evil.test/launcher.zip"));
        assert!(check("https://cdn.example.invalid/other.zip"));
    }

    #[test]
    fn derives_the_package_name_from_the_url() {
        let url = Url::parse("https://cdn.example.invalid/objects/launcher-1.2.3.zip")
            .expect("valid URL");
        assert_eq!(
            package_file_name(&url, &metadata("").version),
            "launcher-1.2.3.zip"
        );

        let url =
            Url::parse("https://cdn.example.invalid/objects/launcher.zip?v=2").expect("valid URL");
        assert_eq!(
            package_file_name(&url, &metadata("").version),
            "launcher.zip"
        );
    }

    #[test]
    fn falls_back_to_a_version_based_name_when_the_url_has_no_file_name() {
        let version = metadata("").version;
        for url in [
            "https://cdn.example.invalid/",
            "https://cdn.example.invalid",
        ] {
            let url = Url::parse(url).expect("valid URL");
            assert_eq!(package_file_name(&url, &version), "launcher-1.2.3.package");
        }
    }

    #[test]
    fn package_names_stay_inside_the_destination_root() {
        for url in [
            "https://cdn.example.invalid/objects/launcher.zip",
            "https://cdn.example.invalid/",
            "https://cdn.example.invalid/../../etc/passwd",
            "https://cdn.example.invalid/objects/a%2Fb.zip",
        ] {
            let url = Url::parse(url).expect("valid URL");
            let name = package_file_name(&url, &metadata("").version);
            assert!(
                RelativePath::parse(&name).is_ok(),
                "{name} must be a valid relative path"
            );
            assert!(
                !name.contains('/') && !name.contains('\\'),
                "{name} must be a single path component"
            );
            assert!(
                !name.contains('%'),
                "{name} must not keep percent-encoded separators"
            );
        }
    }
}
