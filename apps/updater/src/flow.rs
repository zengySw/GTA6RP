//! The update flow: verify the package, install it, start the new launcher,
//! and roll back when the new version does not come up.
//!
//! The updater trusts nothing but the release verification key: the metadata
//! signature is checked again, and the package digest and size are compared
//! with the values the signature covers. A request that was modified on disk
//! therefore cannot make the updater install an unsigned package.
//!
//! The package is read into memory and checked there: the bytes that are
//! unpacked are the bytes that were verified against the signed digest, so
//! the package cannot be changed between the check and the unpacking. The
//! unpacked files and the installed files are compared with the content of
//! the package by their digest, so only the content of the release is
//! installed.

use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use gta6rp_installation::{
    InstallError, InstallJournal, SafeRoot, StagedFile, UpdatePaths, apply_staged_files,
    backup_for_journal, pending_journals, remove_directory, rollback_journal, update_paths,
};
use gta6rp_update_engine::{
    ReleaseMetadata, UpdateChecker, UpdateHandoff, VerificationKeySet,
    trusted_release_keys_from_env,
};
#[cfg(test)]
use std::io::{Seek, SeekFrom};

use crate::package;
use sha2::digest::FixedOutput;
use sha2::{Digest, Sha256};

/// Environment variable with the file the launcher writes when it is up.
const READY_MARKER_ENV: &str = "GTA6RP_LAUNCHER_READY_MARKER";
/// Environment variable with the token the launcher writes into the marker.
///
/// The token proves that the marker was written by the launcher the updater
/// started, and not left over from an earlier attempt.
const READY_TOKEN_ENV: &str = "GTA6RP_LAUNCHER_READY_TOKEN";
/// Environment variable with the directory the launcher is installed in.
///
/// The launcher sets it when it starts the updater. Without it the updater
/// uses the directory it runs from.
const INSTALL_ROOT_ENV: &str = "GTA6RP_INSTALL_ROOT";
/// Environment variable with the name of the launcher executable.
///
/// The launcher sets it when it starts the updater. The name is not taken
/// from the request file, so a modified request cannot make the updater run
/// another file of the installation.
const EXECUTABLE_ENV: &str = "GTA6RP_LAUNCHER_EXECUTABLE";
/// Environment variable with the file the failed update is reported in.
///
/// The launcher reads the file when it starts again and shows the error to
/// the user.
const ERROR_FILE_ENV: &str = "GTA6RP_UPDATE_ERROR_FILE";
/// How long the launcher has to report itself as running.
const READY_TIMEOUT: Duration = Duration::from_secs(60);
/// How long to wait before the apply step is repeated.
const APPLY_RETRY_DELAY: Duration = Duration::from_millis(500);
/// How many times the apply step is repeated.
const APPLY_ATTEMPTS: u32 = 60;
/// How many times the removal of the journal is repeated.
const JOURNAL_REMOVE_ATTEMPTS: u32 = 5;
/// How long to wait before the removal of the journal is repeated.
const JOURNAL_REMOVE_DELAY: Duration = Duration::from_millis(200);
/// How long the restored launcher has to stay alive.
///
/// The restored version may be older than the marker protocol, so it is only
/// checked that it does not exit right away.
const RESTART_GRACE: Duration = Duration::from_secs(3);
/// The largest release package that is read into memory for the check.
///
/// The package is copied into memory so that the bytes that are unpacked are
/// the bytes that were verified. A package that does not fit into memory is
/// refused instead of being unpacked without that guarantee.
const MAX_PACKAGE_SIZE: u64 = 512 * 1024 * 1024;

/// Run the update described by the request file.
///
/// # Errors
/// Returns a description of the failure when the package cannot be verified,
/// installed, or started.
pub fn run(request_path: &Path) -> Result<(), String> {
    let root = match install_root() {
        Ok(root) => root,
        Err(error) => return fail_without_launcher(error),
    };
    let executable = match launcher_executable() {
        Ok(executable) => executable,
        Err(error) => return fail_without_launcher(error),
    };
    let key = match trusted_release_keys_from_env() {
        Ok(key) => key,
        Err(error) => return fail_without_update(error, &root, &executable),
    };
    let request = match read_request(request_path) {
        Ok(request) => request,
        Err(error) => return fail_without_update(error, &root, &executable),
    };
    let marker = ready_marker(&update_tag(&request.metadata));
    run_in(request_path, &key, &root, &marker, &executable)
}

/// The state the update is applied from.
///
/// The preparation does not change the installation: it only reads the
/// request, checks the package, and unpacks it into the staging area.
struct PreparedUpdate {
    /// The installation root.
    root: SafeRoot,
    /// The paths the update uses inside the installation root.
    paths: UpdatePaths,
    /// The unpacked files with the digest of their content.
    files: Vec<VerifiedFile>,
    /// The journal of the update.
    journal: InstallJournal,
}

/// Read the request, check the package, and unpack it.
///
/// The installation is not changed here: a failure means that the update did
/// not start, so the installed launcher is still the one to use.
///
/// # Errors
/// Returns a description of the failure when the request is not usable, the
/// package does not match the signature, or the package cannot be unpacked.
fn prepare_update(
    request_path: &Path,
    key: &VerificationKeySet,
    install_root: &Path,
    executable: &str,
) -> Result<PreparedUpdate, String> {
    let request = read_request(request_path)?;
    verify_metadata(&request.metadata, key)?;
    let executable = plain_file_name(executable)?;

    let root = SafeRoot::open(install_root)
        .map_err(|error| format!("cannot open the installation root: {error}"))?;
    let paths = update_paths(root.root(), &update_tag(&request.metadata));
    // A journal of an interrupted update must be recovered first: installing
    // over it would leave the journal and its backup behind, and the next
    // start of the launcher would roll the finished update back to the state
    // of the interrupted one. This covers journals of any version.
    let pending = pending_journals(root.root())
        .map_err(|error| format!("cannot read the installation root: {error}"))?;
    if let Some(journal) = pending.first() {
        return Err(format!(
            "the update journal {} is still there: the interrupted update has to be recovered first",
            journal.display()
        ));
    }
    // The package is read into memory and verified there. The bytes that are
    // unpacked are the bytes that were checked against the signed digest: a
    // file on disk can be changed while it is read, an immutable copy in
    // memory cannot.
    let mut package = File::open(&request.package_path)
        .map_err(|error| format!("cannot open the release package: {error}"))?;
    let package = read_package(&mut package, &request.metadata)?;

    remove_directory(&paths.staging)
        .map_err(|error| format!("cannot clean the staging directory: {error}"))?;
    // The staging area is removed when the unpacked files do not belong to
    // the package: a refused package leaves nothing behind on the disk.
    let files = match staged_files(&package, executable, &paths.staging) {
        Ok(files) => files,
        Err(error) => {
            let _ = remove_directory(&paths.staging);
            return Err(error);
        }
    };
    // The files that are unpacked must be the files that are installed.
    if let Err(error) = verify_staged_files(&files) {
        let _ = remove_directory(&paths.staging);
        return Err(error);
    }

    let journal = InstallJournal::create(&paths.journal)
        .map_err(|error| format!("cannot create the update journal: {error}"))?;

    Ok(PreparedUpdate {
        root,
        paths,
        files,
        journal,
    })
}

/// Run the update in a known installation root.
///
/// The marker is the file the launcher writes when it is up and running; the
/// updater owns its path, so the launcher cannot be pointed at an arbitrary
/// file. The executable is the name of the launcher file inside the package.
///
/// # Errors
/// Returns a description of the failure when the package cannot be verified,
/// installed, or started.
pub fn run_in(
    request_path: &Path,
    key: &VerificationKeySet,
    install_root: &Path,
    marker: &Path,
    executable: &str,
) -> Result<(), String> {
    let prepared = match prepare_update(request_path, key, install_root, executable) {
        Ok(prepared) => prepared,
        Err(error) => return fail_without_update(error, install_root, executable),
    };
    let PreparedUpdate {
        root,
        paths,
        files,
        mut journal,
    } = prepared;

    let report = failure_report_path();
    let staged: Vec<StagedFile> = files.iter().map(|file| file.file.clone()).collect();
    if let Err(error) = apply_with_retry(&root, &staged, &paths.backup, &mut journal) {
        return Err(restore(
            &root,
            &journal,
            &paths,
            executable,
            marker,
            &error,
            report.as_deref(),
        ));
    }
    // The installed files must be the files of the package.
    if let Err(error) = verify_installed(&root, &files) {
        return Err(restore(
            &root,
            &journal,
            &paths,
            executable,
            marker,
            &error,
            report.as_deref(),
        ));
    }

    let marker = marker.to_path_buf();
    let _ = fs::remove_file(&marker);
    let token = ready_token();
    let new_executable = root.root().join(executable);
    match start_and_wait(&new_executable, &marker, &token) {
        Ok(()) => {
            cleanup(&paths);
            Ok(())
        }
        Err(error) => Err(restore(
            &root,
            &journal,
            &paths,
            executable,
            &marker,
            &error,
            report.as_deref(),
        )),
    }
}

/// Report a failure that happened before the update started.
///
/// The launcher hands the control over to the updater and closes, so a
/// failure before the installation was touched must start the installed
/// launcher again: otherwise the user is left without a launcher.
///
/// # Errors
/// Always returns the failure that was reported.
fn fail_without_update(error: String, install_root: &Path, executable: &str) -> Result<(), String> {
    report_failure(&error);
    // A journal of an interrupted update means the installation is in a
    // half-updated state: the launcher must not be started as it is. The
    // recovery restores the files and starts the installed launcher itself.
    let has_journal = pending_journals(install_root).is_ok_and(|journals| !journals.is_empty());
    if has_journal {
        if let Err(recovery_error) = recover(install_root, executable) {
            eprintln!("the interrupted update could not be recovered: {recovery_error}");
        }
        return Err(error);
    }
    start_installed_launcher(install_root, executable);
    Err(error)
}

/// Report a failure for which the installation is not known.
///
/// # Errors
/// Always returns the failure that was reported.
fn fail_without_launcher(error: String) -> Result<(), String> {
    report_failure(&error);
    Err(error)
}

/// Start the launcher that is installed.
///
/// The installation was not changed, so the installed launcher is started
/// again: the launcher that handed the control over has closed, and the user
/// must not be left without a launcher.
fn start_installed_launcher(install_root: &Path, executable: &str) {
    let Ok(executable) = plain_file_name(executable) else {
        return;
    };
    let launcher = install_root.join(executable);
    if !launcher.is_file() {
        return;
    }
    let marker = ready_marker("failed-update");
    // A marker of an earlier attempt with the same process id must not be
    // mistaken for the launcher that is started now.
    let _ = fs::remove_file(&marker);
    if let Err(error) = start_and_keep(&launcher, &marker) {
        eprintln!("the launcher could not be started: {error}");
    }
}

/// Recover an installation that was left in a half-updated state.
///
/// The installation root and the launcher executable are taken from the
/// environment, so a modified request cannot move the recovery somewhere
/// else.
///
/// # Errors
/// Returns a description of the failure when the files cannot be restored.
pub fn recover_install() -> Result<(), String> {
    let root = install_root()?;
    let executable = launcher_executable()?;
    recover(&root, &executable)
}

/// Recover an installation that was left in a half-updated state.
///
/// An update that was interrupted leaves its journal in the installation
/// root. The files the journal describes are restored from the backup area,
/// and the launcher is started again.
///
/// # Errors
/// Returns a description of the failure when the files cannot be restored.
pub fn recover(install_root: &Path, executable: &str) -> Result<(), String> {
    let executable = plain_file_name(executable)?;
    let root = SafeRoot::open(install_root)
        .map_err(|error| format!("cannot open the installation root: {error}"))?;
    let journals = pending_journals(root.root())
        .map_err(|error| format!("cannot read the installation root: {error}"))?;

    for journal_path in &journals {
        let outcome = recover_journal(&root, journal_path);
        if let Err(error) = outcome {
            // The journal stays where it is: the recovery can be tried again
            // the next time the launcher starts. The launcher is started
            // anyway, so the user sees the report instead of a silent exit.
            report_failure(&error);
            let marker = ready_marker("recovery-failed");
            let launcher = root.root().join(executable);
            if let Err(start_error) = start_and_keep(&launcher, &marker) {
                eprintln!(
                    "the launcher could not be started after the failed recovery: {start_error}"
                );
            }
            return Err(error);
        }
    }

    // The launcher that started the recovery is still running, so the
    // restored files may be locked for a moment. The launcher is started
    // even when there was nothing to restore: the launcher hands the control
    // over to the updater and closes, so the updater has to bring it back.
    let marker = ready_marker("recovery");
    let launcher = root.root().join(executable);
    start_and_keep(&launcher, &marker)
}

/// Restore the files of one interrupted update.
///
/// # Errors
/// Returns a description of the failure when the files cannot be restored.
fn recover_journal(root: &SafeRoot, journal_path: &Path) -> Result<(), String> {
    let journal = InstallJournal::load(journal_path)
        .map_err(|error| format!("cannot read the update journal: {error}"))?;
    let backup = backup_for_journal(journal_path)
        .map_err(|error| format!("cannot find the backup area: {error}"))?;
    rollback_with_retry(root, &journal, &backup)
        .map_err(|error| format!("cannot restore the interrupted update: {error}"))?;
    if !remove_journal(journal_path) {
        return Err(format!(
            "cannot remove the update journal: {}",
            journal_path.display()
        ));
    }
    let _ = remove_directory(&backup);
    Ok(())
}

/// Roll the installation back and start the previous launcher again.
///
/// The outcome describes what happened, so it can be shown to the user. The
/// report is written to `report` before the launcher is started, because the
/// launcher reads it once when it comes up.
fn restore(
    root: &SafeRoot,
    journal: &InstallJournal,
    paths: &UpdatePaths,
    executable: &str,
    marker: &Path,
    cause: &str,
    report: Option<&Path>,
) -> String {
    let rollback = rollback_with_retry(root, journal, &paths.backup);
    let _ = remove_directory(&paths.staging);
    match rollback {
        Ok(()) => {
            let previous = root.root().join(executable);
            // The marker of the failed attempt is stale.
            let _ = fs::remove_file(marker);
            // The launcher reads the report once when it starts, so the
            // report is written before the launcher is started. Writing it
            // afterwards would only show it on the next start.
            report_failure_to(
                report,
                &format!(
                    "{cause}; the previous files were restored and the previous launcher is starting"
                ),
            );
            let restart = start_and_keep(&previous, marker);
            // The previous files are in place: the journal and the backup are
            // not needed any more. The journal is removed first, so a crash
            // during the cleanup cannot leave a journal without a backup.
            let journal_removed = remove_journal(&paths.journal);
            if journal_removed {
                let _ = remove_directory(&paths.backup);
            }
            let restored = match restart {
                Ok(()) => "the previous launcher was restored".to_owned(),
                Err(restart_error) => format!(
                    "the previous files were restored, but the launcher did not start ({restart_error})"
                ),
            };
            if journal_removed {
                format!("{cause}; {restored}")
            } else {
                // The journal stays: the next start of the launcher restores
                // the files again. The user has to know about it, so the
                // rollback is not silent.
                format!(
                    "{cause}; {restored}; the update journal {} could not be removed, \
                     so the restored version is restored again on the next start",
                    paths.journal.display()
                )
            }
        }
        Err(rollback_error) => {
            // The previous files could not be restored, so the installation
            // is in a mixed state. The launcher that handed the control over
            // has closed: a launcher that may be broken is better than no
            // launcher at all, so the installed executable is started anyway
            // and the user sees the report of the failure.
            let installed = root.root().join(executable);
            let _ = fs::remove_file(marker);
            report_failure_to(
                report,
                &format!(
                    "{cause}; the rollback failed ({rollback_error}); the installed launcher is \
                     starting, the backup is kept in {}",
                    paths.backup.display()
                ),
            );
            let restart = start_and_keep(&installed, marker);
            let restart = match restart {
                Ok(()) => "; the installed launcher was started".to_owned(),
                Err(restart_error) => format!("; the launcher did not start ({restart_error})"),
            };
            format!(
                "{cause}; the rollback failed ({rollback_error}); the backup is kept in {}{restart}",
                paths.backup.display()
            )
        }
    }
}

/// The directory the launcher is installed in.
///
/// The launcher passes it in the environment when it starts the updater; the
/// updater falls back to the directory it runs from. The value never comes
/// from the request file, so a modified request cannot move the installation
/// somewhere else.
///
/// # Errors
/// Returns a description of the failure when the directory cannot be
/// determined.
pub fn install_root() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var(INSTALL_ROOT_ENV) {
        let path = PathBuf::from(path);
        if !path.is_dir() {
            return Err(format!(
                "{INSTALL_ROOT_ENV} does not point to a directory: {}",
                path.display()
            ));
        }
        return Ok(path);
    }
    let executable = std::env::current_exe()
        .map_err(|error| format!("cannot find the updater executable: {error}"))?;
    executable
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "the updater executable has no directory".to_owned())
}

/// The name of the launcher executable.
///
/// The launcher passes it in the environment when it starts the updater. The
/// name never comes from the request file, so a modified request cannot make
/// the updater run another file of the installation.
///
/// # Errors
/// Returns a description of the failure when the name is missing or is not a
/// plain file name.
pub fn launcher_executable() -> Result<String, String> {
    let name = std::env::var(EXECUTABLE_ENV).map_err(|_| format!("{EXECUTABLE_ENV} is not set"))?;
    plain_file_name(&name).map(str::to_owned)
}

/// A file name without any path information.
///
/// # Errors
/// Returns a description of the failure when the name is not a plain file
/// name.
fn plain_file_name(name: &str) -> Result<&str, String> {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name == "." || name == ".." {
        return Err(format!(
            "the executable name {name} is not a plain file name"
        ));
    }
    Ok(name)
}

/// A tag for the internal paths of an update.
///
/// The tag must not depend on the raw version string: the version is signed,
/// but a signed value is still not a safe path component. The tag is built
/// from the numeric version and a hash of the whole version string.
fn update_tag(metadata: &ReleaseMetadata) -> String {
    let version = metadata.version.to_string();
    let digest = hex::encode(Sha256::digest(version.as_bytes()));
    format!(
        "{}.{}.{}-{}",
        metadata.version.major,
        metadata.version.minor,
        metadata.version.patch,
        &digest[..16]
    )
}

/// The file the launcher writes when it is up and running.
///
/// The updater owns the path, so the launcher cannot be pointed at an
/// arbitrary file.
fn ready_marker(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "gta6rp-launcher-ready-{}-{tag}.marker",
        std::process::id()
    ))
}

/// A token that proves the marker was written by the launcher the updater
/// started.
fn ready_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_nanos())
        .unwrap_or_default();
    format!("{}-{nanos}", std::process::id())
}

/// Read the handoff request.
///
/// # Errors
/// Returns a description of the failure when the file cannot be read or does
/// not contain a valid request.
pub fn read_request(path: &Path) -> Result<UpdateHandoff, String> {
    UpdateHandoff::read_from(path)
}

/// Check the signature of the release metadata.
///
/// The signing key is chosen by the key ID in the signature from the trusted
/// key set, so the old and the new key can be trusted during a rotation.
///
/// # Errors
/// Returns a description of the failure when the signature is missing or does
/// not belong to a trusted key.
pub fn verify_metadata(
    metadata: &ReleaseMetadata,
    trusted_keys: &VerificationKeySet,
) -> Result<(), String> {
    let checker = UpdateChecker::with_trusted_keys(trusted_keys.clone());
    checker
        .verify_signature(metadata)
        .map_err(|error| format!("the release signature is not valid: {error}"))
}

/// Check the package against the size and digest the signature covers.
///
/// The package is read from the start of the open file, so the check always
/// covers the bytes that are unpacked afterwards.
///
/// # Errors
/// Returns a description of the failure when the package cannot be read, has
/// the wrong size, or does not match the signed digest.
#[cfg(test)]
pub fn verify_package(metadata: &ReleaseMetadata, package: &mut File) -> Result<(), String> {
    package
        .seek(SeekFrom::Start(0))
        .map_err(|error| format!("cannot read the release package: {error}"))?;
    let (size, digest) = digest_of(package)?;
    if size != metadata.size {
        return Err(format!(
            "the release package has {size} bytes instead of {}",
            metadata.size
        ));
    }
    if digest != metadata.sha256 {
        return Err("the release package does not match the signed digest".to_owned());
    }
    Ok(())
}

/// The size and the SHA-256 digest of the reader.
fn digest_of(reader: &mut impl Read) -> Result<(u64, String), String> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut size = 0_u64;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("cannot read the release package: {error}"))?;
        if read == 0 {
            break;
        }
        size += u64::try_from(read).unwrap_or(u64::MAX);
        hasher.update(&buffer[..read]);
    }
    Ok((size, hex::encode(hasher.finalize_fixed())))
}

/// Read the package into memory and check it against the signed metadata.
///
/// The package is copied into an immutable copy in memory, so the bytes that
/// are unpacked are the bytes that were verified: a file on disk can be
/// changed while it is read, a copy in memory cannot.
///
/// # Errors
/// Returns a description of the failure when the package cannot be read, is
/// too large, has the wrong size, or does not match the signed digest.
fn read_package(package: &mut File, metadata: &ReleaseMetadata) -> Result<Vec<u8>, String> {
    if metadata.size > MAX_PACKAGE_SIZE {
        return Err(format!(
            "the release package is larger than {MAX_PACKAGE_SIZE} bytes and cannot be verified"
        ));
    }
    let capacity = usize::try_from(metadata.size).unwrap_or(usize::MAX);
    let mut bytes = Vec::with_capacity(capacity);
    let read = package
        .take(metadata.size.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read the release package: {error}"))?;
    let read = u64::try_from(read).unwrap_or(u64::MAX);
    if read != metadata.size {
        return Err(format!(
            "the release package has {read} bytes instead of {}",
            metadata.size
        ));
    }
    let digest = hex::encode(Sha256::digest(&bytes));
    if digest != metadata.sha256 {
        return Err("the release package does not match the signed digest".to_owned());
    }
    Ok(bytes)
}

/// A staged file with the digest of its content in the release package.
struct VerifiedFile {
    /// The file that is installed.
    file: StagedFile,
    /// The SHA-256 digest of the content of the package.
    sha256: String,
}

/// Unpack the package and describe the files that have to be installed.
///
/// The package is unpacked from the copy in memory that was checked against
/// the signed digest, so the unpacked files are the files of the release.
///
/// # Errors
/// Returns a description of the failure when the package cannot be unpacked,
/// an entry has an unusable path, or the package does not contain the new
/// launcher.
fn staged_files(
    package: &[u8],
    executable: &str,
    staging: &Path,
) -> Result<Vec<VerifiedFile>, String> {
    let extracted = package::extract_from(std::io::Cursor::new(package), staging)?;

    let mut files = Vec::with_capacity(extracted.len());
    for file in extracted {
        let relative = file
            .relative_path
            .to_str()
            .ok_or_else(|| "the package contains a path that is not text".to_owned())?;
        let path = gta6rp_domain::path::RelativePath::parse(relative)
            .map_err(|error| format!("the package contains an unusable path: {error}"))?;
        files.push(VerifiedFile {
            file: StagedFile {
                path,
                source: file.path,
            },
            sha256: file.sha256,
        });
    }

    if !files
        .iter()
        .any(|file| file.file.path.as_str() == executable)
    {
        return Err(format!(
            "the package does not contain the launcher executable {executable}"
        ));
    }
    Ok(files)
}

/// Check that the unpacked files still have the content of the package.
///
/// The digest of every file is compared with the digest of the archive entry
/// it was unpacked from, so a file that was changed in the staging area is
/// not installed.
///
/// # Errors
/// Returns a description of the failure when a file cannot be read or does
/// not match the package.
fn verify_staged_files(files: &[VerifiedFile]) -> Result<(), String> {
    for file in files {
        let digest = digest_of_file(&file.file.source)?;
        if digest != file.sha256 {
            return Err(format!(
                "the unpacked file {} does not match the release package",
                file.file.path.as_str()
            ));
        }
    }
    Ok(())
}

/// Check that the installed files have the content of the package.
///
/// The check runs after the installation: a file that was changed while it was
/// installed is detected, and the update is rolled back.
///
/// # Errors
/// Returns a description of the failure when a file cannot be read or does
/// not match the package.
fn verify_installed(root: &SafeRoot, files: &[VerifiedFile]) -> Result<(), String> {
    for file in files {
        let target = root
            .resolve(&file.file.path)
            .map_err(|error| format!("cannot resolve the installed file: {error}"))?;
        let digest = digest_of_file(&target)?;
        if digest != file.sha256 {
            return Err(format!(
                "the installed file {} does not match the release package",
                file.file.path.as_str()
            ));
        }
    }
    Ok(())
}

/// The SHA-256 digest of a file.
///
/// The file is read in parts, so the digest of a large file does not need a
/// buffer for the whole file.
///
/// # Errors
/// Returns a description of the failure when the file cannot be read.
fn digest_of_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|error| format!("cannot read the file: {error}"))?;
    let (_, digest) = digest_of(&mut file)?;
    Ok(digest)
}

/// Install the staged files, repeating the attempt while a file is in use.
///
/// The launcher that started the updater may still be running for a moment,
/// and Windows refuses to replace a file that is open. The attempt is
/// repeated for a while before the update is given up.
///
/// # Errors
/// Returns a description of the failure when the files cannot be installed.
fn apply_with_retry(
    root: &SafeRoot,
    files: &[StagedFile],
    backup: &Path,
    journal: &mut InstallJournal,
) -> Result<(), String> {
    let mut last_error = String::new();
    for attempt in 0..APPLY_ATTEMPTS {
        match apply_staged_files(root, files, backup, journal) {
            Ok(()) => return Ok(()),
            Err(error) => {
                last_error = error.to_string();
                if !is_retryable(&error) {
                    return Err(last_error);
                }
                if attempt + 1 < APPLY_ATTEMPTS {
                    thread::sleep(APPLY_RETRY_DELAY);
                }
            }
        }
    }
    Err(format!("cannot install the release: {last_error}"))
}

/// Whether the step is worth repeating.
///
/// A file that is in use by another process is locked for a moment, so the
/// step is repeated. A file that is missing stays missing, and a file whose
/// content does not match its digest does not change by repeating the step,
/// so those stop right away.
fn is_retryable(error: &InstallError) -> bool {
    match error {
        InstallError::NotFound(_) => false,
        InstallError::Io { source, .. } => !matches!(
            source.kind(),
            std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData
        ),
        _ => true,
    }
}

/// Restore the files of the journal, repeating the attempt while a file is in
/// use.
///
/// # Errors
/// Returns a description of the failure when the files cannot be restored.
fn rollback_with_retry(
    root: &SafeRoot,
    journal: &InstallJournal,
    backup: &Path,
) -> Result<(), String> {
    let mut last_error = String::new();
    for attempt in 0..APPLY_ATTEMPTS {
        match rollback_journal(root, journal, backup) {
            Ok(()) => return Ok(()),
            Err(error) => {
                last_error = error.to_string();
                if !is_retryable(&error) {
                    return Err(last_error);
                }
                if attempt + 1 < APPLY_ATTEMPTS {
                    thread::sleep(APPLY_RETRY_DELAY);
                }
            }
        }
    }
    Err(last_error)
}

/// Start the launcher and wait until it reports that it is running.
///
/// # Errors
/// Returns a description of the failure when the launcher cannot be started,
/// exits, or does not report itself in time.
fn start_and_wait(executable: &Path, marker: &Path, token: &str) -> Result<(), String> {
    if !executable.is_file() {
        return Err(format!(
            "the launcher executable {} is missing",
            executable.display()
        ));
    }

    let mut child = Command::new(executable)
        .env(READY_MARKER_ENV, marker)
        .env(READY_TOKEN_ENV, token)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot start {}: {error}", executable.display()))?;

    wait_for_ready(&mut child, marker, token)
}

/// Wait for the launcher to write the readiness marker.
///
/// # Errors
/// Returns a description of the failure when the launcher exits early or does
/// not report itself in time.
fn wait_for_ready(child: &mut Child, marker: &Path, token: &str) -> Result<(), String> {
    let deadline = Instant::now() + READY_TIMEOUT;
    loop {
        if marker_ready(marker, token) {
            // The launcher must still be running: a launcher that reports
            // itself and dies right away is not a working version.
            return match child.try_wait() {
                Ok(None) => Ok(()),
                Ok(Some(status)) => Err(format!(
                    "the launcher exited right after it reported itself ready ({status})"
                )),
                Err(error) => Err(format!("cannot check the launcher process: {error}")),
            };
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                return Err(format!(
                    "the launcher exited before it was ready ({status})"
                ));
            }
            Ok(None) => {}
            Err(error) => return Err(format!("cannot check the launcher process: {error}")),
        }
        if Instant::now() >= deadline {
            // A launcher that hangs keeps its files locked, so it has to go
            // before the installation is rolled back.
            let _ = child.kill();
            let _ = child.wait();
            return Err("the launcher did not start in time".to_owned());
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// Whether the marker was written by the launcher the updater started.
fn marker_ready(marker: &Path, token: &str) -> bool {
    let Ok(content) = fs::read_to_string(marker) else {
        return false;
    };
    content.trim() == token
}

/// Start the restored launcher and check that it stays alive.
///
/// The restored version can be older than the marker protocol, so it is not
/// required to write the marker. The updater only checks that the process
/// does not exit right away.
///
/// # Errors
/// Returns a description of the failure when the launcher cannot be started
/// or exits immediately.
fn start_and_keep(executable: &Path, marker: &Path) -> Result<(), String> {
    if !executable.is_file() {
        return Err(format!(
            "the launcher executable {} is missing",
            executable.display()
        ));
    }

    let mut child = Command::new(executable)
        .env(READY_MARKER_ENV, marker)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot start {}: {error}", executable.display()))?;

    wait_for_stay_alive(&mut child, marker)
}

/// Wait for the launcher to stay alive for a short while.
///
/// # Errors
/// Returns a description of the failure when the launcher exits right away.
fn wait_for_stay_alive(child: &mut Child, marker: &Path) -> Result<(), String> {
    let deadline = Instant::now() + RESTART_GRACE;
    loop {
        if marker.is_file() {
            return Ok(());
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                return Err(format!(
                    "the launcher exited before it was ready ({status})"
                ));
            }
            Ok(None) => {}
            Err(error) => return Err(format!("cannot check the launcher process: {error}")),
        }
        if Instant::now() >= deadline {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// Remove the staging area, the backup, and the journal.
///
/// The journal is removed first: it is the marker that says "the update is
/// not finished". A crash between the removals must not leave a journal
/// without a backup, because the recovery would then find a missing backup
/// for a file that has to be restored. The backup is only removed when the
/// journal is gone.
fn cleanup(paths: &UpdatePaths) {
    if !remove_journal(&paths.journal) {
        // The journal stays: the next start of the launcher rolls the
        // finished update back. The user has to know about it, so the report
        // is written and the rollback is not silent.
        let message = format!(
            "the update was installed, but its journal {} could not be removed; \
             the update will be rolled back on the next start",
            paths.journal.display()
        );
        eprintln!("{message}");
        report_failure(&message);
        return;
    }
    let _ = remove_directory(&paths.backup);
    let _ = remove_directory(&paths.staging);
}

/// Remove the journal of an update.
///
/// The removal is repeated a few times: a file that is briefly locked must
/// not leave the journal behind, because the next start of the launcher would
/// roll a finished update back.
///
/// Returns whether the journal is gone.
fn remove_journal(path: &Path) -> bool {
    for attempt in 0..JOURNAL_REMOVE_ATTEMPTS {
        match fs::remove_file(path) {
            Ok(()) => return true,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return true,
            Err(_) => {
                if attempt + 1 < JOURNAL_REMOVE_ATTEMPTS {
                    thread::sleep(JOURNAL_REMOVE_DELAY);
                }
            }
        }
    }
    false
}

/// Where the failure report is written, when the launcher asked for one.
fn failure_report_path() -> Option<PathBuf> {
    std::env::var(ERROR_FILE_ENV).ok().map(PathBuf::from)
}

/// Write the failure of the update where the launcher can find it.
///
/// # Errors
/// Never fails: the report is a convenience, and the failure itself is
/// reported by the caller.
fn report_failure(message: &str) {
    report_failure_to(failure_report_path().as_deref(), message);
}

/// Write the failure report to the given file, when there is one.
fn report_failure_to(path: Option<&Path>, message: &str) {
    let Some(path) = path else {
        return;
    };
    write_failure_report(path, message);
}

/// Write the failure report to the given file.
///
/// The launcher reads the report when it starts again and shows it to the
/// user, so the file has to exist even when the report is empty.
fn write_failure_report(path: &Path, message: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, message);
}

#[cfg(test)]
mod tests {
    use super::{
        READY_MARKER_ENV, VerifiedFile, is_retryable, read_package, read_request, recover, restore,
        run_in, update_tag, verify_metadata, verify_package, verify_staged_files,
        write_failure_report,
    };
    use gta6rp_installation::StagedFile;
    use gta6rp_update_engine::{
        RELEASE_KEY_ID, ReleaseChannel, ReleaseMetadata, SigningKeyHandle, VerificationKeySet,
        Version, sign_release_metadata,
    };
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        io::Write,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new(tag: &str) -> Self {
            let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "gta6rp-updater-test-{tag}-{}-{counter}",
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

    /// Build a zip archive with the given entries.
    fn archive(path: &Path, entries: &[(&str, &[u8])]) {
        let file = fs::File::create(path).expect("create archive");
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .unix_permissions(0o755);
        for (name, content) in entries {
            writer.start_file(*name, options).expect("start entry");
            writer.write_all(content).expect("write entry");
        }
        writer.finish().expect("finish archive");
    }

    /// Release metadata for a package with the given content.
    fn metadata_for(content: &[u8]) -> ReleaseMetadata {
        ReleaseMetadata {
            version: Version {
                major: 1,
                minor: 0,
                patch: 0,
                pre: None,
                build: None,
            },
            channel: ReleaseChannel::Stable,
            manifest_url: "https://cdn.example.invalid/launcher.zip".to_owned(),
            size: content.len() as u64,
            sha256: hex::encode(Sha256::digest(content)),
            release_notes_url: None,
            min_supported_version: None,
            signature: None,
        }
    }

    #[test]
    fn rejects_metadata_with_a_foreign_signature() {
        let (signing, _) = SigningKeyHandle::generate(RELEASE_KEY_ID).expect("key pair");
        let (_other, other_verification) = SigningKeyHandle::generate(RELEASE_KEY_ID).expect("key");
        let mut metadata = metadata_for(b"payload");
        sign_release_metadata(&mut metadata, &signing).expect("sign");

        let error = verify_metadata(&metadata, &VerificationKeySet::from_key(other_verification))
            .expect_err("must reject");
        assert!(error.contains("signature"), "unexpected error: {error}");
    }

    #[test]
    fn accepts_metadata_signed_with_a_rotated_trusted_key() {
        let (_old_signing, old_verification) =
            SigningKeyHandle::generate("release-key-1").expect("old key");
        let (new_signing, new_verification) =
            SigningKeyHandle::generate("release-key-2").expect("new key");
        let trusted = VerificationKeySet::from_keys(vec![old_verification, new_verification])
            .expect("trusted keys");
        let mut metadata = metadata_for(b"payload");
        sign_release_metadata(&mut metadata, &new_signing).expect("sign");

        verify_metadata(&metadata, &trusted)
            .expect("the signature of the rotated trusted key must be accepted");
    }

    #[test]
    fn rejects_a_package_that_does_not_match_the_signed_digest() {
        let metadata = metadata_for(b"payload");
        let directory = TestDir::new("digest");
        let package = directory.path.join("package.zip");
        fs::write(&package, b"other!!").expect("write package");

        let mut file = fs::File::open(&package).expect("open package");
        let error = verify_package(&metadata, &mut file).expect_err("must reject");
        assert!(error.contains("digest"), "unexpected error: {error}");
    }

    #[test]
    fn rejects_a_package_with_the_wrong_size() {
        let metadata = metadata_for(b"payload");
        let directory = TestDir::new("size");
        let package = directory.path.join("package.zip");
        fs::write(&package, b"a longer payload").expect("write package");

        let mut file = fs::File::open(&package).expect("open package");
        let error = verify_package(&metadata, &mut file).expect_err("must reject");
        assert!(error.contains("bytes"), "unexpected error: {error}");
    }

    #[test]
    fn the_package_is_read_into_memory_and_checked() {
        let payload = b"the package content";
        let metadata = metadata_for(payload);
        let directory = TestDir::new("memory");
        let package = directory.path.join("package.zip");
        fs::write(&package, payload).expect("write package");

        let mut file = fs::File::open(&package).expect("open package");
        let bytes = read_package(&mut file, &metadata).expect("the package must be accepted");
        assert_eq!(bytes, payload, "the verified bytes must be returned");
    }

    #[test]
    fn rejects_a_package_that_is_not_the_signed_content() {
        let metadata = metadata_for(b"payload");
        let directory = TestDir::new("memory-digest");
        let package = directory.path.join("package.zip");
        fs::write(&package, b"other!!").expect("write package");

        let mut file = fs::File::open(&package).expect("open package");
        let error = read_package(&mut file, &metadata).expect_err("must reject");
        assert!(error.contains("digest"), "unexpected error: {error}");
    }

    #[test]
    fn rejects_an_unpacked_file_that_was_changed() {
        let directory = TestDir::new("staged");
        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        let source = staging.join("gta6rp-launcher");
        fs::write(&source, b"the launcher").expect("write file");

        let files = vec![VerifiedFile {
            file: StagedFile {
                path: gta6rp_domain::path::RelativePath::parse("gta6rp-launcher")
                    .expect("valid path"),
                source: source.clone(),
            },
            sha256: hex::encode(Sha256::digest(b"the launcher")),
        }];
        verify_staged_files(&files).expect("the unpacked file must be accepted");

        fs::write(&source, b"another launcher").expect("change file");
        let error = verify_staged_files(&files).expect_err("must reject");
        assert!(
            error.contains("does not match"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_a_request_that_is_not_valid_json() {
        let directory = TestDir::new("request");
        let request = directory.path.join("request.json");
        fs::write(&request, b"{not json").expect("write request");

        let error = read_request(&request).expect_err("must reject");
        assert!(error.contains("not valid"), "unexpected error: {error}");
    }

    #[test]
    fn writes_the_failure_report_where_the_launcher_can_find_it() {
        let directory = TestDir::new("report");
        let report = directory.path.join("nested").join("last-update-error.txt");

        write_failure_report(&report, "the launcher did not start");

        let content = fs::read_to_string(&report).expect("read report");
        assert_eq!(content, "the launcher did not start");
    }

    #[test]
    fn the_update_tag_is_a_safe_path_component() {
        let mut metadata = metadata_for(b"payload");
        metadata.version.pre = Some("../../outside".to_owned());

        let tag = update_tag(&metadata);

        assert!(
            !tag.contains('/') && !tag.contains('\\') && !tag.contains(".."),
            "the tag must not escape the installation root: {tag}"
        );
        assert!(tag.starts_with("1.0.0-"), "unexpected tag: {tag}");
    }

    /// The full flow only runs where a shell script can stand in for the
    /// launcher executable.
    #[cfg(unix)]
    #[test]
    fn installs_the_package_and_starts_the_new_launcher() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDir::new("flow");
        let install_root = directory.path.join("install");
        fs::create_dir_all(&install_root).expect("install root");

        let new_launcher =
            "#!/bin/sh\nprintf '%s' \"$GTA6RP_LAUNCHER_READY_TOKEN\" > \"$GTA6RP_LAUNCHER_READY_MARKER\"\nsleep 5\n"
                .to_owned();
        let old_launcher = "#!/bin/sh\nsleep 5\n".to_owned();

        let old_executable = install_root.join("gta6rp-launcher");
        fs::write(&old_executable, &old_launcher).expect("write old launcher");
        fs::set_permissions(&old_executable, fs::Permissions::from_mode(0o755))
            .expect("make the old launcher executable");

        let package_path = directory.path.join("package.zip");
        archive(
            &package_path,
            &[("gta6rp-launcher", new_launcher.as_bytes())],
        );

        let package_content = fs::read(&package_path).expect("read package");
        let metadata = metadata_for(&package_content);
        let verification = write_request(&directory.path, &package_path, &metadata);
        let request_path = directory.path.join("request.json");
        let marker = directory.path.join("ready.marker");

        run_in(
            &request_path,
            &verification,
            &install_root,
            &marker,
            "gta6rp-launcher",
        )
        .expect("the update must succeed");

        let installed = fs::read_to_string(&old_executable).expect("read installed launcher");
        assert!(
            installed.contains("GTA6RP_LAUNCHER_READY_TOKEN"),
            "the new launcher must be installed"
        );
        assert!(
            marker.is_file(),
            "the new launcher must report itself as ready"
        );
        assert!(
            std::env::var(READY_MARKER_ENV).is_err(),
            "the marker is passed to the child process, not read from the environment"
        );
    }

    /// A launcher that dies during startup must not leave the installation
    /// broken.
    ///
    /// The restored launcher is an older version that does not know the
    /// marker protocol, so it is only checked that it stays alive.
    #[cfg(unix)]
    #[test]
    fn rolls_back_when_the_new_launcher_does_not_start() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDir::new("rollback");
        let install_root = directory.path.join("install");
        fs::create_dir_all(&install_root).expect("install root");

        let new_launcher = "#!/bin/sh\nexit 3\n".to_owned();
        let old_launcher = "#!/bin/sh\ntouch \"$(dirname \"$0\")/started\"\nsleep 5\n".to_owned();

        let old_executable = install_root.join("gta6rp-launcher");
        fs::write(&old_executable, &old_launcher).expect("write old launcher");
        fs::set_permissions(&old_executable, fs::Permissions::from_mode(0o755))
            .expect("make the old launcher executable");

        let package_path = directory.path.join("package.zip");
        archive(
            &package_path,
            &[("gta6rp-launcher", new_launcher.as_bytes())],
        );

        let package_content = fs::read(&package_path).expect("read package");
        let metadata = metadata_for(&package_content);
        let verification = write_request(&directory.path, &package_path, &metadata);
        let request_path = directory.path.join("request.json");
        let marker = directory.path.join("ready.marker");

        let error = run_in(
            &request_path,
            &verification,
            &install_root,
            &marker,
            "gta6rp-launcher",
        )
        .expect_err("the update must fail");
        assert!(
            error.contains("restored"),
            "the previous launcher must be restored: {error}"
        );
        assert!(
            !error.contains("rollback failed"),
            "the rollback itself must succeed: {error}"
        );

        let installed = fs::read_to_string(&old_executable).expect("read installed launcher");
        assert_eq!(
            installed, old_launcher,
            "the previous launcher must be restored"
        );
        assert!(
            install_root.join("started").is_file(),
            "the previous launcher must be started again"
        );
        assert!(
            !marker.is_file(),
            "the older launcher does not write the marker"
        );
    }

    /// A failed rollback must not leave the user without a launcher.
    ///
    /// The launcher that handed the control over has closed, so the installed
    /// executable is started even when the previous files cannot be restored.
    #[cfg(unix)]
    #[test]
    fn starts_the_installed_launcher_when_the_rollback_fails() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDir::new("rollback-failed");
        let install_root = directory.path.join("install");
        fs::create_dir_all(&install_root).expect("install root");

        // The first start fails and removes the backup, so the rollback that
        // has to restore the previous launcher fails as well. The second
        // start stays alive: the user gets a window.
        let new_launcher = "#!/bin/sh\n\
            dir=$(dirname \"$0\")\n\
            if [ ! -f \"$dir/first\" ]; then\n\
              touch \"$dir/first\"\n\
              rm -rf \"$dir\"/.gta6rp-backup-*\n\
              exit 3\n\
            fi\n\
            touch \"$dir/restarted\"\n\
            sleep 5\n"
            .to_owned();
        let old_launcher = "#!/bin/sh\nsleep 5\n".to_owned();

        let old_executable = install_root.join("gta6rp-launcher");
        fs::write(&old_executable, &old_launcher).expect("write old launcher");
        fs::set_permissions(&old_executable, fs::Permissions::from_mode(0o755))
            .expect("make the old launcher executable");

        let package_path = directory.path.join("package.zip");
        archive(
            &package_path,
            &[("gta6rp-launcher", new_launcher.as_bytes())],
        );

        let package_content = fs::read(&package_path).expect("read package");
        let metadata = metadata_for(&package_content);
        let verification = write_request(&directory.path, &package_path, &metadata);
        let request_path = directory.path.join("request.json");
        let marker = directory.path.join("ready.marker");

        let error = run_in(
            &request_path,
            &verification,
            &install_root,
            &marker,
            "gta6rp-launcher",
        )
        .expect_err("the update must fail");
        assert!(
            error.contains("rollback failed"),
            "the rollback failure must be reported: {error}"
        );
        assert!(
            error.contains("installed launcher was started"),
            "the installed launcher must be started: {error}"
        );
        assert!(
            install_root.join("restarted").is_file(),
            "the installed executable must be running"
        );
        let has_journal = fs::read_dir(&install_root)
            .expect("read the installation root")
            .filter_map(Result::ok)
            .any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".gta6rp-journal-")
            });
        assert!(
            has_journal,
            "the journal must stay when the rollback failed"
        );
    }

    /// A package that is rejected before the installation is changed must
    /// start the installed launcher again.
    ///
    /// The launcher hands the control over to the updater and closes, so a
    /// package that does not match its signature must not leave the user
    /// without a launcher.
    #[cfg(unix)]
    #[test]
    fn starts_the_installed_launcher_when_the_package_is_rejected() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDir::new("rejected");
        let install_root = directory.path.join("install");
        fs::create_dir_all(&install_root).expect("install root");

        let old_launcher = "#!/bin/sh\ntouch \"$(dirname \"$0\")/started\"\nsleep 5\n".to_owned();
        let old_executable = install_root.join("gta6rp-launcher");
        fs::write(&old_executable, &old_launcher).expect("write old launcher");
        fs::set_permissions(&old_executable, fs::Permissions::from_mode(0o755))
            .expect("make the old launcher executable");

        let package_path = directory.path.join("package.zip");
        archive(&package_path, &[("gta6rp-launcher", b"new launcher")]);

        let package_content = fs::read(&package_path).expect("read package");
        let metadata = metadata_for(&package_content);
        // The request is signed with another key, so the updater rejects it.
        let (signing, _) = SigningKeyHandle::generate(RELEASE_KEY_ID).expect("key pair");
        let mut signed = metadata.clone();
        sign_release_metadata(&mut signed, &signing).expect("sign");
        let request = serde_json::json!({
            "package_path": package_path.to_string_lossy(),
            "metadata": signed,
        });
        let request_path = directory.path.join("request.json");
        fs::write(
            &request_path,
            serde_json::to_vec_pretty(&request).expect("serialize request"),
        )
        .expect("write request");

        let (_, verification) = SigningKeyHandle::generate(RELEASE_KEY_ID).expect("key pair");
        let marker = directory.path.join("ready.marker");

        let error = run_in(
            &request_path,
            &VerificationKeySet::from_key(verification),
            &install_root,
            &marker,
            "gta6rp-launcher",
        )
        .expect_err("the package must be rejected");
        assert!(error.contains("signature"), "unexpected error: {error}");
        assert_eq!(
            fs::read_to_string(&old_executable).expect("read installed launcher"),
            old_launcher,
            "the installation must not be changed"
        );
        assert!(
            install_root.join("started").is_file(),
            "the installed launcher must be started again"
        );
    }

    /// An interrupted update must be restored the next time the updater runs.
    #[cfg(unix)]
    #[test]
    fn recovers_an_interrupted_update() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDir::new("recover");
        let install_root = directory.path.join("install");
        fs::create_dir_all(&install_root).expect("install root");

        let old_launcher = "#!/bin/sh\ntouch \"$(dirname \"$0\")/started\"\nsleep 5\n".to_owned();
        let old_executable = install_root.join("gta6rp-launcher");
        fs::write(&old_executable, &old_launcher).expect("write old launcher");
        fs::set_permissions(&old_executable, fs::Permissions::from_mode(0o755))
            .expect("make the old launcher executable");

        // The state an interrupted update leaves behind: the new file is in
        // place, the previous one is in the backup area, and the journal
        // describes both.
        let backup = install_root.join(".gta6rp-backup-1.0.0-test");
        fs::create_dir_all(&backup).expect("backup");
        fs::copy(&old_executable, backup.join("gta6rp-launcher")).expect("write backup");
        fs::write(&old_executable, b"new launcher").expect("write new launcher");
        let journal = install_root.join(".gta6rp-journal-1.0.0-test.json");
        fs::write(
            &journal,
            serde_json::to_vec_pretty(&vec![serde_json::json!({
                "type": "FileWritten",
                "path": "gta6rp-launcher",
                "size": old_launcher.len(),
                "backup": "gta6rp-launcher",
            })])
            .expect("serialize journal"),
        )
        .expect("write journal");

        recover(&install_root, "gta6rp-launcher").expect("the update must be recovered");

        let installed = fs::read_to_string(&old_executable).expect("read installed launcher");
        assert_eq!(
            installed, old_launcher,
            "the previous launcher must be restored"
        );
        assert!(
            !journal.exists(),
            "the journal must be removed after the recovery"
        );
        assert!(
            install_root.join("started").is_file(),
            "the launcher must be started again"
        );
    }

    /// A recovery without a backup must not delete the installed file.
    #[cfg(unix)]
    #[test]
    fn a_recovery_without_a_backup_keeps_the_installed_file() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDir::new("recover-no-backup");
        let install_root = directory.path.join("install");
        fs::create_dir_all(&install_root).expect("install root");

        let launcher = install_root.join("gta6rp-launcher");
        let script = "#!/bin/sh\ntouch \"$(dirname \"$0\")/started\"\nsleep 5\n";
        fs::write(&launcher, script).expect("write launcher");
        fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755))
            .expect("make the launcher executable");

        // The journal describes a replaced file, but the backup area is gone.
        let journal = install_root.join(".gta6rp-journal-1.0.0-test.json");
        fs::write(
            &journal,
            serde_json::to_vec_pretty(&vec![serde_json::json!({
                "type": "FileWritten",
                "path": "gta6rp-launcher",
                "size": script.len(),
                "backup": "gta6rp-launcher",
            })])
            .expect("serialize journal"),
        )
        .expect("write journal");

        let error = recover(&install_root, "gta6rp-launcher")
            .expect_err("a recovery without a backup must fail");
        assert!(error.contains("backup"), "unexpected error: {error}");
        assert!(launcher.is_file(), "the installed file must not be deleted");
        assert!(
            journal.exists(),
            "the journal must stay, so the recovery can be tried again"
        );
        assert!(
            install_root.join("started").is_file(),
            "the launcher must be started, so the user sees the report"
        );
    }

    /// The recovery starts the launcher even when there is nothing to restore.
    #[cfg(unix)]
    #[test]
    fn the_recovery_starts_the_launcher_without_a_journal() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDir::new("recover-empty");
        let install_root = directory.path.join("install");
        fs::create_dir_all(&install_root).expect("install root");

        let launcher = install_root.join("gta6rp-launcher");
        fs::write(
            &launcher,
            "#!/bin/sh\ntouch \"$(dirname \"$0\")/started\"\nsleep 5\n",
        )
        .expect("write launcher");
        fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755))
            .expect("make the launcher executable");

        recover(&install_root, "gta6rp-launcher").expect("the recovery must succeed");

        assert!(
            install_root.join("started").is_file(),
            "the launcher must be started again"
        );
    }

    /// An update must not be installed over an interrupted update of another
    /// version: the leftover journal would roll the new installation back.
    #[cfg(unix)]
    #[test]
    fn recovers_an_interrupted_update_before_installing_another() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDir::new("install-over-journal");
        let install_root = directory.path.join("install");
        fs::create_dir_all(&install_root).expect("install root");

        let old_launcher = "#!/bin/sh\ntouch \"$(dirname \"$0\")/started\"\nsleep 5\n".to_owned();
        let old_executable = install_root.join("gta6rp-launcher");
        fs::write(&old_executable, &old_launcher).expect("write old launcher");
        fs::set_permissions(&old_executable, fs::Permissions::from_mode(0o755))
            .expect("make the old launcher executable");

        // An interrupted update of an older version left its journal and its
        // backup behind, and its new file is in place.
        let backup = install_root.join(".gta6rp-backup-0.9.0-old");
        fs::create_dir_all(&backup).expect("backup");
        let backup_launcher = backup.join("gta6rp-launcher");
        fs::write(&backup_launcher, &old_launcher).expect("write backup");
        fs::set_permissions(&backup_launcher, fs::Permissions::from_mode(0o755))
            .expect("keep the backup launcher executable");
        fs::write(&old_executable, b"half installed launcher").expect("write new file");
        let journal = install_root.join(".gta6rp-journal-0.9.0-old.json");
        fs::write(
            &journal,
            serde_json::to_vec_pretty(&vec![serde_json::json!({
                "type": "FileWritten",
                "path": "gta6rp-launcher",
                "size": old_launcher.len(),
                "backup": "gta6rp-launcher",
                "backup_size": old_launcher.len(),
            })])
            .expect("serialize journal"),
        )
        .expect("write journal");

        let package_path = directory.path.join("package.zip");
        let new_launcher = "#!/bin/sh\nsleep 5\n".to_owned();
        archive(
            &package_path,
            &[("gta6rp-launcher", new_launcher.as_bytes())],
        );
        let package_content = fs::read(&package_path).expect("read package");
        let metadata = metadata_for(&package_content);
        let verification = write_request(&directory.path, &package_path, &metadata);
        let request_path = directory.path.join("request.json");
        let marker = directory.path.join("ready.marker");

        let error = run_in(
            &request_path,
            &verification,
            &install_root,
            &marker,
            "gta6rp-launcher",
        )
        .expect_err("an update over an interrupted one must be refused");
        assert!(
            error.contains("recovered first"),
            "unexpected error: {error}"
        );
        assert!(
            !journal.exists(),
            "the interrupted update must be recovered instead of being left behind"
        );
        assert_eq!(
            fs::read_to_string(&old_executable).expect("read installed launcher"),
            old_launcher,
            "the interrupted update must be rolled back"
        );
        assert!(
            install_root.join("started").is_file(),
            "the restored launcher must be started again"
        );
    }

    /// The launcher reads the failure report once when it starts, so the
    /// report must exist on disk before the restored launcher is started.
    #[cfg(unix)]
    #[test]
    fn the_failure_report_is_written_before_the_restored_launcher_starts() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDir::new("report-before-start");
        let install_root = directory.path.join("install");
        fs::create_dir_all(&install_root).expect("install root");
        let report = directory.path.join("errors").join("last-update-error.txt");

        // The restored launcher records whether the report was there when it
        // started.
        let old_launcher = format!(
            "#!/bin/sh\n\
             dir=$(dirname \"$0\")\n\
             if [ -f \"{}\" ]; then\n\
               touch \"$dir/saw-report\"\n\
             fi\n\
             sleep 5\n",
            report.display()
        );
        let old_executable = install_root.join("gta6rp-launcher");
        fs::write(&old_executable, &old_launcher).expect("write old launcher");
        fs::set_permissions(&old_executable, fs::Permissions::from_mode(0o755))
            .expect("make the old launcher executable");

        let staging = directory.path.join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(staging.join("gta6rp-launcher"), b"new launcher").expect("write new file");

        let root = gta6rp_installation::SafeRoot::open(&install_root).expect("open root");
        let paths =
            gta6rp_installation::update_paths(root.root(), &update_tag(&metadata_for(b"package")));
        let files = vec![StagedFile {
            path: gta6rp_domain::path::RelativePath::parse("gta6rp-launcher").expect("valid path"),
            source: staging.join("gta6rp-launcher"),
        }];
        let mut journal =
            gta6rp_installation::InstallJournal::create(&paths.journal).expect("journal");
        gta6rp_installation::apply_staged_files(&root, &files, &paths.backup, &mut journal)
            .expect("apply");
        let marker = directory.path.join("ready.marker");

        let outcome = restore(
            &root,
            &journal,
            &paths,
            "gta6rp-launcher",
            &marker,
            "the new launcher failed",
            Some(&report),
        );

        assert!(
            outcome.contains("restored"),
            "the previous launcher must be restored: {outcome}"
        );
        assert!(
            install_root.join("saw-report").is_file(),
            "the launcher must see the report when it starts"
        );
        let content = fs::read_to_string(&report).expect("read report");
        assert!(
            content.contains("the new launcher failed"),
            "unexpected report: {content}"
        );
    }

    /// Only transient failures are repeated: a missing file or a digest
    /// mismatch does not change by trying again.
    #[test]
    fn retries_only_transient_errors() {
        use gta6rp_installation::InstallError;
        use std::{io, path::PathBuf};

        let path = PathBuf::from("launcher.exe");
        assert!(!is_retryable(&InstallError::NotFound(path.clone())));
        assert!(!is_retryable(&InstallError::Io {
            path: path.clone(),
            source: io::Error::new(io::ErrorKind::NotFound, "missing"),
        }));
        assert!(!is_retryable(&InstallError::Io {
            path: path.clone(),
            source: io::Error::new(io::ErrorKind::InvalidData, "digest mismatch"),
        }));
        assert!(is_retryable(&InstallError::Io {
            path: path.clone(),
            source: io::Error::new(io::ErrorKind::PermissionDenied, "in use"),
        }));
        assert!(is_retryable(&InstallError::PermissionDenied(path)));
    }

    /// Write the handoff request for a package and return the trusted key set
    /// that matches its signature.
    #[cfg(unix)]
    fn write_request(
        directory: &Path,
        package_path: &Path,
        metadata: &ReleaseMetadata,
    ) -> gta6rp_update_engine::VerificationKeySet {
        let (signing, verification) = SigningKeyHandle::generate(RELEASE_KEY_ID).expect("key pair");
        let mut metadata = metadata.clone();
        sign_release_metadata(&mut metadata, &signing).expect("sign");

        let request = serde_json::json!({
            "package_path": package_path.to_string_lossy(),
            "metadata": metadata,
        });
        fs::write(
            directory.join("request.json"),
            serde_json::to_vec_pretty(&request).expect("serialize request"),
        )
        .expect("write request");

        VerificationKeySet::from_key(verification)
    }
}
