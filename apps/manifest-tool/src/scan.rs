//! Source directory scanning, URL construction, and the dry-run check for the
//! manifest tool.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use gta6rp_domain::path::RelativePath;
use gta6rp_manifest_engine::{
    FileDownload, MAX_MANIFEST_FILE_COUNT, MAX_MANIFEST_TOTAL_SIZE, Manifest, ManifestFile,
    ManifestUrl, Sha256Digest,
};
use sha2::{Digest, Sha256};

use crate::ToolError;

/// Size of the buffer used to hash files without loading them into memory.
const READ_BUFFER_SIZE: usize = 64 * 1024;

/// A regular file discovered while walking a source directory.
struct SourceFile {
    relative: RelativePath,
    full_path: PathBuf,
    size: u64,
}

/// Validate and normalise a base URL for download entries.
///
/// Trailing slashes are removed so that URLs are always built as
/// `<base>/<encoded relative path>` without a double slash.
pub fn normalise_base_url(input: &str) -> Result<String, ToolError> {
    if !input.starts_with("https://") {
        return Err(ToolError::failure("base URL must start with https://"));
    }
    if input.chars().any(|character| !character.is_ascii_graphic()) {
        return Err(ToolError::failure(
            "base URL must contain only visible ASCII characters",
        ));
    }
    if input
        .chars()
        .any(|character| matches!(character, '?' | '#'))
    {
        return Err(ToolError::failure(
            "base URL must not contain a query or fragment",
        ));
    }
    if input.chars().any(|character| {
        matches!(
            character,
            '\\' | '"' | '<' | '>' | '^' | '`' | '{' | '|' | '}'
        )
    }) {
        return Err(ToolError::failure(
            "base URL contains characters that are not allowed",
        ));
    }

    let trimmed = input.trim_end_matches('/');
    let Some(after_scheme) = trimmed.strip_prefix("https://") else {
        return Err(ToolError::failure(
            "base URL must include a host after https://",
        ));
    };
    let host_end = after_scheme.find('/').unwrap_or(after_scheme.len());
    if host_end == 0 {
        return Err(ToolError::failure(
            "base URL must include a host after https://",
        ));
    }
    if after_scheme[..host_end].contains('@') {
        return Err(ToolError::failure("base URL must not contain credentials"));
    }
    if after_scheme[host_end..]
        .split('/')
        .any(|segment| segment == "." || segment == "..")
    {
        return Err(ToolError::failure(
            "base URL must not contain dot path segments",
        ));
    }

    // Check the base against the manifest URL rules too (scheme and a
    // trailing slash after the host).
    let with_slash = format!("{trimmed}/");
    ManifestUrl::parse(&with_slash)
        .map_err(|error| ToolError::failure(format!("invalid base URL: {error}")))?;
    Ok(trimmed.to_owned())
}

/// Scan a source directory and produce sorted manifest file entries.
pub fn scan_source(root: &Path, base_url: &str) -> Result<Vec<ManifestFile>, ToolError> {
    let source_files = collect_source(root)?;
    let mut manifest_files = Vec::with_capacity(source_files.len());
    for file in &source_files {
        let digest = digest_file(file)?;
        let download_url = format!("{base_url}/{}", encode_path(file.relative.as_str()));
        let url = ManifestUrl::parse(&download_url).map_err(|error| {
            ToolError::failure(format!(
                "invalid download URL for '{}': {error}",
                file.relative
            ))
        })?;
        manifest_files.push(ManifestFile {
            path: file.relative.clone(),
            size: file.size,
            sha256: digest,
            download: FileDownload { url },
        });
    }
    Ok(manifest_files)
}

/// Compare a source directory with a manifest without modifying anything.
///
/// Returns a description of each mismatch: files missing from the source,
/// files not listed in the manifest, and size or SHA-256 differences.
pub fn check_source(manifest: &Manifest, root: &Path) -> Result<Vec<String>, ToolError> {
    let source_files = collect_source(root)?;
    let source: BTreeMap<&str, &SourceFile> = source_files
        .iter()
        .map(|file| (file.relative.as_str(), file))
        .collect();
    let listed: BTreeMap<&str, &ManifestFile> = manifest
        .files
        .iter()
        .map(|file| (file.path.as_str(), file))
        .collect();

    let mut mismatches = Vec::new();
    for (path, listed_file) in &listed {
        let Some(source_file) = source.get(path) else {
            mismatches.push(format!("missing from source: {path}"));
            continue;
        };
        if source_file.size != listed_file.size {
            mismatches.push(format!(
                "size mismatch for {path}: manifest {}, source {}",
                listed_file.size, source_file.size
            ));
            continue;
        }
        if digest_file(source_file)? != listed_file.sha256 {
            mismatches.push(format!("SHA-256 mismatch for {path}"));
        }
    }
    for path in source.keys() {
        if !listed.contains_key(path) {
            mismatches.push(format!("not listed in manifest: {path}"));
        }
    }
    Ok(mismatches)
}

/// Walk the source tree, rejecting links, special files, non-UTF-8 names, and
/// paths the manifest path rules would reject.
fn collect_source(root: &Path) -> Result<Vec<SourceFile>, ToolError> {
    // Lexically normalise the root so `link/` and `link/.` do not resolve a
    // directory symlink before the type check below.
    let root = root.components().as_path();
    let metadata = fs::symlink_metadata(root).map_err(|error| {
        ToolError::failure(format!(
            "cannot read source directory {}: {error}",
            root.display()
        ))
    })?;
    if metadata.file_type().is_symlink() {
        return Err(ToolError::failure(format!(
            "source directory {} must not be a symbolic link",
            root.display()
        )));
    }
    if !metadata.is_dir() {
        return Err(ToolError::failure(format!(
            "source path {} is not a directory",
            root.display()
        )));
    }

    let mut files = Vec::new();
    let mut total_size = 0_u64;
    collect_directory(root, "", &mut files, &mut total_size)?;
    files.sort_by(|left, right| left.relative.as_str().cmp(right.relative.as_str()));
    Ok(files)
}

fn collect_directory(
    directory: &Path,
    prefix: &str,
    files: &mut Vec<SourceFile>,
    total_size: &mut u64,
) -> Result<(), ToolError> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(directory).map_err(|error| {
        ToolError::failure(format!(
            "cannot read directory {}: {error}",
            directory.display()
        ))
    })? {
        entries.push(entry.map_err(|error| {
            ToolError::failure(format!(
                "cannot read an entry in {}: {error}",
                directory.display()
            ))
        })?);
    }
    entries.sort_by_key(fs::DirEntry::file_name);

    for entry in entries {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(ToolError::failure(format!(
                "directory {} contains a non-UTF-8 name",
                directory.display()
            )));
        };
        let relative_text = if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}/{name}")
        };
        let relative = RelativePath::parse(&relative_text).map_err(|error| {
            ToolError::failure(format!("invalid manifest path {relative_text:?}: {error}"))
        })?;

        let file_type = entry.file_type().map_err(|error| {
            ToolError::failure(format!("cannot inspect source entry '{relative}': {error}"))
        })?;
        if file_type.is_symlink() {
            return Err(ToolError::failure(format!(
                "source entry '{relative}' is a symbolic link; only regular files are allowed"
            )));
        }
        if file_type.is_dir() {
            collect_directory(&entry.path(), relative.as_str(), files, total_size)?;
            continue;
        }
        if !file_type.is_file() {
            return Err(ToolError::failure(format!(
                "source entry '{relative}' is not a regular file or directory"
            )));
        }

        let metadata = entry.metadata().map_err(|error| {
            ToolError::failure(format!("cannot inspect source entry '{relative}': {error}"))
        })?;
        if metadata.len() == 0 {
            return Err(ToolError::failure(format!(
                "source file '{relative}' is empty; manifest entries must have a non-zero size"
            )));
        }
        if files.len() >= MAX_MANIFEST_FILE_COUNT {
            return Err(ToolError::failure(format!(
                "source contains more than {MAX_MANIFEST_FILE_COUNT} files"
            )));
        }
        *total_size = total_size
            .checked_add(metadata.len())
            .ok_or_else(|| ToolError::failure("source total size overflows 64-bit bytes"))?;
        if *total_size > MAX_MANIFEST_TOTAL_SIZE {
            return Err(ToolError::failure(format!(
                "source total size exceeds the manifest limit of {MAX_MANIFEST_TOTAL_SIZE} bytes"
            )));
        }
        files.push(SourceFile {
            relative,
            full_path: entry.path(),
            size: metadata.len(),
        });
    }
    Ok(())
}

// Files are hashed from a reopened handle after the directory walk. The
// source tree is a local, trusted staging directory, so a concurrent swap is
// out of the threat model; the read still checks that the size matches.
fn digest_file(file: &SourceFile) -> Result<Sha256Digest, ToolError> {
    let mut handle = fs::File::open(&file.full_path).map_err(|error| {
        ToolError::failure(format!(
            "cannot open source file '{}': {error}",
            file.relative
        ))
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; READ_BUFFER_SIZE];
    let mut read_bytes = 0_u64;
    loop {
        let count = loop {
            match handle.read(&mut buffer) {
                Ok(count) => break count,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => {
                    return Err(ToolError::failure(format!(
                        "cannot read source file '{}': {error}",
                        file.relative
                    )));
                }
            }
        };
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
        let count = u64::try_from(count)
            .map_err(|_| ToolError::failure("read size does not fit in u64"))?;
        read_bytes = read_bytes.checked_add(count).ok_or_else(|| {
            ToolError::failure(format!("source file '{}' is too large", file.relative))
        })?;
        if read_bytes > file.size {
            return Err(ToolError::failure(format!(
                "source file '{}' grew while it was being read",
                file.relative
            )));
        }
    }
    if read_bytes != file.size {
        return Err(ToolError::failure(format!(
            "source file '{}' changed size while it was being read",
            file.relative
        )));
    }
    Ok(Sha256Digest::from_digest(hasher.finalize().into()))
}

/// Percent-encode a relative path for use as URL path while keeping `/`.
fn encode_path(path: &str) -> String {
    let mut encoded = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(hex_digit(byte >> 4));
            encoded.push(hex_digit(byte & 0x0f));
        }
    }
    encoded
}

fn hex_digit(nibble: u8) -> char {
    if nibble < 10 {
        char::from(b'0' + nibble)
    } else {
        char::from(b'A' + nibble - 10)
    }
}

#[cfg(test)]
mod tests {
    use super::{encode_path, normalise_base_url};

    #[test]
    fn base_url_is_normalised_without_a_trailing_slash() {
        assert_eq!(
            normalise_base_url("https://cdn.example.invalid/releases/").expect("valid base URL"),
            "https://cdn.example.invalid/releases"
        );
        assert_eq!(
            normalise_base_url("https://cdn.example.invalid").expect("valid base URL"),
            "https://cdn.example.invalid"
        );
    }

    #[test]
    fn base_url_rejects_unsafe_forms() {
        for input in [
            "",
            "http://cdn.example.invalid",
            "https://",
            "https:///path",
            "https://cdn.example.invalid/path?query=1",
            "https://cdn.example.invalid/path#fragment",
            "https://user:pass@cdn.example.invalid/path",
            "https://cdn.example.invalid/with space",
            "https://cdn.example.invalid/../releases",
            "https://cdn.example.invalid/a/./b",
            "https://cdn.example.invalid\\evil/releases",
            "https://cdn.example.invalid/\"quoted\"",
        ] {
            assert!(
                normalise_base_url(input).is_err(),
                "base URL must be rejected: {input}"
            );
        }
    }

    #[test]
    fn path_is_percent_encoded_per_component() {
        assert_eq!(encode_path("data/ground 1.bin"), "data/ground%201.bin");
        assert_eq!(encode_path("a/игра.txt"), "a/%D0%B8%D0%B3%D1%80%D0%B0.txt");
        assert_eq!(encode_path("plain-file_v1.0.bin"), "plain-file_v1.0.bin");
        assert_eq!(encode_path("a/b#c?d&e%f.txt"), "a/b%23c%3Fd%26e%25f.txt");
    }
}
