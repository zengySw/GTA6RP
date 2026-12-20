//! Applying a set of staged files to an installation root.
//!
//! The update flow writes every new file into a staging area first, then
//! installs the staged files into the root. Files that already exist are
//! copied into a backup area before they are replaced, and every step is
//! written to a journal. The journal is what makes a rollback possible: it
//! lists the files that were replaced and where their previous content is
//! kept.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

use gta6rp_domain::path::RelativePath;

use crate::safe_root::{
    InstallError, InstallJournal, JournalEntry, SafeRoot, copy_file_atomic, copy_file_checked,
    io_error, sha256_of,
};

/// The file name prefix of the journal of an update.
pub const JOURNAL_PREFIX: &str = ".gta6rp-journal-";
/// The directory name prefix of the backup area of an update.
pub const BACKUP_PREFIX: &str = ".gta6rp-backup-";
/// The directory name prefix of the staging area of an update.
pub const STAGING_PREFIX: &str = ".gta6rp-staging-";

/// The paths an update uses inside the installation root.
#[derive(Clone, Debug)]
pub struct UpdatePaths {
    /// Directory the package is unpacked into.
    pub staging: PathBuf,
    /// Directory the replaced files are copied into.
    pub backup: PathBuf,
    /// File the operations are journalled in.
    pub journal: PathBuf,
}

/// The paths of an update with the given tag inside `root`.
///
/// The tag must be a safe path component; it is built from the release
/// version by the updater.
#[must_use]
pub fn update_paths(root: &Path, tag: &str) -> UpdatePaths {
    UpdatePaths {
        staging: root.join(format!("{STAGING_PREFIX}{tag}")),
        backup: root.join(format!("{BACKUP_PREFIX}{tag}")),
        journal: root.join(format!("{JOURNAL_PREFIX}{tag}.json")),
    }
}

/// The journals of interrupted updates in the installation root.
///
/// A journal that is still there means that an update did not finish: the
/// files it describes have to be restored before the installation is used
/// again.
///
/// # Errors
/// Returns [`InstallError::Io`] when the root cannot be read.
pub fn pending_journals(root: &Path) -> Result<Vec<PathBuf>, InstallError> {
    let entries = fs::read_dir(root).map_err(|error| io_error(root, error))?;
    let mut journals = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| io_error(root, error))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(JOURNAL_PREFIX) && name.ends_with(".json") {
            journals.push(entry.path());
        }
    }
    journals.sort();
    Ok(journals)
}

/// The backup area that belongs to a journal file.
///
/// # Errors
/// Returns [`InstallError::Io`] when the journal name does not belong to an
/// update.
pub fn backup_for_journal(journal: &Path) -> Result<PathBuf, InstallError> {
    let name = journal
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| InstallError::Io {
            path: journal.to_path_buf(),
            source: io::Error::other("the journal has no usable file name"),
        })?;
    let tag = name
        .strip_prefix(JOURNAL_PREFIX)
        .and_then(|name| name.strip_suffix(".json"))
        .ok_or_else(|| InstallError::Io {
            path: journal.to_path_buf(),
            source: io::Error::other("the journal name does not belong to an update"),
        })?;
    Ok(journal.with_file_name(format!("{BACKUP_PREFIX}{tag}")))
}

/// A file that is ready to be installed.
#[derive(Clone, Debug)]
pub struct StagedFile {
    /// Path of the file relative to the installation root.
    pub path: RelativePath,
    /// Absolute path of the staged file.
    pub source: PathBuf,
}

/// Install staged files into the root.
///
/// Every replaced file is copied into the backup area first, so the journal
/// can restore it. The journal entry is written before the file is replaced:
/// a crash in between leaves a state the rollback can recover from.
///
/// The staged files are copied instead of moved, so the operation can be
/// repeated after a partial failure without losing the source files.
///
/// # Errors
/// Returns [`InstallError`] when a file cannot be backed up, journalled, or
/// written.
pub fn apply_staged_files(
    root: &SafeRoot,
    files: &[StagedFile],
    backup_root: &Path,
    journal: &mut InstallJournal,
) -> Result<(), InstallError> {
    // The latest journal entry per path: a retry reuses the backup and its
    // metadata from the first attempt instead of writing a duplicate entry.
    let mut known: HashMap<String, JournalEntry> = HashMap::new();
    for entry in journal.entries() {
        if let JournalEntry::FileWritten { path, .. } = entry {
            known.insert(path.as_str().to_owned(), entry.clone());
        }
    }

    for file in files {
        let target = root.resolve(&file.path)?;
        let parent = target
            .parent()
            .ok_or_else(|| InstallError::EscapesRoot(target.clone()))?;
        fs::create_dir_all(parent).map_err(|error| io_error(parent, error))?;

        // The journal describes the file that is replaced now: the backup of
        // an earlier attempt holds the content from before the update and must
        // not be replaced with the content of the new version. The latest
        // entry for the path tells whether the file existed before the update.
        let previous = known.get(file.path.as_str());
        let backup = backup_existing(&file.path, &target, backup_root, previous)?;
        // The entry of an earlier attempt already describes the file: the
        // content from before the update is kept by that first entry.
        if previous.is_none() {
            let size = fs::metadata(&file.source)
                .map_err(|error| io_error(&file.source, error))?
                .len();
            let entry = JournalEntry::FileWritten {
                path: file.path.clone(),
                size,
                backup: backup.as_ref().map(|backup| backup.relative.clone()),
                backup_size: backup.as_ref().and_then(|backup| backup.size),
                backup_sha256: backup.as_ref().and_then(|backup| backup.sha256.clone()),
            };
            journal.append(&entry)?;
            known.insert(file.path.as_str().to_owned(), entry);
        }

        install_file(&file.source, &target)?;
    }
    Ok(())
}

/// Restore the files the journal describes to their previous state.
///
/// The entries are processed in reverse order, so the oldest version of a
/// file wins if it was replaced more than once.
///
/// # Errors
/// Returns [`InstallError`] when a file cannot be restored.
pub fn rollback_journal(
    root: &SafeRoot,
    journal: &InstallJournal,
    backup_root: &Path,
) -> Result<(), InstallError> {
    for entry in journal.entries().iter().rev() {
        match entry {
            JournalEntry::FileWritten {
                path,
                backup,
                backup_size,
                backup_sha256,
                ..
            } => {
                let target = root.resolve(path)?;
                match backup {
                    Some(relative) => {
                        let backup_path = backup_root.join(relative);
                        if !backup_path.is_file() {
                            // The file existed before the update, so it has to
                            // be restored from the backup. A missing backup
                            // means the state cannot be restored: the file
                            // must not be deleted, because that would destroy
                            // the installed version.
                            return Err(InstallError::Io {
                                path: backup_path,
                                source: io::Error::new(
                                    io::ErrorKind::NotFound,
                                    "the backup of the replaced file is missing",
                                ),
                            });
                        }
                        check_backup_size(&backup_path, backup_size.as_ref())?;
                        restore_file(&backup_path, &target, backup_sha256.as_deref())?;
                    }
                    None => {
                        // The file did not exist before the update, so it has
                        // to be removed. A file that is locked cannot be
                        // removed: the rollback is not complete then, and the
                        // error must not be hidden.
                        match fs::remove_file(&target) {
                            Ok(()) => {}
                            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                            Err(error) => {
                                return Err(InstallError::Io {
                                    path: target,
                                    source: error,
                                });
                            }
                        }
                    }
                }
            }
            JournalEntry::FileDeleted { path, backup } => {
                let target = root.resolve(path)?;
                let backup_path = backup_root.join(backup);
                if !backup_path.is_file() {
                    // The backup is missing: the state cannot be restored.
                    return Err(InstallError::Io {
                        path: backup_path,
                        source: io::Error::new(
                            io::ErrorKind::NotFound,
                            "the backup of the deleted file is missing",
                        ),
                    });
                }
                restore_file(&backup_path, &target, None)?;
            }
        }
    }
    Ok(())
}

/// The backup of a file that existed before the update.
struct Backup {
    /// The path of the backup relative to the backup area.
    relative: String,
    /// The size of the backup in bytes, when it is known.
    size: Option<u64>,
    /// The digest of the backup, when it was computed for this update.
    sha256: Option<String>,
}

/// Copy the current file into the backup area.
///
/// The backup of a file that an earlier attempt of this update already
/// journalled is reused with the metadata of that journal entry: a repeated
/// apply must not overwrite the original content with the content of a
/// previous attempt, and must not recompute the digest of a backup that was
/// damaged since then (that would make the damaged copy the reference for the
/// rollback). A file that the earlier attempt created is left without a
/// backup, because it did not exist before the update.
///
/// A backup that is not described by the journal is only kept when it holds
/// the content of the file that is replaced now: a backup left behind by an
/// earlier session is not a reference for this update.
///
/// The copy goes to a temporary file that is renamed into place, so a copy
/// that fails halfway never leaves a file under the name of the backup.
fn backup_existing(
    path: &RelativePath,
    target: &Path,
    backup_root: &Path,
    previous: Option<&JournalEntry>,
) -> Result<Option<Backup>, InstallError> {
    if let Some(JournalEntry::FileWritten {
        backup,
        backup_size,
        backup_sha256,
        ..
    }) = previous
    {
        let Some(backup) = backup else {
            return Ok(None);
        };
        let backup_path = backup_root.join(backup);
        if !backup_path.is_file() {
            return Err(InstallError::Io {
                path: backup_path,
                source: io::Error::new(
                    io::ErrorKind::NotFound,
                    "the backup of the replaced file is missing",
                ),
            });
        }
        return Ok(Some(Backup {
            relative: backup.clone(),
            size: *backup_size,
            sha256: backup_sha256.clone(),
        }));
    }
    if !target.is_file() {
        return Ok(None);
    }

    let relative = path.as_str().to_owned();
    let backup_path = backup_root.join(&relative);
    if let Some(parent) = backup_path.parent() {
        fs::create_dir_all(parent).map_err(|error| io_error(parent, error))?;
    }
    // A fresh backup is always written, and an existing one is kept only when
    // it holds the content of the file that is replaced now.
    if !backup_path.is_file() || !same_content(&backup_path, target)? {
        copy_file_atomic(target, &backup_path)?;
    }
    let size = fs::metadata(&backup_path)
        .map_err(|error| io_error(&backup_path, error))?
        .len();
    let sha256 = sha256_of(&backup_path)?;
    Ok(Some(Backup {
        relative,
        size: Some(size),
        sha256: Some(sha256),
    }))
}

/// Whether two files have the same size and the same content.
///
/// # Errors
/// Returns [`InstallError::Io`] when a file cannot be read.
fn same_content(left: &Path, right: &Path) -> Result<bool, InstallError> {
    let left_size = fs::metadata(left)
        .map_err(|error| io_error(left, error))?
        .len();
    let right_size = fs::metadata(right)
        .map_err(|error| io_error(right, error))?
        .len();
    if left_size != right_size {
        return Ok(false);
    }
    Ok(sha256_of(left)? == sha256_of(right)?)
}

/// Check that the backup has the size the journal recorded.
///
/// A backup that is shorter than the file it was copied from is incomplete:
/// restoring it would replace the installed file with a truncated version and
/// the previous version would be lost. The journal of older updates does not
/// have the size, so the check is skipped for them.
///
/// # Errors
/// Returns [`InstallError::Io`] when the size does not match.
fn check_backup_size(backup_path: &Path, expected: Option<&u64>) -> Result<(), InstallError> {
    let Some(expected) = expected else {
        return Ok(());
    };
    let actual = fs::metadata(backup_path)
        .map_err(|error| io_error(backup_path, error))?
        .len();
    if actual != *expected {
        return Err(InstallError::Io {
            path: backup_path.to_path_buf(),
            source: io::Error::new(
                io::ErrorKind::InvalidData,
                format!("the backup is incomplete: {actual} bytes instead of {expected}"),
            ),
        });
    }
    Ok(())
}

/// Copy the staged file over the target file.
///
/// The copy goes to a temporary file in the target directory that is renamed
/// into place, so the target never holds a partially written file.
fn install_file(source: &Path, target: &Path) -> Result<(), InstallError> {
    copy_file_atomic(source, target)
}

/// Copy a backup file back over the target file.
///
/// The copy is verified before it is renamed into place: a backup that was
/// changed or damaged cannot replace the installed file, and a failed restore
/// keeps the installed file and the backup can be used again.
fn restore_file(
    backup: &Path,
    target: &Path,
    expected_sha256: Option<&str>,
) -> Result<(), InstallError> {
    let parent = target
        .parent()
        .ok_or_else(|| InstallError::EscapesRoot(target.to_path_buf()))?;
    fs::create_dir_all(parent).map_err(|error| io_error(parent, error))?;
    copy_file_checked(backup, target, expected_sha256)
}

/// Remove a directory and everything in it, ignoring missing paths.
///
/// # Errors
/// Returns [`InstallError::Io`] when the directory cannot be removed.
pub fn remove_directory(path: &Path) -> Result<(), InstallError> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_error(path, error)),
    }
}

#[cfg(test)]
mod tests {
    use super::{StagedFile, apply_staged_files, remove_directory, rollback_journal};
    use crate::safe_root::{InstallJournal, SafeRoot};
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
                "gta6rp-update-test-{tag}-{}-{counter}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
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
    fn installs_staged_files_and_keeps_a_backup() {
        let directory = TestDir::new("install");
        let root = SafeRoot::open(&directory.path).expect("open root");
        fs::write(directory.path.join("launcher.exe"), b"old").expect("write old file");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("launcher.exe"), b"new").expect("write new file");
        fs::write(staging.join("assets.bin"), b"assets").expect("write new file");

        let files = vec![
            StagedFile {
                path: relative("launcher.exe"),
                source: staging.join("launcher.exe"),
            },
            StagedFile {
                path: relative("assets.bin"),
                source: staging.join("assets.bin"),
            },
        ];

        let backup = directory.path.join("backup");
        let journal_path = directory.path.join("journal.json");
        let mut journal = InstallJournal::create(&journal_path).expect("journal");

        apply_staged_files(&root, &files, &backup, &mut journal).expect("apply");

        assert_eq!(
            fs::read(directory.path.join("launcher.exe")).expect("read"),
            b"new"
        );
        assert_eq!(
            fs::read(directory.path.join("assets.bin")).expect("read"),
            b"assets"
        );
        assert_eq!(
            fs::read(backup.join("launcher.exe")).expect("read backup"),
            b"old"
        );
        assert_eq!(journal.len(), 2);
    }

    #[test]
    fn rollback_restores_the_previous_files() {
        let directory = TestDir::new("rollback");
        let root = SafeRoot::open(&directory.path).expect("open root");
        fs::write(directory.path.join("launcher.exe"), b"old").expect("write old file");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("launcher.exe"), b"new").expect("write new file");
        fs::write(staging.join("assets.bin"), b"assets").expect("write new file");

        let files = vec![
            StagedFile {
                path: relative("launcher.exe"),
                source: staging.join("launcher.exe"),
            },
            StagedFile {
                path: relative("assets.bin"),
                source: staging.join("assets.bin"),
            },
        ];

        let backup = directory.path.join("backup");
        let journal_path = directory.path.join("journal.json");
        let mut journal = InstallJournal::create(&journal_path).expect("journal");
        apply_staged_files(&root, &files, &backup, &mut journal).expect("apply");

        rollback_journal(&root, &journal, &backup).expect("rollback");

        assert_eq!(
            fs::read(directory.path.join("launcher.exe")).expect("read"),
            b"old",
            "the replaced file must be restored"
        );
        assert!(
            !directory.path.join("assets.bin").exists(),
            "a file that did not exist before must be removed"
        );
    }

    #[test]
    fn a_missing_backup_is_an_error_and_the_file_is_kept() {
        let directory = TestDir::new("missing-backup");
        let root = SafeRoot::open(&directory.path).expect("open root");
        fs::write(directory.path.join("launcher.exe"), b"old").expect("write old file");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("launcher.exe"), b"new").expect("write new file");

        let files = vec![StagedFile {
            path: relative("launcher.exe"),
            source: staging.join("launcher.exe"),
        }];

        let backup = directory.path.join("backup");
        let journal_path = directory.path.join("journal.json");
        let mut journal = InstallJournal::create(&journal_path).expect("journal");
        apply_staged_files(&root, &files, &backup, &mut journal).expect("apply");

        // The backup is gone: the state cannot be restored.
        fs::remove_dir_all(&backup).expect("remove backup");

        let error = rollback_journal(&root, &journal, &backup)
            .expect_err("a missing backup must be an error");
        assert!(
            error.to_string().contains("backup"),
            "unexpected error: {error}"
        );
        assert_eq!(
            fs::read(directory.path.join("launcher.exe")).expect("read"),
            b"new",
            "the installed file must not be deleted"
        );
    }

    #[test]
    fn a_corrupted_backup_of_the_same_size_is_an_error() {
        let directory = TestDir::new("corrupted-backup");
        let root = SafeRoot::open(&directory.path).expect("open root");
        fs::write(directory.path.join("launcher.exe"), b"old").expect("write old file");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("launcher.exe"), b"n3w").expect("write new file");

        let files = vec![StagedFile {
            path: relative("launcher.exe"),
            source: staging.join("launcher.exe"),
        }];

        let backup = directory.path.join("backup");
        let journal_path = directory.path.join("journal.json");
        let mut journal = InstallJournal::create(&journal_path).expect("journal");
        apply_staged_files(&root, &files, &backup, &mut journal).expect("apply");

        // The backup was damaged without changing its length.
        fs::write(backup.join("launcher.exe"), b"oId").expect("corrupt backup");

        let error = rollback_journal(&root, &journal, &backup)
            .expect_err("a corrupted backup must be an error");
        assert!(
            error.to_string().contains("digest"),
            "unexpected error: {error}"
        );
        assert_eq!(
            fs::read(directory.path.join("launcher.exe")).expect("read"),
            b"n3w",
            "the installed file must not be replaced with a damaged backup"
        );
    }

    #[test]
    fn a_stale_backup_of_another_content_is_replaced() {
        let directory = TestDir::new("stale-backup");
        let root = SafeRoot::open(&directory.path).expect("open root");
        fs::write(directory.path.join("launcher.exe"), b"old").expect("write old file");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("launcher.exe"), b"new").expect("write new file");

        // A backup left behind by an earlier session holds some other content.
        let backup = directory.path.join("backup");
        fs::create_dir_all(&backup).expect("backup");
        fs::write(backup.join("launcher.exe"), b"stale").expect("write stale backup");

        let files = vec![StagedFile {
            path: relative("launcher.exe"),
            source: staging.join("launcher.exe"),
        }];
        let journal_path = directory.path.join("journal.json");
        let mut journal = InstallJournal::create(&journal_path).expect("journal");
        apply_staged_files(&root, &files, &backup, &mut journal).expect("apply");

        assert_eq!(
            fs::read(backup.join("launcher.exe")).expect("read backup"),
            b"old",
            "the backup must hold the content that was replaced"
        );
        rollback_journal(&root, &journal, &backup).expect("rollback");
        assert_eq!(
            fs::read(directory.path.join("launcher.exe")).expect("read"),
            b"old",
            "the replaced content must be restored"
        );
    }

    #[test]
    fn a_repeated_apply_keeps_the_original_backup() {
        let directory = TestDir::new("repeat");
        let root = SafeRoot::open(&directory.path).expect("open root");
        fs::write(directory.path.join("launcher.exe"), b"old").expect("write old file");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("launcher.exe"), b"new").expect("write new file");

        let files = vec![StagedFile {
            path: relative("launcher.exe"),
            source: staging.join("launcher.exe"),
        }];

        let backup = directory.path.join("backup");
        let journal_path = directory.path.join("journal.json");
        let mut journal = InstallJournal::create(&journal_path).expect("journal");

        apply_staged_files(&root, &files, &backup, &mut journal).expect("first apply");
        apply_staged_files(&root, &files, &backup, &mut journal).expect("second apply");

        assert_eq!(
            fs::read(backup.join("launcher.exe")).expect("read backup"),
            b"old",
            "the backup must keep the content from before the first apply"
        );
    }

    #[test]
    fn a_repeated_apply_of_a_new_file_does_not_need_a_backup() {
        let directory = TestDir::new("repeat-new");
        let root = SafeRoot::open(&directory.path).expect("open root");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("assets.bin"), b"assets").expect("write new file");

        let files = vec![StagedFile {
            path: relative("assets.bin"),
            source: staging.join("assets.bin"),
        }];

        let backup = directory.path.join("backup");
        let journal_path = directory.path.join("journal.json");
        let mut journal = InstallJournal::create(&journal_path).expect("journal");

        apply_staged_files(&root, &files, &backup, &mut journal).expect("first apply");
        apply_staged_files(&root, &files, &backup, &mut journal)
            .expect("a repeated apply of a file that did not exist must not need a backup");

        rollback_journal(&root, &journal, &backup).expect("rollback");
        assert!(
            !directory.path.join("assets.bin").exists(),
            "a file that did not exist before the update must be removed"
        );
    }

    #[test]
    fn a_missing_backup_on_a_repeated_apply_is_an_error() {
        let directory = TestDir::new("repeat-missing");
        let root = SafeRoot::open(&directory.path).expect("open root");
        fs::write(directory.path.join("launcher.exe"), b"old").expect("write old file");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("launcher.exe"), b"new").expect("write new file");

        let files = vec![StagedFile {
            path: relative("launcher.exe"),
            source: staging.join("launcher.exe"),
        }];

        let backup = directory.path.join("backup");
        let journal_path = directory.path.join("journal.json");
        let mut journal = InstallJournal::create(&journal_path).expect("journal");
        apply_staged_files(&root, &files, &backup, &mut journal).expect("first apply");
        fs::remove_dir_all(&backup).expect("remove backup");

        let error = apply_staged_files(&root, &files, &backup, &mut journal)
            .expect_err("the backup of a journalled file must exist");
        assert!(
            error.to_string().contains("backup"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn a_repeated_apply_does_not_accept_a_damaged_backup() {
        let directory = TestDir::new("repeat-damaged");
        let root = SafeRoot::open(&directory.path).expect("open root");
        fs::write(directory.path.join("launcher.exe"), b"old").expect("write old file");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("launcher.exe"), b"n3w").expect("write new file");

        let files = vec![StagedFile {
            path: relative("launcher.exe"),
            source: staging.join("launcher.exe"),
        }];

        let backup = directory.path.join("backup");
        let journal_path = directory.path.join("journal.json");
        let mut journal = InstallJournal::create(&journal_path).expect("journal");
        apply_staged_files(&root, &files, &backup, &mut journal).expect("first apply");
        apply_staged_files(&root, &files, &backup, &mut journal).expect("second apply");

        // The backup was damaged without changing its length after the
        // attempts were journalled.
        fs::write(backup.join("launcher.exe"), b"oId").expect("corrupt backup");

        let error = rollback_journal(&root, &journal, &backup)
            .expect_err("a damaged backup must not be restored");
        assert!(
            error.to_string().contains("digest"),
            "unexpected error: {error}"
        );
        assert_eq!(
            fs::read(directory.path.join("launcher.exe")).expect("read"),
            b"n3w",
            "the installed file must not be replaced with a damaged backup"
        );
    }

    #[test]
    fn a_truncated_backup_is_an_error_and_the_file_is_kept() {
        let directory = TestDir::new("truncated-backup");
        let root = SafeRoot::open(&directory.path).expect("open root");
        fs::write(directory.path.join("launcher.exe"), b"old").expect("write old file");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("launcher.exe"), b"new").expect("write new file");

        let files = vec![StagedFile {
            path: relative("launcher.exe"),
            source: staging.join("launcher.exe"),
        }];

        let backup = directory.path.join("backup");
        let journal_path = directory.path.join("journal.json");
        let mut journal = InstallJournal::create(&journal_path).expect("journal");
        apply_staged_files(&root, &files, &backup, &mut journal).expect("apply");

        // The backup was truncated: it cannot replace the installed file.
        fs::write(backup.join("launcher.exe"), b"o").expect("truncate backup");

        let error = rollback_journal(&root, &journal, &backup)
            .expect_err("an incomplete backup must be an error");
        assert!(
            error.to_string().contains("incomplete"),
            "unexpected error: {error}"
        );
        assert_eq!(
            fs::read(directory.path.join("launcher.exe")).expect("read"),
            b"new",
            "the installed file must not be replaced with a truncated backup"
        );
    }

    #[test]
    fn removes_a_directory_that_is_gone() {
        let directory = TestDir::new("remove");
        let missing = directory.path.join("missing");
        remove_directory(&missing).expect("removing a missing directory is not an error");
    }
}
