//! Extraction of the launcher release package.
//!
//! The package is a zip archive with the files of the new launcher. The
//! extraction refuses everything that could write outside the staging
//! directory: absolute paths, parent traversal, symbolic links, and entries
//! that are neither a file nor a directory.

use std::{
    fs::{self, File},
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};
use zip::ZipArchive;

/// The largest total size of the unpacked content.
///
/// The package is signed, so its content is trusted, but a limit keeps a
/// mistake in the publishing process from filling the disk.
const MAX_UNPACKED_SIZE: u64 = 1024 * 1024 * 1024;
/// The largest number of entries in the package.
const MAX_ENTRIES: usize = 10_000;

/// A file that was extracted from the package.
#[derive(Clone, Debug)]
pub struct ExtractedFile {
    /// Path of the file relative to the extraction directory.
    pub relative_path: PathBuf,
    /// Absolute path of the extracted file.
    pub path: PathBuf,
    /// The SHA-256 digest of the content of the file.
    ///
    /// The digest is computed from the bytes of the archive entry while the
    /// file is written, so the file on disk can be compared with the content
    /// of the package.
    pub sha256: String,
}

/// Extract the archive into `destination`.
///
/// # Errors
/// Returns a description of the failure when the archive cannot be read, an
/// entry has an unsafe name, or a file cannot be written.
#[cfg(test)]
pub fn extract(archive_path: &Path, destination: &Path) -> Result<Vec<ExtractedFile>, String> {
    let file = File::open(archive_path)
        .map_err(|error| format!("cannot open the release package: {error}"))?;
    extract_from(file, destination)
}

/// Extract the archive from an open reader into `destination`.
///
/// The reader is used as it is: the updater verifies the digest of the
/// package and unpacks the same open file, so the package cannot be replaced
/// between the check and the unpacking.
///
/// # Errors
/// Returns a description of the failure when the archive cannot be read, an
/// entry has an unsafe name, or a file cannot be written.
pub fn extract_from<R: Read + Seek>(
    reader: R,
    destination: &Path,
) -> Result<Vec<ExtractedFile>, String> {
    let mut archive = ZipArchive::new(reader)
        .map_err(|error| format!("cannot read the release package: {error}"))?;

    fs::create_dir_all(destination)
        .map_err(|error| format!("cannot create the staging directory: {error}"))?;
    let destination = fs::canonicalize(destination)
        .map_err(|error| format!("cannot resolve the staging directory: {error}"))?;

    let mut extracted = Vec::new();
    let mut unpacked_size = 0_u64;
    if archive.len() > MAX_ENTRIES {
        return Err(format!(
            "the package has {} entries, more than {MAX_ENTRIES} are allowed",
            archive.len()
        ));
    }
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("cannot read an archive entry: {error}"))?;
        let name = entry
            .name()
            .map_err(|error| format!("cannot read an archive entry name: {error}"))?
            .into_owned();

        if entry.is_symlink() {
            return Err(format!("the package contains a symbolic link: {name}"));
        }

        let relative_path = safe_relative_path(&name)
            .ok_or_else(|| format!("the package contains an unsafe path: {name}"))?;
        let target = destination.join(&relative_path);
        if !target.starts_with(&destination) {
            return Err(format!("the package contains an unsafe path: {name}"));
        }

        if entry.is_dir() {
            fs::create_dir_all(&target)
                .map_err(|error| format!("cannot create {name}: {error}"))?;
            continue;
        }
        if !entry.is_file() {
            return Err(format!("the package contains an unsupported entry: {name}"));
        }

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("cannot create {name}: {error}"))?;
        }
        // The size of the entry is checked before it is written, so a package
        // that is too large is refused instead of filling the disk.
        let expected = entry.size();
        let allowed = MAX_UNPACKED_SIZE.saturating_sub(unpacked_size);
        if expected > allowed {
            return Err(format!(
                "the package unpacks to more than {MAX_UNPACKED_SIZE} bytes"
            ));
        }
        let mut output =
            File::create(&target).map_err(|error| format!("cannot create {name}: {error}"))?;
        // The digest is computed from the bytes of the entry while the file is
        // written: it ties the file on disk to the content of the package.
        let mut hasher = Sha256::new();
        let mut buffer = vec![0_u8; 64 * 1024];
        let mut written = 0_u64;
        loop {
            let read = entry
                .read(&mut buffer)
                .map_err(|error| format!("cannot unpack {name}: {error}"))?;
            if read == 0 {
                break;
            }
            written += u64::try_from(read).unwrap_or(u64::MAX);
            if written > allowed {
                // The entry is larger than it announced: the limit still
                // holds, the package is refused.
                return Err(format!(
                    "the package unpacks to more than {MAX_UNPACKED_SIZE} bytes"
                ));
            }
            output
                .write_all(&buffer[..read])
                .map_err(|error| format!("cannot unpack {name}: {error}"))?;
            hasher.update(&buffer[..read]);
        }
        if written != expected {
            return Err(format!(
                "the package entry {name} has {written} bytes instead of {expected}"
            ));
        }
        unpacked_size = unpacked_size.saturating_add(written);
        drop(output);
        apply_permissions(&target, entry.unix_mode());

        extracted.push(ExtractedFile {
            relative_path,
            path: target,
            sha256: hex::encode(hasher.finalize()),
        });
    }

    Ok(extracted)
}

/// Keep the executable bit of an archive entry.
///
/// A package that was built on Windows carries no Unix permissions, so the
/// mode is only applied when the archive has one.
#[cfg(unix)]
fn apply_permissions(path: &Path, mode: Option<u32>) {
    use std::os::unix::fs::PermissionsExt;

    let Some(mode) = mode else {
        return;
    };
    let permissions = fs::Permissions::from_mode(mode & 0o777);
    let _ = fs::set_permissions(path, permissions);
}

/// Keep the executable bit of an archive entry.
///
/// # Errors
/// Never fails: the permissions are a convenience, not a requirement.
#[cfg(not(unix))]
fn apply_permissions(path: &Path, _mode: Option<u32>) {
    let _ = path;
}

/// The relative path of an archive entry, if it is safe to write.
///
/// Absolute paths, parent traversal, drive prefixes, and control characters
/// are rejected. Separators are normalised to `/` so the path can be checked
/// by the installation root.
fn safe_relative_path(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('\0') {
        return None;
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return None;
    }

    let mut normalized = Vec::new();
    for segment in name.split(['/', '\\']) {
        match segment {
            "" | "." => {}
            ".." => return None,
            other => {
                let bytes = other.as_bytes();
                if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
                    return None;
                }
                if other.chars().any(char::is_control) {
                    return None;
                }
                normalized.push(other);
            }
        }
    }
    if normalized.is_empty() {
        return None;
    }

    Some(PathBuf::from(normalized.join("/")))
}

#[cfg(test)]
mod tests {
    use super::{MAX_ENTRIES, extract, safe_relative_path};
    use std::{
        fs,
        io::Write,
        path::PathBuf,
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
                "gta6rp-package-test-{tag}-{}-{counter}",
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
    fn archive(path: &PathBuf, entries: &[(&str, &[u8])]) {
        let file = fs::File::create(path).expect("create archive");
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for (name, content) in entries {
            writer.start_file(*name, options).expect("start entry");
            writer.write_all(content).expect("write entry");
        }
        writer.finish().expect("finish archive");
    }

    #[test]
    fn extracts_the_files_of_the_package() {
        let directory = TestDir::new("extract");
        let archive_path = directory.path.join("package.zip");
        archive(
            &archive_path,
            &[("launcher.exe", b"binary"), ("assets/icon.png", b"icon")],
        );

        let destination = directory.path.join("staging");
        let extracted = extract(&archive_path, &destination).expect("extract");

        assert_eq!(extracted.len(), 2);
        assert_eq!(
            fs::read(destination.join("launcher.exe")).expect("read"),
            b"binary"
        );
        assert_eq!(
            fs::read(destination.join("assets/icon.png")).expect("read"),
            b"icon"
        );
    }

    #[test]
    fn rejects_an_entry_that_leaves_the_destination() {
        let directory = TestDir::new("traversal");
        let archive_path = directory.path.join("package.zip");
        archive(&archive_path, &[("../escape.txt", b"escape")]);

        let destination = directory.path.join("staging");
        let error = extract(&archive_path, &destination).expect_err("must reject");
        assert!(error.contains("unsafe path"), "unexpected error: {error}");
    }

    #[test]
    fn rejects_an_absolute_entry_path() {
        let directory = TestDir::new("absolute");
        let archive_path = directory.path.join("package.zip");
        archive(&archive_path, &[("/etc/passwd", b"escape")]);

        let destination = directory.path.join("staging");
        let error = extract(&archive_path, &destination).expect_err("must reject");
        assert!(error.contains("unsafe path"), "unexpected error: {error}");
    }

    #[test]
    fn normalises_the_separators_of_an_entry_path() {
        let directory = TestDir::new("separators");
        let archive_path = directory.path.join("package.zip");
        archive(&archive_path, &[("assets\\icon.png", b"icon")]);

        let destination = directory.path.join("staging");
        let extracted = extract(&archive_path, &destination).expect("extract");

        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].relative_path, PathBuf::from("assets/icon.png"));
        assert_eq!(
            fs::read(destination.join("assets/icon.png")).expect("read"),
            b"icon"
        );
    }

    #[cfg(unix)]
    #[test]
    fn keeps_the_executable_bit_of_a_unix_entry() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDir::new("exec-mode");
        let archive_path = directory.path.join("package.zip");
        let file = fs::File::create(&archive_path).expect("create archive");
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .unix_permissions(0o755);
        writer
            .start_file("gta6rp-launcher", options)
            .expect("start entry");
        writer.write_all(b"binary").expect("write entry");
        writer.finish().expect("finish archive");

        let destination = directory.path.join("staging");
        extract(&archive_path, &destination).expect("extract");
        let mode = fs::metadata(destination.join("gta6rp-launcher"))
            .expect("read extracted file")
            .permissions()
            .mode();
        assert_ne!(
            mode & 0o111,
            0,
            "the executable bit must survive extraction"
        );
    }

    #[test]
    fn rejects_a_package_with_too_many_entries() {
        let directory = TestDir::new("entries");
        let archive_path = directory.path.join("package.zip");
        let entries: Vec<(String, Vec<u8>)> = (0..=MAX_ENTRIES)
            .map(|index| (format!("file-{index}.txt"), Vec::new()))
            .collect();
        let file = fs::File::create(&archive_path).expect("create archive");
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for (name, content) in &entries {
            writer
                .start_file(name.as_str(), options)
                .expect("start entry");
            writer.write_all(content).expect("write entry");
        }
        writer.finish().expect("finish archive");

        let destination = directory.path.join("staging");
        let error = extract(&archive_path, &destination).expect_err("must reject");
        assert!(error.contains("entries"), "unexpected error: {error}");
    }

    #[test]
    fn rejects_unsafe_entry_names() {
        for name in [
            "",
            "..",
            "../escape",
            "a/../../escape",
            "/absolute",
            "\\absolute",
            "C:/windows",
            "a/../b",
        ] {
            assert!(
                safe_relative_path(name).is_none(),
                "{name} must be rejected"
            );
        }
    }
}
