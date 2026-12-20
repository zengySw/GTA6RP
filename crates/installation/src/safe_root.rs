//! Filesystem operations confined to a canonicalised managed root.

use core::fmt;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use gta6rp_domain::path::{RelativePath, join_under};
use serde::Deserialize;
use sha2::{Digest, Sha256};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A directory that the launcher owns. Every path resolved through it stays
/// inside the directory unless a filesystem link would escape it.
#[derive(Clone, Debug)]
pub struct SafeRoot {
    root: PathBuf,
}

impl SafeRoot {
    /// Canonicalise and verify a user-selected installation directory.
    ///
    /// # Errors
    /// Returns [`InstallError::RootNotFound`] when the path does not exist,
    /// [`InstallError::RootNotDirectory`] when it is not a directory, and
    /// [`InstallError::PermissionDenied`] or [`InstallError::Io`] for other
    /// filesystem failures.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, InstallError> {
        let requested = path.as_ref();
        let root = match fs::canonicalize(requested) {
            Ok(root) => root,
            Err(error) => {
                return Err(match error {
                    error if error.kind() == io::ErrorKind::NotFound => {
                        InstallError::RootNotFound(requested.to_path_buf())
                    }
                    error => io_error(requested, error),
                });
            }
        };
        if !root.is_dir() {
            return Err(InstallError::RootNotDirectory(requested.to_path_buf()));
        }
        Ok(Self { root })
    }

    /// The canonical root directory.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolve a validated relative path to an absolute path inside the root.
    ///
    /// # Errors
    /// Returns [`InstallError::EscapesRoot`] if the resolved path leaves the
    /// root, [`InstallError::SymlinkDetected`] if any existing component is a
    /// symbolic link, or an I/O error when a component cannot be inspected.
    pub fn resolve(&self, relative: &RelativePath) -> Result<PathBuf, InstallError> {
        let target = join_under(&self.root, relative)
            .map_err(|_| InstallError::EscapesRoot(self.root.join(relative.as_str())))?;
        self.reject_symlink_components(&target)?;
        Ok(target)
    }

    /// Create a directory (and missing parents) inside the root.
    ///
    /// # Errors
    /// Propagates resolution failures and directory-creation I/O errors.
    pub fn create_dir_all(&self, relative: &RelativePath) -> Result<PathBuf, InstallError> {
        let target = self.resolve(relative)?;
        fs::create_dir_all(&target).map_err(|error| io_error(&target, error))?;
        Ok(target)
    }

    /// Read a file inside the root.
    ///
    /// # Errors
    /// Returns [`InstallError::NotFound`] when the file is missing, and
    /// propagates resolution and read errors otherwise.
    pub fn read(&self, relative: &RelativePath) -> Result<Vec<u8>, InstallError> {
        let target = self.resolve(relative)?;
        fs::read(&target).map_err(|error| io_error(&target, error))
    }

    /// Whether a regular file already exists at the resolved path.
    ///
    /// # Errors
    /// Propagates resolution failures.
    pub fn exists(&self, relative: &RelativePath) -> Result<bool, InstallError> {
        let target = self.resolve(relative)?;
        Ok(target.is_file())
    }

    /// Write a complete file atomically.
    ///
    /// The bytes are written to a temporary file in the destination directory,
    /// flushed to disk, then renamed over the final name. The temporary file is
    /// removed if any step fails.
    ///
    /// # Errors
    /// Returns [`InstallError::SymlinkDetected`] for a linked target or
    /// ancestor, and propagates resolution and I/O errors.
    pub fn write_atomic(
        &self,
        relative: &RelativePath,
        data: &[u8],
    ) -> Result<PathBuf, InstallError> {
        let target = self.resolve(relative)?;
        let Some(parent) = target.parent() else {
            return Err(InstallError::EscapesRoot(target));
        };
        fs::create_dir_all(parent).map_err(|error| io_error(parent, error))?;

        let temporary = temporary_path(parent);
        let guard = TempGuard::new(temporary.clone());

        let mut file = File::create(&temporary).map_err(|error| io_error(&temporary, error))?;
        file.write_all(data)
            .map_err(|error| io_error(&temporary, error))?;
        file.sync_all()
            .map_err(|error| io_error(&temporary, error))?;
        drop(file);

        replace_file(&temporary, &target)?;
        guard.disarm();
        Ok(target)
    }
}

impl SafeRoot {
    /// Recursively collect all regular files under a directory, recording their
    /// relative paths from the root.
    fn collect_local_files(
        self: &SafeRoot,
        dir: &Path,
        files: &mut HashSet<RelativePath>,
    ) -> Result<(), InstallError> {
        for entry in fs::read_dir(dir).map_err(|error| io_error(dir, error))? {
            let entry = entry.map_err(|error| io_error(dir, error))?;
            let path = entry.path();
            let metadata = entry.metadata().map_err(|error| io_error(&path, error))?;
            if metadata.is_dir() {
                self.collect_local_files(&path, files)?;
            } else if metadata.is_file()
                && let Ok(rel) = path.strip_prefix(&self.root)
            {
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if let Ok(rel_path) = RelativePath::parse(&rel_str) {
                    files.insert(rel_path);
                }
            }
        }
        Ok(())
    }

    /// Compute an install plan by comparing a manifest against the local
    /// filesystem.
    ///
    /// For each file in the manifest, checks whether it exists locally with
    /// the correct size and SHA-256 digest. Files missing locally or with
    /// mismatched size/digest are marked for download. Files present locally
    /// but not in the manifest are reported as extra.
    ///
    /// # Errors
    /// Returns [`InstallError::Io`] if a local file cannot be read.
    pub fn compute_install_plan(
        self: &SafeRoot,
        manifest: &gta6rp_manifest_engine::Manifest,
    ) -> Result<InstallPlan, InstallError> {
        let mut actions = Vec::new();
        let mut extra_files = Vec::new();
        let mut total_download_size: u64 = 0;
        let mut total_action_count: u64 = 0;

        // Collect all locally existing files under the root.
        let mut local_files: std::collections::HashSet<RelativePath> =
            std::collections::HashSet::new();
        self.collect_local_files(&self.root, &mut local_files)?;

        for manifest_file in &manifest.files {
            let path = &manifest_file.path;
            let target = self.resolve(path)?;

            let action = if let Ok(metadata) = fs::metadata(&target) {
                if metadata.is_file() && metadata.len() != manifest_file.size {
                    // Size mismatch - re-download
                    total_download_size += manifest_file.size;
                    total_action_count += 1;
                    InstallAction::ReDownload
                } else if metadata.is_file() {
                    // Size matches - verify hash
                    let actual_data =
                        fs::read(&target).map_err(|error| io_error(&target, error))?;
                    let actual_hash = Sha256::digest(&actual_data);
                    let actual_hash_hex = hex::encode(actual_hash);
                    if actual_hash_hex == manifest_file.sha256.as_str() {
                        // Matches - skip
                        InstallAction::Skip
                    } else {
                        // Hash mismatch - re-download
                        total_download_size += manifest_file.size;
                        total_action_count += 1;
                        InstallAction::ReDownload
                    }
                } else {
                    // Not a regular file - download
                    total_download_size += manifest_file.size;
                    total_action_count += 1;
                    InstallAction::Download
                }
            } else {
                // File doesn't exist - download
                total_download_size += manifest_file.size;
                total_action_count += 1;
                InstallAction::Download
            };

            local_files.remove(path);
            actions.push(InstallPlanEntry {
                path: path.clone(),
                action,
                expected_size: manifest_file.size,
                expected_sha256: manifest_file.sha256.as_str().to_owned(),
                url: manifest_file.download.url.as_str().to_owned(),
            });
        }

        // Remaining local files are extra (not in manifest)
        for path in local_files {
            extra_files.push(path);
        }

        Ok(InstallPlan {
            actions,
            extra_files,
            total_download_size,
            total_action_count,
        })
    }

    fn reject_symlink_components(&self, target: &Path) -> Result<(), InstallError> {
        let relative = target
            .strip_prefix(&self.root)
            .map_err(|_| InstallError::EscapesRoot(target.to_path_buf()))?;

        let mut cursor = self.root.clone();
        for component in relative.components() {
            cursor.push(component);
            match fs::symlink_metadata(&cursor) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    return Err(InstallError::SymlinkDetected(cursor));
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => break,
                Err(error) => return Err(io_error(&cursor, error)),
            }
        }
        Ok(())
    }
}

fn temporary_path(parent: &Path) -> PathBuf {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    parent.join(format!(".gta6rp-tmp-{}-{nanos}-{counter}", process::id()))
}

/// Copy a file into place without leaving a partially written file.
///
/// The copy goes to a temporary file in the target directory that is renamed
/// into place, so the target never holds a partially written file. A failed
/// copy removes the temporary file, so the target keeps its previous content
/// and a later attempt does not mistake a partial copy for a complete one.
pub(crate) fn copy_file_atomic(source: &Path, target: &Path) -> Result<(), InstallError> {
    copy_file_checked(source, target, None)
}

/// Copy a file into place and check the content of the copy before it is
/// renamed into place.
///
/// The digest is computed from the temporary copy, so the bytes that end up
/// under the final name are the bytes that were checked. A source that changes
/// between a previous check and the copy is detected, and a copy that does not
/// match its digest is never installed.
pub(crate) fn copy_file_checked(
    source: &Path,
    target: &Path,
    expected_sha256: Option<&str>,
) -> Result<(), InstallError> {
    let parent = target
        .parent()
        .ok_or_else(|| InstallError::EscapesRoot(target.to_path_buf()))?;
    let temporary = temporary_path(parent);
    let guard = TempGuard::new(temporary.clone());
    fs::copy(source, &temporary).map_err(|error| io_error(source, error))?;
    // The source may change while it is copied: a copy of a different size is
    // not the file that was asked for.
    let copied = fs::metadata(&temporary).map_err(|error| io_error(&temporary, error))?;
    let original = fs::metadata(source).map_err(|error| io_error(source, error))?;
    if copied.len() != original.len() {
        return Err(InstallError::Io {
            path: source.to_path_buf(),
            source: io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "the file changed while it was copied: {} bytes instead of {}",
                    copied.len(),
                    original.len()
                ),
            ),
        });
    }
    if let Some(expected) = expected_sha256 {
        let actual = sha256_of(&temporary)?;
        if actual != expected {
            return Err(InstallError::Io {
                path: source.to_path_buf(),
                source: io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("the copy does not match its digest: {actual} instead of {expected}"),
                ),
            });
        }
    }
    replace_file(&temporary, target)?;
    guard.disarm();
    Ok(())
}

/// The SHA-256 digest of a file.
///
/// The file is read in parts, so a large file does not need a buffer for the
/// whole content.
///
/// # Errors
/// Returns [`InstallError::Io`] when the file cannot be read.
pub(crate) fn sha256_of(path: &Path) -> Result<String, InstallError> {
    let mut file = File::open(path).map_err(|error| io_error(path, error))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| io_error(path, error))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub(crate) fn replace_file(source: &Path, target: &Path) -> Result<(), InstallError> {
    match fs::rename(source, target) {
        Ok(()) => Ok(()),
        // On Windows a rename cannot replace an existing file. Fall back to an
        // explicit removal, which is not atomic but still ends with a complete
        // file under the final name.
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::AlreadyExists | io::ErrorKind::PermissionDenied
            ) && target.is_file() =>
        {
            fs::remove_file(target).map_err(|error| io_error(target, error))?;
            fs::rename(source, target).map_err(|error| io_error(target, error))
        }
        Err(error) => Err(io_error(target, error)),
    }
}

/// Removes the temporary file on drop unless disarmed after a successful
/// rename.
struct TempGuard {
    path: Option<PathBuf>,
}

impl TempGuard {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    fn disarm(mut self) {
        self.path = None;
    }
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = fs::remove_file(path);
        }
    }
}

pub(crate) fn io_error(path: impl AsRef<Path>, error: io::Error) -> InstallError {
    let path = path.as_ref().to_path_buf();
    match error.kind() {
        io::ErrorKind::NotFound => InstallError::NotFound(path),
        io::ErrorKind::PermissionDenied => InstallError::PermissionDenied(path),
        _ => InstallError::Io {
            path,
            source: error,
        },
    }
}

/// Information about available disk space on a filesystem.
#[derive(Clone, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub struct FreeSpaceInfo {
    /// Total space on the filesystem, in bytes.
    pub total_bytes: u64,
    /// Space available to the current user, in bytes.
    pub available_bytes: u64,
}

#[cfg(unix)]
#[allow(unsafe_code)]
#[allow(dead_code)]
fn query_free_space(path: &Path) -> Result<(u64, u64), io::Error> {
    use libc::statvfs;

    let mut vfs: statvfs = unsafe { std::mem::zeroed() };
    let c_path = std::ffi::CString::new(path.to_string_lossy().as_ref())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid path"))?;
    let result = unsafe { statvfs(c_path.as_ptr(), &raw mut vfs) };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    // f_bsize * f_bavail = available bytes for unprivileged user
    // f_bsize * f_blocks = total bytes
    let block_size = vfs.f_bsize as u64;
    let total_bytes = vfs
        .f_blocks
        .checked_mul(block_size)
        .ok_or_else(|| io::Error::other("total bytes overflow"))?;
    let available_bytes = vfs
        .f_bavail
        .checked_mul(block_size)
        .ok_or_else(|| io::Error::other("available bytes overflow"))?;
    Ok((total_bytes, available_bytes))
}

#[cfg(windows)]
#[allow(unsafe_code)]
#[allow(dead_code)]
fn query_free_space(path: &Path) -> Result<(u64, u64), io::Error> {
    use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::PCWSTR};

    let wide_path: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut free_bytes_available: u64 = 0;
    let mut total_number_of_bytes: u64 = 0;
    let mut total_number_of_free_bytes: u64 = 0;

    // SAFETY: `wide_path` is NUL-terminated and outlives the call, and the
    // three out pointers refer to live local variables.
    unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(wide_path.as_ptr()),
            Some(&raw mut free_bytes_available),
            Some(&raw mut total_number_of_bytes),
            Some(&raw mut total_number_of_free_bytes),
        )
    }
    .map_err(io::Error::from)?;

    Ok((total_number_of_bytes, free_bytes_available))
}

#[cfg(not(any(unix, windows)))]
fn query_free_space(_path: &Path) -> Result<(u64, u64), io::Error> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "platform not supported for free space query",
    ))
}

/// Query available free space on the filesystem containing `path`.
///
/// # Errors
/// Returns [`InstallError::Io`] when the filesystem space cannot be queried.
#[allow(dead_code)]
pub fn free_space_info(path: &Path) -> Result<FreeSpaceInfo, InstallError> {
    let (total_bytes, available_bytes) =
        query_free_space(path).map_err(|error| io_error(path, error))?;
    Ok(FreeSpaceInfo {
        total_bytes,
        available_bytes,
    })
}

/// Check whether there is enough free space for `required_bytes`.
///
/// # Errors
/// Returns [`InstallError::Io`] when the filesystem space cannot be queried,
/// or [`InstallError::InsufficientSpace`] when there is not enough free space.
#[allow(dead_code)]
pub fn ensure_free_space(path: &Path, required_bytes: u64) -> Result<FreeSpaceInfo, InstallError> {
    let info = free_space_info(path)?;
    if info.available_bytes < required_bytes {
        return Err(InstallError::InsufficientSpace {
            available: info.available_bytes,
            required: required_bytes,
        });
    }
    Ok(info)
}

/// A failure while resolving or writing inside a [`SafeRoot`].
#[derive(Debug)]
pub enum InstallError {
    RootNotFound(PathBuf),
    RootNotDirectory(PathBuf),
    EscapesRoot(PathBuf),
    SymlinkDetected(PathBuf),
    NotFound(PathBuf),
    PermissionDenied(PathBuf),
    Io { path: PathBuf, source: io::Error },
    InsufficientSpace { available: u64, required: u64 },
}

impl fmt::Display for InstallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RootNotFound(path) => {
                write!(
                    formatter,
                    "installation root {} does not exist",
                    path.display()
                )
            }
            Self::RootNotDirectory(path) => {
                write!(
                    formatter,
                    "installation root {} is not a directory",
                    path.display()
                )
            }
            Self::EscapesRoot(path) => {
                write!(
                    formatter,
                    "path {} escapes the installation root",
                    path.display()
                )
            }
            Self::SymlinkDetected(path) => {
                write!(formatter, "path {} reaches a symbolic link", path.display())
            }
            Self::NotFound(path) => write!(formatter, "file {} was not found", path.display()),
            Self::PermissionDenied(path) => {
                write!(formatter, "permission denied for {}", path.display())
            }
            Self::Io { path, source } => {
                write!(formatter, "I/O error for {}: {source}", path.display())
            }
            Self::InsufficientSpace {
                available,
                required,
            } => {
                write!(
                    formatter,
                    "insufficient free space: {available} bytes available, {required} bytes required"
                )
            }
        }
    }
}

impl std::error::Error for InstallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// A single journalled operation for crash recovery.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum JournalEntry {
    /// A file was written at `path` with `size` bytes. The previous content is
    /// kept in the backup area under `backup`, if the file existed before.
    /// `backup_size` is the size of that backup and `backup_sha256` is its
    /// digest, so a truncated or changed backup is detected before it is
    /// restored over the installed file.
    FileWritten {
        path: RelativePath,
        size: u64,
        backup: Option<String>,
        backup_size: Option<u64>,
        backup_sha256: Option<String>,
    },
    /// File at `path` was deleted; the previous content is kept in the backup
    /// area under `backup`.
    FileDeleted { path: RelativePath, backup: String },
}

/// An append-only journal of filesystem operations for crash recovery.
#[derive(Clone, Debug)]
pub struct InstallJournal {
    entries: Vec<JournalEntry>,
    path: PathBuf,
}

impl InstallJournal {
    /// Create a new journal at `path`.
    ///
    /// # Errors
    /// Returns [`InstallError::Io`] when the journal directory cannot be
    /// created.
    pub fn create(path: &Path) -> Result<Self, InstallError> {
        fs::create_dir_all(path.parent().unwrap_or(path)).map_err(|error| io_error(path, error))?;
        Ok(Self {
            entries: Vec::new(),
            path: path.to_path_buf(),
        })
    }

    /// Append an entry to the journal and flush to disk.
    ///
    /// # Errors
    /// Returns [`InstallError::Io`] when the journal cannot be written.
    pub fn append(&mut self, entry: &JournalEntry) -> Result<(), InstallError> {
        self.entries.push(entry.clone());
        self.flush()
    }

    /// Flush all entries to disk as JSON.
    ///
    /// The journal is written to a temporary file and renamed into place, so a
    /// crash never leaves a half-written journal behind.
    fn flush(&self) -> Result<(), InstallError> {
        let json =
            serde_json::to_string_pretty(&self.entries).map_err(|error| InstallError::Io {
                path: self.path.clone(),
                source: io::Error::other(error.to_string()),
            })?;
        let parent = self.path.parent().unwrap_or_else(|| Path::new("."));
        let temporary = temporary_path(parent);
        fs::write(&temporary, json).map_err(|error| io_error(&temporary, error))?;
        replace_file(&temporary, &self.path)
    }

    /// Load a journal from disk.
    ///
    /// # Errors
    /// Returns [`InstallError::Io`] when the journal cannot be read or parsed.
    pub fn load(path: &Path) -> Result<Self, InstallError> {
        let data = fs::read_to_string(path).map_err(|error| io_error(path, error))?;
        let entries: Vec<JournalEntry> =
            serde_json::from_str(&data).map_err(|error| InstallError::Io {
                path: path.to_path_buf(),
                source: io::Error::other(error.to_string()),
            })?;
        Ok(Self {
            entries,
            path: path.to_path_buf(),
        })
    }

    /// The file the journal is stored in.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Number of journaled entries.
    #[must_use]
    pub fn len(self: &InstallJournal) -> usize {
        self.entries.len()
    }

    /// Whether the journal is empty.
    #[must_use]
    pub fn is_empty(self: &InstallJournal) -> bool {
        self.entries.is_empty()
    }

    /// All journaled entries.
    #[must_use]
    pub fn entries(self: &InstallJournal) -> &[JournalEntry] {
        &self.entries
    }
}

impl serde::Serialize for JournalEntry {
    fn serialize<S>(self: &JournalEntry, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        match self {
            JournalEntry::FileWritten {
                path,
                size,
                backup,
                backup_size,
                backup_sha256,
            } => {
                let mut s = serializer.serialize_struct("FileWritten", 6)?;
                s.serialize_field("type", "FileWritten")?;
                s.serialize_field("path", path.as_str())?;
                s.serialize_field("size", size)?;
                s.serialize_field("backup", backup)?;
                s.serialize_field("backup_size", backup_size)?;
                s.serialize_field("backup_sha256", backup_sha256)?;
                s.end()
            }
            JournalEntry::FileDeleted { path, backup } => {
                let mut s = serializer.serialize_struct("FileDeleted", 3)?;
                s.serialize_field("type", "FileDeleted")?;
                s.serialize_field("path", path.as_str())?;
                s.serialize_field("backup", backup)?;
                s.end()
            }
        }
    }
}

impl<'de> serde::Deserialize<'de> for JournalEntry {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::IntoDeserializer;
        #[derive(Deserialize)]
        struct FileWritten {
            #[serde(rename = "type")]
            _type_field: String,
            path: String,
            size: u64,
            backup: Option<String>,
            /// Older journals do not have the size and the digest of the
            /// backup: the checks are skipped for them.
            #[serde(default)]
            backup_size: Option<u64>,
            #[serde(default)]
            backup_sha256: Option<String>,
        }
        #[derive(Deserialize)]
        struct FileDeleted {
            #[serde(rename = "type")]
            _type_field: String,
            path: String,
            backup: String,
        }

        let value = serde_json::Value::deserialize(deserializer)
            .map_err(|e| serde::de::Error::custom(e.to_string()))?;
        let obj = value.as_object().ok_or_else(|| {
            serde::de::Error::invalid_type(serde::de::Unexpected::Map, &"map with 'type' field")
        })?;
        let type_field = obj
            .get("type")
            .and_then(|v| v.as_str())
            .ok_or_else(|| serde::de::Error::missing_field("type"))?;

        match type_field {
            "FileWritten" => {
                let data = FileWritten::deserialize(value.into_deserializer())
                    .map_err(|e| serde::de::Error::custom(e.to_string()))?;
                Ok(JournalEntry::FileWritten {
                    path: RelativePath::parse(&data.path)
                        .map_err(|e| serde::de::Error::custom(e.to_string()))?,
                    size: data.size,
                    backup: data.backup,
                    backup_size: data.backup_size,
                    backup_sha256: data.backup_sha256,
                })
            }
            "FileDeleted" => {
                let data = FileDeleted::deserialize(value.into_deserializer())
                    .map_err(|e| serde::de::Error::custom(e.to_string()))?;
                Ok(JournalEntry::FileDeleted {
                    path: RelativePath::parse(&data.path)
                        .map_err(|e| serde::de::Error::custom(e.to_string()))?,
                    backup: data.backup,
                })
            }
            other => Err(serde::de::Error::unknown_field(
                other,
                &["FileWritten", "FileDeleted"],
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{InstallError, SafeRoot, ensure_free_space, free_space_info};
    use gta6rp_domain::path::RelativePath;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new(tag: &str) -> Self {
            let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "gta6rp-test-{tag}-{}-{counter}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn relative(value: &str) -> RelativePath {
        RelativePath::parse(value).expect("valid relative path")
    }

    #[test]
    fn open_accepts_existing_directory() {
        let directory = TestDir::new("open");
        let root = SafeRoot::open(&directory.path).expect("open root");
        assert_eq!(
            root.root(),
            fs::canonicalize(&directory.path).expect("canonical")
        );
    }

    #[test]
    fn open_rejects_missing_directory() {
        let directory = TestDir::new("missing");
        let missing = directory.path.join("absent");
        assert!(matches!(
            SafeRoot::open(&missing),
            Err(InstallError::RootNotFound(_))
        ));
    }

    #[test]
    fn open_rejects_file() {
        let directory = TestDir::new("file-root");
        let file = directory.path.join("file.bin");
        fs::write(&file, b"data").expect("write file");
        assert!(matches!(
            SafeRoot::open(&file),
            Err(InstallError::RootNotDirectory(_))
        ));
    }

    #[test]
    fn writes_creates_directories_and_content() {
        let directory = TestDir::new("write");
        let root = SafeRoot::open(&directory.path).expect("open root");
        let path = relative("data/nested/example.bin");

        let written = root.write_atomic(&path, b"hello").expect("write");
        assert!(written.starts_with(root.root()));
        assert_eq!(root.read(&path).expect("read"), b"hello");
        assert!(root.exists(&path).expect("exists"));
    }

    #[test]
    fn overwrites_existing_file_completely() {
        let directory = TestDir::new("overwrite");
        let root = SafeRoot::open(&directory.path).expect("open root");
        let path = relative("data/file.bin");

        root.write_atomic(&path, b"first version")
            .expect("first write");
        root.write_atomic(&path, b"second").expect("second write");
        assert_eq!(root.read(&path).expect("read"), b"second");
    }

    #[test]
    fn write_leaves_no_temporary_files() {
        let directory = TestDir::new("temp-cleanup");
        let root = SafeRoot::open(&directory.path).expect("open root");
        root.write_atomic(&relative("data/file.bin"), b"payload")
            .expect("write");

        let data_dir = directory.path.join("data");
        let entries: Vec<String> = fs::read_dir(&data_dir)
            .expect("read data dir")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(entries, vec!["file.bin".to_string()]);
    }

    #[test]
    fn read_missing_file_reports_not_found() {
        let directory = TestDir::new("read-missing");
        let root = SafeRoot::open(&directory.path).expect("open root");
        assert!(matches!(
            root.read(&relative("data/absent.bin")),
            Err(InstallError::NotFound(_))
        ));
        assert!(!root.exists(&relative("data/absent.bin")).expect("exists"));
    }

    #[test]
    fn create_dir_all_creates_nested_directories() {
        let directory = TestDir::new("mkdir");
        let root = SafeRoot::open(&directory.path).expect("open root");
        let created = root
            .create_dir_all(&relative("content/textures"))
            .expect("create dirs");
        assert!(created.is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_ancestor() {
        use std::os::unix::fs::symlink;

        let directory = TestDir::new("symlink");
        let outside = TestDir::new("symlink-outside");
        fs::write(outside.path.join("secret.bin"), b"secret").expect("write secret");
        symlink(&outside.path, directory.path.join("link")).expect("create symlink");

        let root = SafeRoot::open(&directory.path).expect("open root");
        assert!(matches!(
            root.resolve(&relative("link/secret.bin")),
            Err(InstallError::SymlinkDetected(_))
        ));
        assert!(matches!(
            root.write_atomic(&relative("link/secret.bin"), b"overwritten"),
            Err(InstallError::SymlinkDetected(_))
        ));
        assert_eq!(
            fs::read(outside.path.join("secret.bin")).expect("read secret"),
            b"secret"
        );
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_target() {
        use std::os::unix::fs::symlink;

        let directory = TestDir::new("symlink-target");
        let outside = TestDir::new("symlink-target-outside");
        fs::write(outside.path.join("file.bin"), b"outside").expect("write outside");
        symlink(
            outside.path.join("file.bin"),
            directory.path.join("file.bin"),
        )
        .expect("create symlink");

        let root = SafeRoot::open(&directory.path).expect("open root");
        assert!(matches!(
            root.write_atomic(&relative("file.bin"), b"overwritten"),
            Err(InstallError::SymlinkDetected(_))
        ));
        assert_eq!(
            fs::read(outside.path.join("file.bin")).expect("read outside"),
            b"outside"
        );
    }

    #[test]
    fn free_space_info_returns_available_and_total() {
        let directory = TestDir::new("freespace");
        let info = free_space_info(&directory.path).expect("free space info");
        assert!(info.total_bytes > 0);
        assert!(info.available_bytes > 0);
        assert!(info.available_bytes <= info.total_bytes);
    }

    #[test]
    fn ensure_free_space_succeeds_when_enough_space() {
        let directory = TestDir::new("freespace-enough");
        let info = ensure_free_space(&directory.path, 1).expect("enough space");
        assert!(info.available_bytes >= 1);
    }

    #[test]
    fn journal_entry_round_trips_all_fields() {
        use super::JournalEntry;

        let written = JournalEntry::FileWritten {
            path: relative("launcher.exe"),
            size: 3,
            backup: Some("launcher.exe".to_owned()),
            backup_size: Some(11),
            backup_sha256: Some("a".repeat(64)),
        };
        let json = serde_json::to_string(&written).expect("serialize journal entry");
        let decoded: JournalEntry = serde_json::from_str(&json).expect("deserialize journal entry");
        assert_eq!(decoded, written);

        let deleted = JournalEntry::FileDeleted {
            path: relative("launcher.exe"),
            backup: "launcher.exe".to_owned(),
        };
        let json = serde_json::to_string(&deleted).expect("serialize journal entry");
        let decoded: JournalEntry = serde_json::from_str(&json).expect("deserialize journal entry");
        assert_eq!(decoded, deleted);
    }

    #[test]
    fn ensure_free_space_fails_when_not_enough_space() {
        let directory = TestDir::new("freespace-not-enough");
        let result = ensure_free_space(&directory.path, u64::MAX);
        assert!(matches!(
            result,
            Err(InstallError::InsufficientSpace { .. })
        ));
    }
}

/// A single file entry in an install plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InstallAction {
    /// File is missing locally and needs to be downloaded.
    Download,
    /// File exists locally but size or hash differs and needs re-download.
    ReDownload,
    /// File exists locally and matches the manifest; no action needed.
    Skip,
}

/// An install plan entry for a single file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstallPlanEntry {
    /// Relative path of the file.
    pub path: RelativePath,
    /// Action to take for this file.
    pub action: InstallAction,
    /// Expected size from the manifest.
    pub expected_size: u64,
    /// Expected SHA-256 digest from the manifest.
    pub expected_sha256: String,
    /// Download URL from the manifest.
    pub url: String,
}

/// A complete install plan comparing a manifest against the local filesystem.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstallPlan {
    /// Files that need to be downloaded or re-downloaded.
    pub actions: Vec<InstallPlanEntry>,
    /// Files present locally but not in the manifest (orphaned files).
    pub extra_files: Vec<RelativePath>,
    /// Total size of files that need to be downloaded.
    pub total_download_size: u64,
    /// Total number of files that need action (download or re-download).
    pub total_action_count: u64,
}

impl InstallPlan {
    /// Whether the plan has any actions to perform.
    #[must_use]
    pub fn is_empty(self: &InstallPlan) -> bool {
        self.actions.is_empty()
    }

    /// Number of files that need to be downloaded (not skipped).
    #[must_use]
    pub fn download_count(self: &InstallPlan) -> u64 {
        self.actions
            .iter()
            .filter(|a| {
                matches!(
                    a.action,
                    InstallAction::Download | InstallAction::ReDownload
                )
            })
            .count() as u64
    }
}
