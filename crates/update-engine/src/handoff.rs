//! The handoff request that transfers control from the launcher to the
//! updater.
//!
//! The launcher writes the request after it has verified the release
//! signature and the package digest. The updater does not trust the request
//! blindly: it verifies the metadata signature and the package digest again
//! with its own copy of the release verification key, so a modified request
//! cannot make it install an unsigned package.
//!
//! The request carries nothing but the path of the downloaded package and the
//! signed metadata. The installation root and the name of the launcher
//! executable are passed in the environment, which a local process cannot
//! change while the launcher runs, so a modified request cannot move the
//! installation somewhere else or make the updater run another file.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ReleaseMetadata;

/// A request to install a downloaded launcher release.
///
/// The request names the package, but not the installation itself: the updater
/// takes the installation root and the launcher executable name from the
/// environment it was started with.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct UpdateHandoff {
    /// Path of the downloaded release package.
    pub package_path: String,
    /// The signed release metadata the package belongs to.
    pub metadata: ReleaseMetadata,
}

impl UpdateHandoff {
    /// Write the request to a file.
    ///
    /// # Errors
    /// Returns a description of the failure when the request cannot be
    /// serialized or written.
    pub fn write_to(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("cannot serialize the update request: {error}"))?;
        std::fs::write(path, json)
            .map_err(|error| format!("cannot write the update request: {error}"))
    }

    /// Read a request from a file.
    ///
    /// # Errors
    /// Returns a description of the failure when the file cannot be read or
    /// does not contain a valid request.
    pub fn read_from(path: &Path) -> Result<Self, String> {
        let data = std::fs::read(path)
            .map_err(|error| format!("cannot read the update request: {error}"))?;
        serde_json::from_slice(&data)
            .map_err(|error| format!("the update request is not valid: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ReleaseChannel, Version};

    fn metadata() -> ReleaseMetadata {
        ReleaseMetadata {
            version: Version {
                major: 1,
                minor: 2,
                patch: 3,
                pre: None,
                build: None,
            },
            channel: ReleaseChannel::Stable,
            manifest_url: "https://cdn.example.invalid/launcher-1.2.3.zip".to_owned(),
            size: 42,
            sha256: "a".repeat(64),
            release_notes_url: None,
            min_supported_version: None,
            signature: None,
        }
    }

    #[test]
    fn survives_a_json_round_trip() {
        let request = UpdateHandoff {
            package_path: "/state/updates/launcher-1.2.3.zip".to_owned(),
            metadata: metadata(),
        };

        let json = serde_json::to_string(&request).expect("serialize");
        let parsed: UpdateHandoff = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed.metadata, request.metadata);
        assert_eq!(parsed.package_path, request.package_path);
    }

    #[test]
    fn a_request_without_the_package_path_is_rejected() {
        let json = serde_json::json!({
            "metadata": metadata(),
        });
        let error = serde_json::from_value::<UpdateHandoff>(json).expect_err("must reject");
        assert!(error.to_string().contains("package_path"), "{error}");
    }
}
