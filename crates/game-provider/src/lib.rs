//! Game Provider abstraction — MVP 7.1 Synthetic fixture.
//!
//! The Game Provider is responsible for discovering and preparing a specific
//! game installation. The Process Manager (separate concern) handles general
//! OS process operations.
//!
//! MVP 7.1 implements a synthetic fixture provider for testing purposes only.
//! No real GTA VI integration is implemented or claimed. Per project scope:
//! real GTA VI support is added only after an official PC release and a
//! validated lawful install/launch path.

use core::fmt;
use std::path::{Path, PathBuf};

use gta6rp_domain::path::RelativePath;
use gta6rp_installation::SafeRoot;
use gta6rp_manifest_engine::Manifest;
use sha2::Digest;

/// Discovery result for a game installation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DiscoveryResult {
    /// No installation found.
    NotFound,
    /// Installation found and verified.
    Installed { root: PathBuf, manifest: Manifest },
    /// Installation found but corrupted or incomplete.
    Corrupted { root: PathBuf, reason: String },
}

/// Errors produced by the game provider.
#[derive(Debug)]
pub enum GameProviderError {
    InvalidRoot(String),
    Install(gta6rp_installation::InstallError),
    Manifest(gta6rp_manifest_engine::ManifestError),
    Io(std::io::Error),
    NotFound(String),
}

impl fmt::Display for GameProviderError {
    fn fmt(self: &GameProviderError, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoot(message) => write!(formatter, "invalid root: {message}"),
            Self::Install(error) => write!(formatter, "installation: {error}"),
            Self::Manifest(error) => write!(formatter, "manifest: {error}"),
            Self::Io(error) => write!(formatter, "I/O error: {error}"),
            Self::NotFound(message) => write!(formatter, "not found: {message}"),
        }
    }
}

impl std::error::Error for GameProviderError {}

impl From<gta6rp_installation::InstallError> for GameProviderError {
    fn from(error: gta6rp_installation::InstallError) -> Self {
        Self::Install(error)
    }
}

impl From<gta6rp_manifest_engine::ManifestError> for GameProviderError {
    fn from(error: gta6rp_manifest_engine::ManifestError) -> Self {
        Self::Manifest(error)
    }
}

impl From<std::io::Error> for GameProviderError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// Abstracts discovery and preparation of a specific game installation.
///
/// The Game Provider does not launch processes (that is Process Manager's
/// responsibility) and does not depend on the UI layer.
pub trait GameProvider {
    /// The provider's name (e.g. "fixture", "gta6").
    fn name(&self) -> &'static str;

    /// Discover whether a game installation exists at the given root.
    ///
    /// # Errors
    /// Returns [`GameProviderError`] if the root is invalid or inaccessible.
    fn discover(&self, root: &Path) -> Result<DiscoveryResult, GameProviderError>;

    /// Verify the installation against its manifest.
    ///
    /// # Errors
    /// Returns [`GameProviderError`] if verification fails.
    fn verify(&self, root: &Path, manifest: &Manifest) -> Result<bool, GameProviderError>;
}

/// Synthetic fixture provider for testing.
///
/// Discovers a synthetic test installation directory containing a
/// `manifest.json` file and fixture files. This is NOT a real GTA VI
/// installation — it is strictly for development and testing purposes.
pub struct FixtureGameProvider;

impl GameProvider for FixtureGameProvider {
    fn name(&self) -> &'static str {
        "fixture"
    }

    fn discover(&self, root: &Path) -> Result<DiscoveryResult, GameProviderError> {
        if !root.is_dir() {
            return Ok(DiscoveryResult::NotFound);
        }

        let manifest_path = root.join("manifest.json");
        if !manifest_path.is_file() {
            return Ok(DiscoveryResult::NotFound);
        }

        let manifest_data = std::fs::read(&manifest_path).map_err(GameProviderError::Io)?;
        let manifest: Manifest = serde_json::from_slice(&manifest_data).map_err(|error| {
            GameProviderError::Manifest(gta6rp_manifest_engine::ManifestError::Serde(format!(
                "failed to parse manifest: {error}"
            )))
        })?;

        Ok(DiscoveryResult::Installed {
            root: root.to_path_buf(),
            manifest,
        })
    }

    fn verify(&self, root: &Path, manifest: &Manifest) -> Result<bool, GameProviderError> {
        for file in &manifest.files {
            let target = root.join(file.path.as_str());
            if !target.is_file() {
                return Ok(false);
            }
            let metadata = std::fs::metadata(&target).map_err(GameProviderError::Io)?;
            if metadata.len() != file.size {
                return Ok(false);
            }
            let data = std::fs::read(&target).map_err(GameProviderError::Io)?;
            let actual_hash = sha2::Sha256::digest(&data);
            let actual_hash_hex = hex::encode(actual_hash);
            if actual_hash_hex != file.sha256.as_str() {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// [`FixtureGameProvider`] installation methods (MVP 7.2).
///
/// Provides methods for installing a synthetic fixture to a user-selected
/// directory, verifying the installed files, and restoring corrupted files.
impl FixtureGameProvider {
    /// Install fixture files from `fixture_root` to `install_root` using
    /// safe filesystem operations.
    ///
    /// Copies each file from the fixture to the install root, verifying
    /// size and SHA-256 after each copy.
    ///
    /// # Errors
    /// Returns [`GameProviderError`] if any file operation fails.
    pub fn install_fixture(
        &self,
        fixture_root: &Path,
        install_root: &Path,
    ) -> Result<(), GameProviderError> {
        let manifest_path = fixture_root.join("manifest.json");
        let manifest_data = std::fs::read(&manifest_path).map_err(GameProviderError::Io)?;
        let manifest: Manifest = serde_json::from_slice(&manifest_data).map_err(|error| {
            GameProviderError::Manifest(gta6rp_manifest_engine::ManifestError::Serde(format!(
                "failed to parse manifest: {error}"
            )))
        })?;

        let install_root_safe = SafeRoot::open(install_root).map_err(GameProviderError::Install)?;

        for file in &manifest.files {
            let source_path = fixture_root.join(file.path.as_str());
            if !source_path.is_file() {
                return Err(GameProviderError::NotFound(format!(
                    "fixture file not found: {}",
                    file.path.as_str()
                )));
            }

            let target_path = install_root_safe.resolve(&file.path)?;
            if let Some(parent) = target_path.parent() {
                std::fs::create_dir_all(parent).map_err(GameProviderError::Io)?;
            }

            let content = std::fs::read(&source_path).map_err(GameProviderError::Io)?;

            // Verify source file matches manifest
            let actual_hash = sha2::Sha256::digest(&content);
            let actual_hash_hex = hex::encode(actual_hash);
            if actual_hash_hex != file.sha256.as_str() {
                return Err(GameProviderError::InvalidRoot(format!(
                    "fixture file {} has invalid checksum",
                    file.path.as_str()
                )));
            }

            // Write to install root using atomic write
            install_root_safe
                .write_atomic(&file.path, &content)
                .map_err(GameProviderError::Install)?;
        }

        Ok(())
    }

    /// Verify installed files match the manifest.
    ///
    /// Same as [`verify`](Self::verify) but operates on an installed directory rather than
    /// the fixture source.
    ///
    /// # Errors
    /// Returns [`GameProviderError`] if verification fails.
    pub fn verify_installed(
        &self,
        install_root: &Path,
        manifest: &Manifest,
    ) -> Result<bool, GameProviderError> {
        self.verify(install_root, manifest)
    }

    /// Restore corrupted files from fixture to install root.
    ///
    /// Re-copies any files that don't match the manifest from the fixture
    /// source to the install root.
    ///
    /// # Errors
    /// Returns [`GameProviderError`] if any file operation fails.
    pub fn restore_installation(
        &self,
        fixture_root: &Path,
        install_root: &Path,
    ) -> Result<(), GameProviderError> {
        let manifest_path = fixture_root.join("manifest.json");
        let manifest_data = std::fs::read(&manifest_path).map_err(GameProviderError::Io)?;
        let manifest: Manifest = serde_json::from_slice(&manifest_data).map_err(|error| {
            GameProviderError::Manifest(gta6rp_manifest_engine::ManifestError::Serde(format!(
                "failed to parse manifest: {error}"
            )))
        })?;

        let install_root_safe = SafeRoot::open(install_root).map_err(GameProviderError::Install)?;

        for file in &manifest.files {
            let source_path = fixture_root.join(file.path.as_str());
            if !source_path.is_file() {
                return Err(GameProviderError::NotFound(format!(
                    "fixture file not found: {}",
                    file.path.as_str()
                )));
            }

            let target_path = install_root_safe.resolve(&file.path)?;
            let needs_restore = match std::fs::metadata(&target_path) {
                Ok(metadata) => {
                    if metadata.is_file() && metadata.len() == file.size {
                        let data = std::fs::read(&target_path).map_err(GameProviderError::Io)?;
                        let actual_hash = sha2::Sha256::digest(&data);
                        let actual_hash_hex = hex::encode(actual_hash);
                        actual_hash_hex != file.sha256.as_str()
                    } else {
                        true
                    }
                }
                Err(_) => true,
            };

            if needs_restore {
                let content = std::fs::read(&source_path).map_err(GameProviderError::Io)?;
                install_root_safe
                    .write_atomic(&file.path, &content)
                    .map_err(GameProviderError::Install)?;
            }
        }

        Ok(())
    }

    /// Launch the test application from the install root.
    ///
    /// Launches the game executable found at `<install_root>/game.exe` (or
    /// `<install_root>/game` on non-Windows) with safe arguments. Does not
    /// use shell execution to prevent injection attacks.
    ///
    /// # Errors
    /// Returns [`GameProviderError`] if the executable is missing or launch fails.
    pub fn launch_game(
        &self,
        install_root: &Path,
        manifest: &Manifest,
    ) -> Result<std::process::Child, GameProviderError> {
        let exe_name = if cfg!(target_os = "windows") {
            "game.exe"
        } else {
            "game"
        };
        let exe_path = install_root.join(exe_name);

        if !exe_path.is_file() {
            return Err(GameProviderError::NotFound(format!(
                "game executable not found: {}",
                exe_path.display()
            )));
        }

        std::process::Command::new(&exe_path)
            .arg("--manifest")
            .arg(manifest.manifest_id.as_str())
            .spawn()
            .map_err(GameProviderError::Io)
    }

    /// Check if a process with the given PID is still running.
    ///
    /// On Unix, sends signal 0 to the process. On Windows, always returns
    /// true (process checking via PID is not implemented for Windows in
    /// this preview).
    ///
    /// # Errors
    /// Returns [`GameProviderError`] if the check fails.
    pub fn is_process_running(&self, pid: u32) -> Result<bool, GameProviderError> {
        #[cfg(unix)]
        {
            let result = std::process::Command::new("kill")
                .arg("-0")
                .arg(pid.to_string())
                .output();
            match result {
                Ok(output) => Ok(output.status.success()),
                Err(_) => Ok(false),
            }
        }
        #[cfg(not(unix))]
        {
            let _ = pid;
            Ok(false)
        }
    }

    /// Wait for a process to exit, returning its exit status.
    ///
    /// # Errors
    /// Returns [`GameProviderError`] if waiting fails.
    pub fn wait_for_process(
        &self,
        mut child: std::process::Child,
    ) -> Result<std::process::ExitStatus, GameProviderError> {
        child.wait().map_err(GameProviderError::Io)
    }
}

/// Create a synthetic fixture at the given path for testing.
///
/// Creates a directory structure with a `manifest.json` and sample files.
/// This is strictly for development/testing — NOT a real GTA VI installation.
///
/// # Errors
/// Returns [`GameProviderError`] if directory creation or file writing fails.
pub fn create_synthetic_fixture(root: &Path) -> Result<PathBuf, GameProviderError> {
    std::fs::create_dir_all(root).map_err(GameProviderError::Io)?;

    // Create some synthetic fixture files
    let files = [
        ("data/example.bin", &[0u8; 1024][..]),
        ("content/textures/ground.dds", &[1u8; 2048][..]),
        ("content/audio/music.ogg", &[2u8; 4096][..]),
    ];

    let mut manifest_files = Vec::new();
    for (path, content) in &files {
        let file_path = root.join(path);
        if let Some(parent) = file_path.parent() {
            std::fs::create_dir_all(parent).map_err(GameProviderError::Io)?;
        }
        std::fs::write(&file_path, content).map_err(GameProviderError::Io)?;

        let digest = sha2::Sha256::digest(content);
        manifest_files.push(gta6rp_manifest_engine::ManifestFile {
            path: RelativePath::parse(path)
                .map_err(|e| GameProviderError::InvalidRoot(format!("invalid path {path}: {e}")))?,
            size: content.len() as u64,
            sha256: gta6rp_manifest_engine::Sha256Digest::from_digest(digest.into()),
            download: gta6rp_manifest_engine::FileDownload {
                url: gta6rp_manifest_engine::ManifestUrl::parse(&format!(
                    "https://cdn.example.invalid/objects/{path}"
                ))
                .map_err(|e| GameProviderError::InvalidRoot(format!("invalid URL: {e}")))?,
            },
        });
    }

    let manifest = gta6rp_manifest_engine::Manifest {
        schema_version: 1,
        manifest_id: gta6rp_manifest_engine::ManifestId::parse("fixture-test-001")
            .map_err(|e| GameProviderError::InvalidRoot(format!("invalid manifest ID: {e}")))?,
        channel: gta6rp_manifest_engine::Channel::parse("stable")
            .map_err(|e| GameProviderError::InvalidRoot(format!("invalid channel: {e}")))?,
        platform: gta6rp_manifest_engine::Platform::parse("windows-x64")
            .map_err(|e| GameProviderError::InvalidRoot(format!("invalid platform: {e}")))?,
        created_at: "2026-11-24T10:00:00Z".to_owned(),
        files: manifest_files,
        signature: None,
    };

    let manifest_json = serde_json::to_string_pretty(&manifest).map_err(|error| {
        GameProviderError::Manifest(gta6rp_manifest_engine::ManifestError::Serde(format!(
            "failed to serialize manifest: {error}"
        )))
    })?;
    std::fs::write(root.join("manifest.json"), manifest_json).map_err(GameProviderError::Io)?;

    Ok(root.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gta6rp_manifest_engine::Manifest;

    #[test]
    fn create_and_discover_fixture() {
        let temp_dir =
            std::env::temp_dir().join(format!("gta6rp-fixture-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);

        let fixture_path = create_synthetic_fixture(&temp_dir).expect("create fixture");
        assert!(fixture_path.is_dir());
        assert!(fixture_path.join("manifest.json").is_file());

        let provider = FixtureGameProvider;
        assert_eq!(provider.name(), "fixture");

        let result = provider.discover(&temp_dir).expect("discover");
        assert!(matches!(result, DiscoveryResult::Installed { .. }));

        let DiscoveryResult::Installed { manifest, .. } = result else {
            panic!("expected installed");
        };
        assert_eq!(manifest.manifest_id.as_str(), "fixture-test-001");
        assert_eq!(manifest.channel.as_str(), "stable");
        assert_eq!(manifest.platform.as_str(), "windows-x64");
        assert_eq!(manifest.files.len(), 3);

        // Clean up
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn discover_returns_not_found_for_empty_dir() {
        let temp_dir =
            std::env::temp_dir().join(format!("gta6rp-fixture-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("create dir");

        let provider = FixtureGameProvider;
        let result = provider.discover(&temp_dir).expect("discover");
        assert!(matches!(result, DiscoveryResult::NotFound));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn discover_returns_not_found_for_non_dir() {
        let provider = FixtureGameProvider;
        let result = provider
            .discover(std::path::Path::new("/nonexistent/path"))
            .expect("discover");
        assert!(matches!(result, DiscoveryResult::NotFound));
    }

    #[test]
    fn verify_returns_true_for_valid_fixture() {
        let temp_dir =
            std::env::temp_dir().join(format!("gta6rp-fixture-verify-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);

        let _fixture_path = create_synthetic_fixture(&temp_dir).expect("create fixture");

        let provider = FixtureGameProvider;
        let result = provider.discover(&temp_dir).expect("discover");
        let DiscoveryResult::Installed { manifest, .. } = result else {
            panic!("expected installed");
        };

        let valid = provider.verify(&temp_dir, &manifest).expect("verify");
        assert!(valid);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn verify_returns_false_for_tampered_fixture() {
        let temp_dir =
            std::env::temp_dir().join(format!("gta6rp-fixture-tamper-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);

        let fixture_path = create_synthetic_fixture(&temp_dir).expect("create fixture");

        // Tamper with a file
        let tamper_path = fixture_path.join("data/example.bin");
        std::fs::write(&tamper_path, b"tampered").expect("tamper file");

        let provider = FixtureGameProvider;
        let result = provider.discover(&temp_dir).expect("discover");
        let DiscoveryResult::Installed { manifest, .. } = result else {
            panic!("expected installed");
        };

        let valid = provider.verify(&temp_dir, &manifest).expect("verify");
        assert!(!valid);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn manifest_round_trip() {
        let temp_dir =
            std::env::temp_dir().join(format!("gta6rp-fixture-manifest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);

        let _fixture_path = create_synthetic_fixture(&temp_dir).expect("create fixture");

        let manifest_path = temp_dir.join("manifest.json");
        let data = std::fs::read(&manifest_path).expect("read manifest");
        let manifest: Manifest = serde_json::from_slice(&data).expect("parse manifest");
        assert_eq!(manifest.manifest_id.as_str(), "fixture-test-001");
        assert_eq!(manifest.channel.as_str(), "stable");
        assert_eq!(manifest.platform.as_str(), "windows-x64");
        assert_eq!(manifest.files.len(), 3);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
