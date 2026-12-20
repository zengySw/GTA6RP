//! Update engine — launcher release metadata, versioning, channels, and
//! signed update checking.
//!
//! MVP 8.1 covers release metadata, semantic versioning, stable/beta
//! channels, minimum supported version, release notes, and signature of
//! metadata. MVP 8.2 covers update checking at startup, download, signature
//! verification, and handoff to updater/bootstrapper.
//!
//! Real launcher updates are only distributed with signed metadata; unsigned
//! packages are rejected.

use core::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

pub use gta6rp_verification::{
    SIGNATURE_ALGORITHM, SigningKeyHandle, VerificationKey, VerificationKeySet,
};

pub mod handoff;
pub mod keys;
pub mod package;
pub mod urls;

pub use handoff::UpdateHandoff;
pub use keys::trusted_release_keys_from_env;
pub use package::{ReleasePackage, download_release_package};
pub use urls::{host_of, is_loopback_host, validate_secure_url, validate_secure_url_str};

/// The identifier of the release key pair.
///
/// The server signs release metadata with its configured key ID (by default
/// this one) and the clients verify the signature against the trusted key
/// set with the matching ID. Key rotation moves the server to a new key ID
/// while the clients trust both the old and the new key.
pub const RELEASE_KEY_ID: &str = "release-key-1";

/// A semantic version (semver 2.0.0 compatible subset).
///
/// The order follows the precedence rules of semver: a pre-release is older
/// than the release with the same numbers, the identifiers of a pre-release
/// are compared one by one, and the build metadata does not change the
/// precedence.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
    pub build: Option<String>,
}

impl PartialEq for Version {
    /// Versions with the same precedence are equal.
    ///
    /// The build metadata is not part of the precedence, so it is not part of
    /// the comparison.
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == core::cmp::Ordering::Equal
    }
}

impl Eq for Version {}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        use core::cmp::Ordering;

        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                // A release is newer than its pre-releases.
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(left), Some(right)) => compare_pre_release(left, right),
            })
    }
}

/// Compare the identifiers of two pre-release parts.
///
/// The identifiers are compared one by one: a numeric identifier is older
/// than an alphanumeric one, numeric identifiers are compared as numbers, and
/// a version with more identifiers is newer when the common ones are equal.
///
/// A numeric identifier is a sequence of digits without a leading zero. It is
/// compared by its length and then by its digits, so identifiers that do not
/// fit into a machine number are ordered correctly as well.
fn compare_pre_release(left: &str, right: &str) -> core::cmp::Ordering {
    use core::cmp::Ordering;

    let mut left_parts = left.split('.');
    let mut right_parts = right.split('.');
    loop {
        match (left_parts.next(), right_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(left), Some(right)) => {
                let ordering = match (is_numeric_identifier(left), is_numeric_identifier(right)) {
                    (true, true) => compare_numeric(left, right),
                    // A numeric identifier is older than an alphanumeric one.
                    (true, false) => Ordering::Less,
                    (false, true) => Ordering::Greater,
                    (false, false) => left.cmp(right),
                };
                if ordering != Ordering::Equal {
                    return ordering;
                }
            }
        }
    }
}

/// Whether the identifier is a number.
///
/// A number is a sequence of digits without a leading zero, so it is never
/// confused with an identifier that only looks like a number.
fn is_numeric_identifier(identifier: &str) -> bool {
    !identifier.is_empty()
        && identifier.bytes().all(|byte| byte.is_ascii_digit())
        && (identifier.len() == 1 || !identifier.starts_with('0'))
}

/// Compare two numbers by their length and their digits.
fn compare_numeric(left: &str, right: &str) -> core::cmp::Ordering {
    left.len().cmp(&right.len()).then_with(|| left.cmp(right))
}

/// A release channel.
#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
pub enum ReleaseChannel {
    Stable,
    Beta,
}

/// Metadata for a launcher release.
#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
pub struct ReleaseMetadata {
    pub version: Version,
    pub channel: ReleaseChannel,
    pub manifest_url: String,
    pub size: u64,
    pub sha256: String,
    pub release_notes_url: Option<String>,
    pub min_supported_version: Option<Version>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<ReleaseSignature>,
}

/// Signature over release metadata.
#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
pub struct ReleaseSignature {
    pub algorithm: String,
    pub key_id: String,
    pub value: String,
}

/// Release notes for a version.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ReleaseNotes {
    pub version: Version,
    pub title: String,
    pub body: String,
    pub date: String,
}

/// Errors produced by the update engine.
#[derive(Debug)]
pub enum UpdateError {
    InvalidVersion(String),
    InvalidUrl(String),
    InvalidChecksum(String),
    InvalidSignature(String),
    Signature(String),
    Manifest(gta6rp_verification::VerificationError),
    Download(String),
    UntrustedHost(String),
    Io(std::io::Error),
    NotFound(String),
    UnsupportedChannel(String),
}

impl fmt::Display for UpdateError {
    fn fmt(self: &UpdateError, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVersion(message) => write!(formatter, "invalid version: {message}"),
            Self::InvalidUrl(message) => write!(formatter, "invalid URL: {message}"),
            Self::InvalidChecksum(message) => write!(formatter, "invalid checksum: {message}"),
            Self::InvalidSignature(message) => write!(formatter, "invalid signature: {message}"),
            Self::Signature(message) => write!(formatter, "signature error: {message}"),
            Self::Manifest(error) => write!(formatter, "manifest error: {error}"),
            Self::Download(message) => write!(formatter, "download failed: {message}"),
            Self::UntrustedHost(host) => {
                write!(formatter, "release host {host} is not trusted")
            }
            Self::Io(error) => write!(formatter, "I/O error: {error}"),
            Self::NotFound(message) => write!(formatter, "not found: {message}"),
            Self::UnsupportedChannel(message) => {
                write!(formatter, "unsupported channel: {message}")
            }
        }
    }
}

impl std::error::Error for UpdateError {}

impl From<gta6rp_verification::VerificationError> for UpdateError {
    fn from(error: gta6rp_verification::VerificationError) -> Self {
        Self::Manifest(error)
    }
}

impl From<std::io::Error> for UpdateError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// Result of an update availability check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    UpToDate,
    UpdateAvailable {
        current: Version,
        available: Version,
        channel: ReleaseChannel,
        metadata: Box<ReleaseMetadata>,
    },
}

/// Manages update checking and signature verification.
pub struct UpdateChecker {
    trusted_keys: Option<Arc<VerificationKeySet>>,
    allowed_channels: Vec<ReleaseChannel>,
}

impl UpdateChecker {
    /// Create a new update checker with an optional verification key.
    ///
    /// The key is trusted under its own key ID, like a set of one key. If no
    /// key is provided, signature verification fails (unsafe, only for
    /// testing).
    #[must_use]
    pub fn new(verification_key: Option<VerificationKey>) -> Self {
        Self {
            trusted_keys: verification_key.map(|key| Arc::new(VerificationKeySet::from_key(key))),
            allowed_channels: vec![ReleaseChannel::Stable, ReleaseChannel::Beta],
        }
    }

    /// Create a checker that trusts a set of verification keys.
    ///
    /// The signature chooses the key by its key ID, so the old and the new
    /// key can be trusted at the same time during a key rotation.
    #[must_use]
    pub fn with_trusted_keys(trusted_keys: VerificationKeySet) -> Self {
        Self {
            trusted_keys: Some(Arc::new(trusted_keys)),
            allowed_channels: vec![ReleaseChannel::Stable, ReleaseChannel::Beta],
        }
    }

    /// Set the channels that are allowed for automatic updates.
    pub fn set_allowed_channels(&mut self, channels: Vec<ReleaseChannel>) {
        self.allowed_channels = channels;
    }

    /// Check whether an update is available by comparing `current` against
    /// `candidate`.
    ///
    /// The comparison follows the precedence rules of semver: the build
    /// metadata does not change the precedence, so a release that only differs
    /// in its build metadata is not newer than the installed one. The launcher
    /// shows the version without the build metadata, so such a release is not
    /// an update for the user.
    ///
    /// # Errors
    /// Returns [`UpdateError`] if signature verification fails.
    pub fn check_update(
        &self,
        current: &Version,
        candidate: &ReleaseMetadata,
    ) -> Result<UpdateStatus, UpdateError> {
        self.verify_signature(candidate)?;

        if candidate.version <= *current {
            return Ok(UpdateStatus::UpToDate);
        }

        if !self.allowed_channels.contains(&candidate.channel) {
            return Err(UpdateError::UnsupportedChannel(format!(
                "{:?}",
                candidate.channel
            )));
        }

        if let Some(min) = &candidate.min_supported_version
            && current < min
        {
            return Err(UpdateError::InvalidVersion(format!(
                "current version {current} is below minimum supported {min}"
            )));
        }

        Ok(UpdateStatus::UpdateAvailable {
            current: current.clone(),
            available: candidate.version.clone(),
            channel: candidate.channel.clone(),
            metadata: Box::new(candidate.clone()),
        })
    }

    /// Verify the signature on release metadata.
    ///
    /// # Errors
    /// Returns [`UpdateError::Signature`] if no signing key is configured or
    /// the signature is invalid.
    pub fn verify_signature(&self, metadata: &ReleaseMetadata) -> Result<(), UpdateError> {
        let trusted_keys = self
            .trusted_keys
            .as_ref()
            .ok_or_else(|| UpdateError::Signature("no signing key configured".to_owned()))?;

        let signature = metadata
            .signature
            .as_ref()
            .ok_or_else(|| UpdateError::Signature("metadata has no signature".to_owned()))?;

        if signature.algorithm != SIGNATURE_ALGORITHM {
            return Err(UpdateError::InvalidSignature(format!(
                "unsupported signature algorithm: {:?}",
                signature.algorithm
            )));
        }

        let Some(key) = trusted_keys.key(&signature.key_id) else {
            // The key ID comes from the network: format it with Debug so
            // control characters cannot forge the local log.
            return Err(UpdateError::InvalidSignature(format!(
                "signature key ID {:?} is not trusted",
                signature.key_id
            )));
        };

        let signature_bytes = hex::decode(&signature.value)
            .map_err(|_| UpdateError::InvalidSignature("signature is not valid hex".to_owned()))?;

        key.verify_bytes(&canonical_metadata_bytes(metadata)?, &signature_bytes)
            .map_err(|_| UpdateError::InvalidSignature("signature verification failed".to_owned()))
    }
}

/// Compute canonical JSON bytes for signing (without signature field).
///
/// # Errors
/// Returns [`UpdateError::Signature`] if serialization fails.
pub fn canonical_metadata_bytes(metadata: &ReleaseMetadata) -> Result<Vec<u8>, UpdateError> {
    let mut unsigned = metadata.clone();
    unsigned.signature = None;
    serde_json::to_vec(&unsigned)
        .map_err(|error| UpdateError::Signature(format!("failed to serialize metadata: {error}")))
}

/// Sign release metadata with a signing key.
///
/// # Errors
/// Returns [`UpdateError::Signature`] if signing fails.
pub fn sign_release_metadata(
    metadata: &mut ReleaseMetadata,
    key: &SigningKeyHandle,
) -> Result<(), UpdateError> {
    let canonical = canonical_metadata_bytes(metadata)?;
    let signature = key
        .sign_bytes(&canonical)
        .map_err(|error| UpdateError::Signature(error.to_string()))?;

    metadata.signature = Some(ReleaseSignature {
        algorithm: SIGNATURE_ALGORITHM.to_owned(),
        key_id: key.key_id().to_owned(),
        value: hex::encode(signature),
    });

    Ok(())
}

/// Parse a semantic version string.
///
/// The string has to follow the rules of semver 2.0.0: the numbers are
/// decimal without leading zeros, and the pre-release and build parts consist
/// of identifiers of letters, digits, and hyphens separated by dots. The
/// build metadata is separated first, so a hyphen inside it does not turn
/// into a pre-release.
///
/// # Errors
/// Returns [`UpdateError::InvalidVersion`] if the string is not a valid
/// semver.
pub fn parse_version(value: &str) -> Result<Version, UpdateError> {
    if value.is_empty() || value.trim() != value {
        return Err(UpdateError::InvalidVersion(format!(
            "a version must not contain spaces: {value}"
        )));
    }
    // The build metadata comes last: it is separated before the pre-release,
    // because a hyphen is allowed inside a build identifier. A separator
    // without a part is rejected: semver does not allow an empty part.
    let (core, build) = match value.split_once('+') {
        Some((core, build)) => {
            if build.is_empty() {
                return Err(UpdateError::InvalidVersion(format!(
                    "the build metadata is empty: {value}"
                )));
            }
            (core, build)
        }
        None => (value, ""),
    };
    let (core, pre) = match core.split_once('-') {
        Some((core, pre)) => {
            if pre.is_empty() {
                return Err(UpdateError::InvalidVersion(format!(
                    "the pre-release part is empty: {value}"
                )));
            }
            (core, pre)
        }
        None => (core, ""),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return Err(UpdateError::InvalidVersion(format!(
            "expected major.minor.patch, got {value}"
        )));
    }
    let major = parse_number(parts[0], "major")?;
    let minor = parse_number(parts[1], "minor")?;
    let patch = parse_number(parts[2], "patch")?;

    if !pre.is_empty() {
        validate_identifiers(pre, "pre-release")?;
    }
    if !build.is_empty() {
        validate_identifiers(build, "build")?;
    }

    Ok(Version {
        major,
        minor,
        patch,
        pre: if pre.is_empty() {
            None
        } else {
            Some(pre.to_owned())
        },
        build: if build.is_empty() {
            None
        } else {
            Some(build.to_owned())
        },
    })
}

/// Parse a number of a version.
///
/// # Errors
/// Returns [`UpdateError::InvalidVersion`] when the number is not a decimal
/// number without leading zeros.
fn parse_number(value: &str, part: &str) -> Result<u64, UpdateError> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(UpdateError::InvalidVersion(format!(
            "invalid {part}: {value}"
        )));
    }
    if value.len() > 1 && value.starts_with('0') {
        return Err(UpdateError::InvalidVersion(format!(
            "the {part} number must not have leading zeros: {value}"
        )));
    }
    value
        .parse::<u64>()
        .map_err(|_| UpdateError::InvalidVersion(format!("invalid {part}: {value}")))
}

/// Check the identifiers of a pre-release or build part.
///
/// # Errors
/// Returns [`UpdateError::InvalidVersion`] when an identifier is empty or
/// contains characters that semver does not allow.
fn validate_identifiers(value: &str, part: &str) -> Result<(), UpdateError> {
    for identifier in value.split('.') {
        if identifier.is_empty() {
            return Err(UpdateError::InvalidVersion(format!(
                "the {part} part has an empty identifier: {value}"
            )));
        }
        if !identifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(UpdateError::InvalidVersion(format!(
                "the {part} part has an invalid identifier: {identifier}"
            )));
        }
        if identifier.bytes().all(|byte| byte.is_ascii_digit())
            && identifier.len() > 1
            && identifier.starts_with('0')
        {
            return Err(UpdateError::InvalidVersion(format!(
                "the {part} part has a number with leading zeros: {identifier}"
            )));
        }
    }
    Ok(())
}

impl Version {
    /// Format as a semver string.
    #[must_use]
    pub fn to_string(self: &Version) -> String {
        let mut s = format!("{}.{}.{}", self.major, self.minor, self.patch);
        if let Some(pre) = &self.pre {
            s.push('-');
            s.push_str(pre);
        }
        if let Some(build) = &self.build {
            s.push('+');
            s.push_str(build);
        }
        s
    }
}

impl fmt::Display for Version {
    fn fmt(self: &Version, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.to_string())
    }
}

impl fmt::Display for ReleaseChannel {
    fn fmt(self: &ReleaseChannel, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stable => write!(formatter, "stable"),
            Self::Beta => write!(formatter, "beta"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_metadata() -> ReleaseMetadata {
        ReleaseMetadata {
            version: Version {
                major: 0,
                minor: 2,
                patch: 0,
                pre: None,
                build: None,
            },
            channel: ReleaseChannel::Stable,
            manifest_url: "https://cdn.example.instant/objects/launcher-0.2.0.zip".to_owned(),
            size: 10_485_760,
            sha256: "a".repeat(64),
            release_notes_url: Some("https://cdn.example.instant/notes-0.2.0.md".to_owned()),
            min_supported_version: Some(Version {
                major: 0,
                minor: 1,
                patch: 0,
                pre: None,
                build: None,
            }),
            signature: None,
        }
    }

    #[test]
    fn parse_version_valid() {
        let v = parse_version("1.2.3").expect("valid version");
        assert_eq!(v.major, 1);
        assert_eq!(v.minor, 2);
        assert_eq!(v.patch, 3);
        assert_eq!(v.to_string(), "1.2.3");
    }

    #[test]
    fn parse_version_with_pre() {
        let v = parse_version("1.2.3-beta.1").expect("valid version");
        assert_eq!(v.pre.as_deref(), Some("beta.1"));
        assert_eq!(v.to_string(), "1.2.3-beta.1");
    }

    #[test]
    fn parse_version_with_build() {
        let v = parse_version("1.2.3+build.456").expect("valid version");
        assert_eq!(v.build.as_deref(), Some("build.456"));
        assert_eq!(v.to_string(), "1.2.3+build.456");
    }

    #[test]
    fn parse_version_invalid() {
        let err = parse_version("1.2").expect_err("invalid version");
        assert!(matches!(err, UpdateError::InvalidVersion { .. }));
    }

    #[test]
    fn version_ordering() {
        let v1 = parse_version("1.0.0").expect("valid");
        let v2 = parse_version("1.0.1").expect("valid");
        let v3 = parse_version("1.1.0").expect("valid");
        assert!(v1 < v2);
        assert!(v2 < v3);
        assert!(v1 < v3);
    }

    #[test]
    fn a_pre_release_is_older_than_the_release() {
        let release = parse_version("1.0.0").expect("valid");
        let pre = parse_version("1.0.0-alpha").expect("valid");
        assert!(pre < release, "a pre-release must be older");
        assert!(release > pre, "the release must be newer");
    }

    #[test]
    fn pre_release_identifiers_follow_the_semver_rules() {
        let alpha = parse_version("1.0.0-alpha").expect("valid");
        let alpha_one = parse_version("1.0.0-alpha.1").expect("valid");
        let beta = parse_version("1.0.0-beta").expect("valid");
        let beta_two = parse_version("1.0.0-beta.2").expect("valid");
        let beta_ten = parse_version("1.0.0-beta.10").expect("valid");

        assert!(alpha < alpha_one, "more identifiers mean a newer version");
        assert!(alpha_one < beta, "letters are compared alphabetically");
        assert!(
            beta_two < beta_ten,
            "numeric identifiers are compared as numbers"
        );
    }

    #[test]
    fn the_build_metadata_does_not_change_the_precedence() {
        let plain = parse_version("1.0.0").expect("valid");
        let built = parse_version("1.0.0+build.7").expect("valid");
        assert_eq!(
            plain, built,
            "the build metadata is not part of the precedence"
        );
        assert!(plain >= built && built >= plain);
    }

    #[test]
    fn parse_version_with_pre_and_build() {
        let v = parse_version("1.2.3-alpha.1+build.456").expect("valid version");
        assert_eq!(v.pre.as_deref(), Some("alpha.1"));
        assert_eq!(v.build.as_deref(), Some("build.456"));
        assert_eq!(v.to_string(), "1.2.3-alpha.1+build.456");
    }

    #[test]
    fn a_hyphen_inside_the_build_metadata_is_not_a_pre_release() {
        let v = parse_version("1.2.3+build-with-hyphen").expect("valid version");
        assert_eq!(v.pre, None, "the build metadata is not a pre-release");
        assert_eq!(v.build.as_deref(), Some("build-with-hyphen"));
        assert_eq!(v.to_string(), "1.2.3+build-with-hyphen");
    }

    #[test]
    fn rejects_versions_that_are_not_valid_semver() {
        for value in [
            "1.2",
            "1.2.3-../../outside",
            "1.2.3-beta..1",
            "1.2.3+build/1",
            "01.2.3",
            "1.2.3-01",
            "1.2.3 ",
            " 1.2.3",
            "1.2.3-",
            "1.2.3+",
            "1.2.3-alpha+",
        ] {
            assert!(
                parse_version(value).is_err(),
                "{value} must not be accepted"
            );
        }
    }

    #[test]
    fn numeric_pre_release_identifiers_are_compared_as_numbers() {
        let small = parse_version("1.0.0-99999999999999999999").expect("valid");
        let large = parse_version("1.0.0-100000000000000000000").expect("valid");

        assert!(
            small < large,
            "numbers that do not fit into a machine number must keep their order"
        );
    }

    #[test]
    fn a_release_that_only_differs_in_the_build_metadata_is_not_an_update() {
        let current = parse_version("1.2.3+build.1").expect("valid");
        let mut metadata = make_metadata();
        metadata.version = parse_version("1.2.3+build.2").expect("valid");
        let (signing_key, verify_key) =
            SigningKeyHandle::generate("update-key-1").expect("generate key");
        sign_release_metadata(&mut metadata, &signing_key).expect("sign");

        let checker = UpdateChecker::new(Some(verify_key));
        let status = checker
            .check_update(&current, &metadata)
            .expect("the check must succeed");
        assert!(
            matches!(status, UpdateStatus::UpToDate),
            "a build-only release is not an update: {status:?}"
        );
    }

    #[test]
    fn sign_and_verify_metadata() {
        let mut metadata = make_metadata();
        let (signing_key, verify_key) =
            SigningKeyHandle::generate("update-key-1").expect("generate key");

        sign_release_metadata(&mut metadata, &signing_key).expect("sign");
        assert!(metadata.signature.is_some());

        let checker = UpdateChecker::new(Some(verify_key));
        let status = checker.check_update(
            &Version {
                major: 0,
                minor: 1,
                patch: 0,
                pre: None,
                build: None,
            },
            &metadata,
        );
        assert!(matches!(status, Ok(UpdateStatus::UpdateAvailable { .. })));
    }

    #[test]
    fn verify_rejects_unsigned_metadata() {
        let metadata = make_metadata();
        let (_signing_key, verify_key) =
            SigningKeyHandle::generate("update-key-1").expect("generate key");
        let checker = UpdateChecker::new(Some(verify_key));

        let err = checker
            .check_update(
                &Version {
                    major: 0,
                    minor: 0,
                    patch: 0,
                    pre: None,
                    build: None,
                },
                &metadata,
            )
            .expect_err("should reject unsigned metadata");
        assert!(matches!(err, UpdateError::Signature { .. }));
    }

    #[test]
    fn verify_rejects_tampered_metadata() {
        let mut metadata = make_metadata();
        let (signing_key, verify_key) =
            SigningKeyHandle::generate("update-key-1").expect("generate key");

        sign_release_metadata(&mut metadata, &signing_key).expect("sign");

        // Tamper: change the version
        metadata.version.minor += 1;

        let checker = UpdateChecker::new(Some(verify_key));
        let err = checker
            .check_update(
                &Version {
                    major: 0,
                    minor: 0,
                    patch: 0,
                    pre: None,
                    build: None,
                },
                &metadata,
            )
            .expect_err("should reject tampered metadata");
        assert!(matches!(err, UpdateError::InvalidSignature { .. }));
    }

    #[test]
    fn update_not_available_when_current_newer() {
        let mut metadata = make_metadata();
        let (signing_key, verify_key) =
            SigningKeyHandle::generate("update-key-1").expect("generate key");
        sign_release_metadata(&mut metadata, &signing_key).expect("sign");

        let checker = UpdateChecker::new(Some(verify_key));
        let status = checker.check_update(
            &Version {
                major: 0,
                minor: 3,
                patch: 0,
                pre: None,
                build: None,
            },
            &metadata,
        );
        assert!(matches!(status, Ok(UpdateStatus::UpToDate)));
    }

    #[test]
    fn update_not_available_when_below_min_supported() {
        let mut metadata = make_metadata();
        metadata.min_supported_version = Some(Version {
            major: 0,
            minor: 5,
            patch: 0,
            pre: None,
            build: None,
        });
        let (signing_key, verify_key) =
            SigningKeyHandle::generate("update-key-1").expect("generate key");
        sign_release_metadata(&mut metadata, &signing_key).expect("sign");

        let checker = UpdateChecker::new(Some(verify_key));
        let err = checker
            .check_update(
                &Version {
                    major: 0,
                    minor: 1,
                    patch: 0,
                    pre: None,
                    build: None,
                },
                &metadata,
            )
            .expect_err("should reject below min supported");
        assert!(matches!(err, UpdateError::InvalidVersion { .. }));
    }

    #[test]
    fn channel_not_allowed() {
        let mut metadata = make_metadata();
        metadata.channel = ReleaseChannel::Beta;
        let (signing_key, verify_key) =
            SigningKeyHandle::generate("update-key-1").expect("generate key");
        sign_release_metadata(&mut metadata, &signing_key).expect("sign");

        let mut checker = UpdateChecker::new(Some(verify_key));
        checker.set_allowed_channels(vec![ReleaseChannel::Stable]);

        let err = checker
            .check_update(
                &Version {
                    major: 0,
                    minor: 0,
                    patch: 0,
                    pre: None,
                    build: None,
                },
                &metadata,
            )
            .expect_err("should reject beta channel");
        assert!(matches!(err, UpdateError::UnsupportedChannel { .. }));
    }

    #[test]
    fn trusted_keys_accept_metadata_signed_by_any_trusted_key() {
        let (_old_signing, old_verification) =
            SigningKeyHandle::generate("release-key-1").expect("old key");
        let (new_signing, new_verification) =
            SigningKeyHandle::generate("release-key-2").expect("new key");
        let trusted = VerificationKeySet::from_keys(vec![old_verification, new_verification])
            .expect("trusted set");

        let mut metadata = make_metadata();
        sign_release_metadata(&mut metadata, &new_signing).expect("sign");

        let checker = UpdateChecker::with_trusted_keys(trusted);
        assert!(
            checker.verify_signature(&metadata).is_ok(),
            "a signature by the new trusted key must be accepted"
        );
    }

    #[test]
    fn trusted_keys_reject_a_signature_by_an_untrusted_key() {
        let (_old_signing, old_verification) =
            SigningKeyHandle::generate("release-key-1").expect("old key");
        let (foreign_signing, _foreign_verification) =
            SigningKeyHandle::generate("release-key-9").expect("foreign key");
        let trusted = VerificationKeySet::from_key(old_verification);

        let mut metadata = make_metadata();
        sign_release_metadata(&mut metadata, &foreign_signing).expect("sign");

        let checker = UpdateChecker::with_trusted_keys(trusted);
        let error = checker
            .verify_signature(&metadata)
            .expect_err("an untrusted key must be rejected");
        assert!(
            matches!(error, UpdateError::InvalidSignature(_)),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn a_known_key_id_with_a_foreign_signature_is_rejected() {
        let (_trusted_signing, trusted_verification) =
            SigningKeyHandle::generate("release-key-1").expect("trusted key");
        let (foreign_signing, _foreign_verification) =
            SigningKeyHandle::generate("release-key-2").expect("foreign key");
        let trusted = VerificationKeySet::from_key(trusted_verification);

        let mut metadata = make_metadata();
        sign_release_metadata(&mut metadata, &foreign_signing).expect("sign");
        if let Some(signature) = metadata.signature.as_mut() {
            signature.key_id = "release-key-1".to_owned();
        }

        let checker = UpdateChecker::with_trusted_keys(trusted);
        let error = checker
            .verify_signature(&metadata)
            .expect_err("the signature must not verify with the trusted key");
        assert!(
            matches!(error, UpdateError::InvalidSignature(_)),
            "unexpected error: {error}"
        );
    }
}
