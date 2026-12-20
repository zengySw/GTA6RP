//! Manifest engine: parsing, validation, and typed representation of
//! signed content manifests.
//!
//! MVP 6.1 covers the manifest data model: schema version 1, file entries,
//! platform/channel, manifest ID, signature metadata, and Serde validation.
//! Signature creation and verification are implemented in MVP 6.2
//! (`gta6rp-verification`).
//!
//! The manifest format is defined in PLAN.md section 5.4. All paths are
//! validated through [`gta6rp_domain::path::RelativePath`] to prevent path
//! traversal, absolute paths, and dangerous NTFS forms.

use core::fmt;
use std::collections::BTreeSet;

use gta6rp_domain::path::RelativePath;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The only accepted manifest schema version.
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Maximum total size of all files in a single manifest, in bytes.
pub const MAX_MANIFEST_TOTAL_SIZE: u64 = 100 * 1024 * 1024 * 1024; // 100 GiB

/// Maximum number of files in a single manifest.
pub const MAX_MANIFEST_FILE_COUNT: usize = 100_000;

/// A fully validated manifest ready for use by the download and installation
/// engines.
#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
pub struct Manifest {
    /// Schema version of the manifest format. Must be [`MANIFEST_SCHEMA_VERSION`].
    #[serde(rename = "schemaVersion")]
    pub schema_version: u32,
    /// Stable, immutable identifier of this manifest version.
    #[serde(rename = "manifestId")]
    pub manifest_id: ManifestId,
    /// Release channel (e.g. "stable", "beta").
    pub channel: Channel,
    /// Target platform (e.g. "windows-x64").
    pub platform: Platform,
    /// Creation timestamp in RFC 3339 / UTC.
    #[serde(rename = "createdAt")]
    pub created_at: String,
    /// List of files described by this manifest.
    pub files: Vec<ManifestFile>,
    /// Signature metadata (populated after verification in MVP 6.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<ManifestSignature>,
}

/// A single file entry in a manifest.
#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
pub struct ManifestFile {
    /// Path relative to the installation root, validated by `RelativePath`.
    pub path: RelativePath,
    /// Expected file size in bytes.
    pub size: u64,
    /// Expected SHA-256 digest, lowercase hex.
    pub sha256: Sha256Digest,
    /// Download location.
    pub download: FileDownload,
}

/// Download location for a single file.
#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
pub struct FileDownload {
    /// HTTPS URL from which the file can be downloaded.
    pub url: ManifestUrl,
}

/// Metadata about a manifest signature (Ed25519, populated in MVP 6.2).
#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
pub struct ManifestSignature {
    /// Algorithm used for signing (e.g. "Ed25519").
    pub algorithm: String,
    /// Key identifier used for verification.
    pub key_id: String,
    /// Base64-encoded signature over the canonical manifest bytes.
    pub value: String,
}

/// A validated manifest ID. Immutable once published.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct ManifestId(String);

/// A release channel (e.g. "stable", "beta").
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Channel(String);

/// A target platform (e.g. "windows-x64").
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Platform(String);

/// A validated HTTPS URL for file download.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct ManifestUrl(String);

/// A validated lowercase-hex SHA-256 digest.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Sha256Digest(String);

/// Errors produced by manifest validation.
#[derive(Debug)]
pub enum ManifestError {
    InvalidSchemaVersion { found: u32, expected: u32 },
    InvalidManifestId(String),
    InvalidChannel(String),
    InvalidPlatform(String),
    InvalidCreatedAt(String),
    DuplicatePath(String),
    InvalidPath { path: String, reason: String },
    InvalidSize { path: String, size: u64 },
    InvalidSha256 { path: String, digest: String },
    InvalidUrl { path: String, url: String },
    TotalSizeExceeded { total: u64, max: u64 },
    FileCountExceeded { count: usize, max: usize },
    MissingFiles,
    Serde(String),
}

impl fmt::Display for ManifestError {
    fn fmt(self: &ManifestError, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSchemaVersion { found, expected } => write!(
                formatter,
                "unsupported manifest schema version {found}, expected {expected}"
            ),
            Self::InvalidManifestId(message) => write!(formatter, "invalid manifest ID: {message}"),
            Self::InvalidChannel(message) => write!(formatter, "invalid channel: {message}"),
            Self::InvalidPlatform(message) => write!(formatter, "invalid platform: {message}"),
            Self::InvalidCreatedAt(message) => write!(formatter, "invalid createdAt: {message}"),
            Self::DuplicatePath(path) => {
                write!(formatter, "duplicate file path in manifest: {path}")
            }
            Self::InvalidPath { path, reason } => {
                write!(formatter, "invalid path {path}: {reason}")
            }
            Self::InvalidSize { path, size } => {
                write!(formatter, "invalid size {size} for path {path}")
            }
            Self::InvalidSha256 { path, digest } => {
                write!(formatter, "invalid SHA-256 {digest} for path {path}")
            }
            Self::InvalidUrl { path, url } => {
                write!(formatter, "invalid URL {url} for path {path}")
            }
            Self::TotalSizeExceeded { total, max } => {
                write!(
                    formatter,
                    "manifest total size {total} bytes exceeds maximum {max} bytes"
                )
            }
            Self::FileCountExceeded { count, max } => {
                write!(
                    formatter,
                    "manifest file count {count} exceeds maximum {max}"
                )
            }
            Self::MissingFiles => write!(formatter, "manifest must contain at least one file"),
            Self::Serde(message) => write!(formatter, "serde error: {message}"),
        }
    }
}

impl std::error::Error for ManifestError {}

// --- Deserialize impls for newtype wrappers ---

impl<'de> Deserialize<'de> for ManifestId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s).map_err(serde::de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for Channel {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s).map_err(serde::de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for Platform {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s).map_err(serde::de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for ManifestUrl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s).map_err(serde::de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for Sha256Digest {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s, "<during-deserialization>").map_err(serde::de::Error::custom)
    }
}

// --- Serialize impls for newtype wrappers ---

impl Serialize for ManifestId {
    fn serialize<S>(self: &ManifestId, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl Serialize for Channel {
    fn serialize<S>(self: &Channel, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl Serialize for Platform {
    fn serialize<S>(self: &Platform, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl Serialize for ManifestUrl {
    fn serialize<S>(self: &ManifestUrl, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl Serialize for Sha256Digest {
    fn serialize<S>(self: &Sha256Digest, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

// --- Validation and construction ---

impl Manifest {
    /// Maximum accepted length of a manifest ID, in characters.
    pub const MAX_MANIFEST_ID_LEN: usize = 128;
    /// Maximum accepted length of a channel, in characters.
    pub const MAX_CHANNEL_LEN: usize = 64;
    /// Maximum accepted length of a platform, in characters.
    pub const MAX_PLATFORM_LEN: usize = 64;

    /// Parse and fully validate a manifest from JSON bytes.
    ///
    /// # Errors
    /// Returns [`ManifestError`] if the JSON is malformed or any validation
    /// rule is violated.
    pub fn from_json(json: &[u8]) -> Result<Self, ManifestError> {
        let raw: RawManifest = serde_json::from_slice(json)
            .map_err(|e| ManifestError::Serde(format!("failed to parse manifest JSON: {e}")))?;
        raw.validate()
    }

    /// Canonical JSON bytes used for signing (stable key order, no whitespace).
    ///
    /// # Errors
    /// Returns [`ManifestError::Serde`] if serialization fails.
    pub fn canonical_bytes(self: &Manifest) -> Result<Vec<u8>, ManifestError> {
        let mut unsigned = self.clone();
        unsigned.signature = None;
        serde_json::to_vec(&unsigned).map_err(|e| ManifestError::Serde(e.to_string()))
    }

    /// SHA-256 digest of the canonical manifest bytes.
    ///
    /// # Errors
    /// Returns [`ManifestError::Serde`] if serialization fails.
    pub fn content_hash(self: &Manifest) -> Result<Sha256Digest, ManifestError> {
        let bytes = self.canonical_bytes()?;
        let digest = Sha256::digest(&bytes);
        Ok(Sha256Digest::from_digest(digest.into()))
    }
}

impl ManifestId {
    pub const MAX_LEN: usize = 128;

    /// Create a validated manifest ID.
    ///
    /// # Errors
    /// Returns [`ManifestError::InvalidManifestId`] if the ID is empty or too long.
    pub fn parse(value: &str) -> Result<Self, ManifestError> {
        if value.is_empty() {
            return Err(ManifestError::InvalidManifestId(
                "manifest ID must not be empty".to_owned(),
            ));
        }
        if value.len() > Self::MAX_LEN {
            return Err(ManifestError::InvalidManifestId(format!(
                "manifest ID exceeds {} characters",
                Self::MAX_LEN
            )));
        }
        if !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        {
            return Err(ManifestError::InvalidManifestId(
                "manifest ID must contain only alphanumeric characters, '-', '_', and '.'"
                    .to_owned(),
            ));
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(self: &ManifestId) -> &str {
        &self.0
    }
}

impl Channel {
    pub const MAX_LEN: usize = 64;

    /// Create a validated channel.
    ///
    /// # Errors
    /// Returns [`ManifestError::InvalidChannel`] if the channel is empty or too long.
    pub fn parse(value: &str) -> Result<Self, ManifestError> {
        if value.is_empty() {
            return Err(ManifestError::InvalidChannel(
                "channel must not be empty".to_owned(),
            ));
        }
        if value.len() > Self::MAX_LEN {
            return Err(ManifestError::InvalidChannel(format!(
                "channel exceeds {} characters",
                Self::MAX_LEN
            )));
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(self: &Channel) -> &str {
        &self.0
    }
}

impl Platform {
    pub const MAX_LEN: usize = 64;

    /// Create a validated platform.
    ///
    /// # Errors
    /// Returns [`ManifestError::InvalidPlatform`] if the platform is empty or too long.
    pub fn parse(value: &str) -> Result<Self, ManifestError> {
        if value.is_empty() {
            return Err(ManifestError::InvalidPlatform(
                "platform must not be empty".to_owned(),
            ));
        }
        if value.len() > Self::MAX_LEN {
            return Err(ManifestError::InvalidPlatform(format!(
                "platform exceeds {} characters",
                Self::MAX_LEN
            )));
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(self: &Platform) -> &str {
        &self.0
    }
}

impl ManifestUrl {
    /// Create a validated HTTPS download URL.
    ///
    /// # Errors
    /// Returns [`ManifestError::InvalidUrl`] if the URL is not HTTPS or is
    /// otherwise malformed.
    pub fn parse(value: &str) -> Result<Self, ManifestError> {
        if !value.starts_with("https://") {
            return Err(ManifestError::InvalidUrl {
                path: String::new(),
                url: value.to_owned(),
            });
        }
        let rest = &value[8..];
        if rest.is_empty() || !rest.contains('/') {
            return Err(ManifestError::InvalidUrl {
                path: String::new(),
                url: value.to_owned(),
            });
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn is_allowed(self: &ManifestUrl, allowed_hosts: &[&str]) -> bool {
        let rest = &self.0[8..];
        let host_end = rest.find('/').unwrap_or(rest.len());
        let host = &rest[..host_end];
        allowed_hosts.contains(&host)
    }

    #[must_use]
    pub fn as_str(self: &ManifestUrl) -> &str {
        &self.0
    }
}

impl Sha256Digest {
    #[must_use]
    pub fn from_digest(bytes: [u8; 32]) -> Self {
        Self(hex::encode(bytes))
    }

    /// Parse and validate a lowercase-hex SHA-256 digest string.
    ///
    /// # Errors
    /// Returns [`ManifestError::InvalidSha256`] if the string is not exactly
    /// 64 lowercase hex characters.
    pub fn parse(value: &str, path: &str) -> Result<Self, ManifestError> {
        if value.len() != 64
            || !value
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(ManifestError::InvalidSha256 {
                path: path.to_owned(),
                digest: value.to_owned(),
            });
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(self: &Sha256Digest) -> &str {
        &self.0
    }
}

fn validate_rfc3339(value: &str) -> Result<(), ManifestError> {
    if value.len() < 20 {
        return Err(ManifestError::InvalidCreatedAt(
            "timestamp too short for RFC 3339".to_owned(),
        ));
    }
    if !value.ends_with('Z') && !value.contains('+') && !value.contains('-') {
        return Err(ManifestError::InvalidCreatedAt(
            "timestamp must end with 'Z' or include a numeric offset".to_owned(),
        ));
    }
    let bytes = value.as_bytes();
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return Err(ManifestError::InvalidCreatedAt(
            "timestamp does not match RFC 3339 format".to_owned(),
        ));
    }
    Ok(())
}

// --- Raw deserialized types (deny unknown fields) ---

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    #[serde(rename = "schemaVersion")]
    schema_version: u32,
    #[serde(rename = "manifestId")]
    manifest_id: String,
    channel: String,
    platform: String,
    #[serde(rename = "createdAt")]
    created_at: String,
    files: Vec<RawManifestFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    signature: Option<RawManifestSignature>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifestFile {
    path: String,
    size: u64,
    sha256: String,
    download: RawFileDownload,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFileDownload {
    url: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifestSignature {
    algorithm: String,
    key_id: String,
    value: String,
}

impl RawManifest {
    fn validate(self) -> Result<Manifest, ManifestError> {
        if self.schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(ManifestError::InvalidSchemaVersion {
                found: self.schema_version,
                expected: MANIFEST_SCHEMA_VERSION,
            });
        }

        if self.files.is_empty() {
            return Err(ManifestError::MissingFiles);
        }

        let manifest_id = ManifestId::parse(&self.manifest_id)?;
        let channel = Channel::parse(&self.channel)?;
        let platform = Platform::parse(&self.platform)?;

        validate_rfc3339(&self.created_at)?;

        let mut seen_paths = BTreeSet::new();
        let mut total_size: u64 = 0;
        let mut validated_files = Vec::with_capacity(self.files.len());

        for raw_file in &self.files {
            let path_str = raw_file.path.clone();
            if !seen_paths.insert(path_str.clone()) {
                return Err(ManifestError::DuplicatePath(path_str));
            }

            let path =
                RelativePath::parse(&raw_file.path).map_err(|e| ManifestError::InvalidPath {
                    path: path_str.clone(),
                    reason: e.to_string(),
                })?;

            if raw_file.size == 0 {
                return Err(ManifestError::InvalidSize {
                    path: path_str.clone(),
                    size: raw_file.size,
                });
            }

            let sha256 = Sha256Digest::parse(&raw_file.sha256, &path_str)?;
            let url = ManifestUrl::parse(&raw_file.download.url)?;

            total_size =
                total_size
                    .checked_add(raw_file.size)
                    .ok_or(ManifestError::TotalSizeExceeded {
                        total: u64::MAX,
                        max: MAX_MANIFEST_TOTAL_SIZE,
                    })?;

            validated_files.push(ManifestFile {
                path,
                size: raw_file.size,
                sha256,
                download: FileDownload { url },
            });
        }

        if total_size > MAX_MANIFEST_TOTAL_SIZE {
            return Err(ManifestError::TotalSizeExceeded {
                total: total_size,
                max: MAX_MANIFEST_TOTAL_SIZE,
            });
        }

        if validated_files.len() > MAX_MANIFEST_FILE_COUNT {
            return Err(ManifestError::FileCountExceeded {
                count: validated_files.len(),
                max: MAX_MANIFEST_FILE_COUNT,
            });
        }

        Ok(Manifest {
            schema_version: self.schema_version,
            manifest_id,
            channel,
            platform,
            created_at: self.created_at,
            files: validated_files,
            signature: self.signature.map(|s| ManifestSignature {
                algorithm: s.algorithm,
                key_id: s.key_id,
                value: s.value,
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_SHA256_LEN: usize = 64;

    fn valid_sha256() -> String {
        "a".repeat(VALID_SHA256_LEN)
    }

    fn valid_manifest_json() -> String {
        format!(
            r#"{{
            "schemaVersion": 1,
            "manifestId": "fixture-win64-001",
            "channel": "stable",
            "platform": "windows-x64",
            "createdAt": "2026-11-21T12:00:00Z",
            "files": [
                {{
                    "path": "data/example.bin",
                    "size": 1048576,
                    "sha256": "{}",
                    "download": {{
                        "url": "https://cdn.example.invalid/objects/example"
                    }}
                }}
            ]
        }}"#,
            valid_sha256()
        )
    }

    #[test]
    fn parses_valid_manifest() {
        let manifest =
            Manifest::from_json(valid_manifest_json().as_bytes()).expect("valid manifest");
        assert_eq!(manifest.schema_version, 1);
        assert_eq!(manifest.manifest_id.as_str(), "fixture-win64-001");
        assert_eq!(manifest.channel.as_str(), "stable");
        assert_eq!(manifest.platform.as_str(), "windows-x64");
        assert_eq!(manifest.files.len(), 1);
        assert_eq!(manifest.files[0].path.as_str(), "data/example.bin");
        assert_eq!(manifest.files[0].size, 1_048_576);
        assert_eq!(
            manifest.files[0].download.url.as_str(),
            "https://cdn.example.invalid/objects/example"
        );
    }

    #[test]
    fn rejects_unknown_schema_version() {
        let json = valid_manifest_json().replace("\"schemaVersion\": 1", "\"schemaVersion\": 2");
        let err = Manifest::from_json(json.as_bytes()).expect_err("should reject v2");
        assert!(matches!(err, ManifestError::InvalidSchemaVersion { .. }));
    }

    #[allow(clippy::uninlined_format_args)]
    #[test]
    fn rejects_duplicate_paths() {
        let sha_a = valid_sha256();
        let sha_b = "b".repeat(64);
        let json = format!(
            r#"{{
            "schemaVersion": 1,
            "manifestId": "fixture-win64-001",
            "channel": "stable",
            "platform": "windows-x64",
            "createdAt": "2026-11-21T12:00:00Z",
            "files": [
                {{
                    "path": "data/example.bin",
                    "size": 1048576,
                    "sha256": "{}",
                    "download": {{
                        "url": "https://cdn.example.invalid/objects/example"
                    }}
                }},
                {{
                    "path": "data/example.bin",
                    "size": 512,
                    "sha256": "{}",
                    "download": {{
                        "url": "https://cdn.example.invalid/objects/dup"
                    }}
                }}
            ]
        }}"#,
            sha_a, sha_b
        );
        let err = Manifest::from_json(json.as_bytes()).expect_err("should reject duplicates");
        assert!(matches!(err, ManifestError::DuplicatePath { .. }));
    }

    #[test]
    fn rejects_absolute_path() {
        let json = valid_manifest_json().replace("data/example.bin", "/etc/passwd");
        let err = Manifest::from_json(json.as_bytes()).expect_err("should reject absolute path");
        assert!(matches!(err, ManifestError::InvalidPath { .. }));
    }

    #[test]
    fn rejects_traversal_path() {
        let json = valid_manifest_json().replace("data/example.bin", "data/../../secret");
        let err = Manifest::from_json(json.as_bytes()).expect_err("should reject traversal");
        assert!(matches!(err, ManifestError::InvalidPath { .. }));
    }

    #[test]
    fn rejects_http_url() {
        let json = valid_manifest_json().replace(
            "https://cdn.example.invalid/objects/example",
            "http://cdn.example.invalid/objects/example",
        );
        let err = Manifest::from_json(json.as_bytes()).expect_err("should reject http URL");
        assert!(matches!(err, ManifestError::InvalidUrl { .. }));
    }

    #[test]
    fn rejects_invalid_sha256() {
        let json = valid_manifest_json().replace(valid_sha256().as_str(), "not-a-valid-digest");
        let err = Manifest::from_json(json.as_bytes()).expect_err("should reject bad sha256");
        assert!(matches!(err, ManifestError::InvalidSha256 { .. }));
    }

    #[test]
    fn rejects_empty_files() {
        let json = r#"{
            "schemaVersion": 1,
            "manifestId": "empty",
            "channel": "stable",
            "platform": "windows-x64",
            "createdAt": "2026-11-21T12:00:00Z",
            "files": []
        }"#;
        let err = Manifest::from_json(json.as_bytes()).expect_err("should reject empty files");
        assert!(matches!(err, ManifestError::MissingFiles));
    }

    #[test]
    fn rejects_unknown_fields() {
        let json = valid_manifest_json().replace('}', ",\\n    \"unknownField\": 42\\n}");
        let err = Manifest::from_json(json.as_bytes()).expect_err("should reject unknown fields");
        assert!(matches!(err, ManifestError::Serde { .. }));
    }

    #[test]
    fn content_hash_is_deterministic() {
        let manifest = Manifest::from_json(valid_manifest_json().as_bytes()).expect("valid");
        let hash1 = manifest.content_hash().expect("hash");
        let hash2 = manifest.content_hash().expect("hash");
        assert_eq!(hash1, hash2);
        assert_eq!(hash1.as_str().len(), 64);
    }

    #[test]
    fn manifest_id_parses_valid_ids() {
        for id in ["fixture-win64-001", "abc.def_ghi-123", "a"] {
            assert!(ManifestId::parse(id).is_ok(), "{id} should be valid");
        }
    }

    #[test]
    fn manifest_id_rejects_invalid_ids() {
        for id in ["", "bad id", "bad/id", "bad\\id"] {
            assert!(ManifestId::parse(id).is_err(), "{id} should be invalid");
        }
    }

    #[test]
    fn url_is_allowed_checks_host() {
        let url = ManifestUrl::parse("https://cdn.example.invalid/objects/example").expect("valid");
        assert!(url.is_allowed(&["cdn.example.invalid"]));
        assert!(!url.is_allowed(&["evil.example.invalid"]));
    }
}
