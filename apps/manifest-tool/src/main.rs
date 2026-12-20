//! Manifest CLI for GTA6RP releases (MVP 10.2, local part).
//!
//! Scans a release directory into a validated manifest, signs it with a local
//! Ed25519 key, verifies a manifest against trusted keys, and checks a
//! directory against a manifest. Uploading objects and publishing metadata
//! belong to the admin API (MVP 10.1) and are not implemented here.

mod scan;

use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};

use gta6rp_manifest_engine::{Channel, MANIFEST_SCHEMA_VERSION, Manifest, ManifestId, Platform};
use gta6rp_verification::{
    SigningKeyHandle, VerificationKeySet, VerificationResult, sign_manifest,
};

/// Environment variable holding the hex-encoded Ed25519 signing seed.
const SIGNING_KEY_ENV: &str = "GTA6RP_MANIFEST_SIGNING_KEY";
/// Default key ID recorded in a manifest signature.
const DEFAULT_KEY_ID: &str = "release-key-1";
/// Exit code for a malformed command line.
const USAGE_EXIT_CODE: u8 = 2;

const BUILD_OPTIONS: &[&str] = &[
    "source",
    "out",
    "manifest-id",
    "channel",
    "platform",
    "created-at",
    "base-url",
];
const SIGN_OPTIONS: &[&str] = &["manifest", "out", "key-id"];
const VERIFY_OPTIONS: &[&str] = &["manifest", "keys"];
const CHECK_OPTIONS: &[&str] = &["manifest", "source"];

const USAGE: &str = "\
usage:
  gta6rp-manifest build --source <dir> --out <manifest.json> \
--manifest-id <id> --channel <channel> --platform <platform> \
--created-at <rfc3339> --base-url <https-url>
  gta6rp-manifest sign --manifest <manifest.json> [--out <signed.json>] [--key-id <id>]
  gta6rp-manifest verify --manifest <manifest.json> --keys <key_id:hex[,key_id:hex...]>
  gta6rp-manifest check --manifest <manifest.json> --source <dir>

The signing seed for 'sign' is read from GTA6RP_MANIFEST_SIGNING_KEY as 64 hex
characters; the key ID defaults to release-key-1. Only local operations are
implemented: upload and publish need the admin API.";

/// Failure of a command, split by whether the command line itself was wrong.
#[derive(Debug)]
enum ToolError {
    Usage(String),
    Failure(String),
}

impl ToolError {
    fn failure(message: impl Into<String>) -> Self {
        Self::Failure(message.into())
    }

    fn exit_code(&self) -> u8 {
        match self {
            Self::Usage(_) => USAGE_EXIT_CODE,
            Self::Failure(_) => 1,
        }
    }
}

impl fmt::Display for ToolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(message) | Self::Failure(message) => formatter.write_str(message),
        }
    }
}

fn main() -> ExitCode {
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("gta6rp-manifest: {error}");
            if matches!(&error, ToolError::Usage(_)) {
                eprintln!("{USAGE}");
            }
            ExitCode::from(error.exit_code())
        }
    }
}

fn run(arguments: &[OsString]) -> Result<(), ToolError> {
    let Some((command, rest)) = arguments.split_first() else {
        return Err(ToolError::Usage("missing command".to_owned()));
    };
    let Some(command) = command.to_str() else {
        return Err(ToolError::Usage(format!(
            "command '{}' is not valid UTF-8",
            escape_controls(&command.to_string_lossy())
        )));
    };
    match command {
        "build" => build_command(rest),
        "sign" => sign_command(rest),
        "verify" => verify_command(rest),
        "check" => check_command(rest),
        "--help" | "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(ToolError::Usage(format!("unknown command {other:?}"))),
    }
}

/// Escape control characters in untrusted text before writing a diagnostic,
/// so file names and manifest fields cannot forge output lines or inject
/// terminal escape sequences.
fn escape_controls(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control() {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    escaped
}

/// Build a failure whose detail may come from untrusted input.
fn untrusted_failure(prefix: &str, error: impl fmt::Display) -> ToolError {
    ToolError::failure(format!("{prefix}{}", escape_controls(&error.to_string())))
}

fn build_command(arguments: &[OsString]) -> Result<(), ToolError> {
    let options = parse_options(arguments, BUILD_OPTIONS)?;
    let source = Path::new(required_os(&options, "source")?);
    let out = Path::new(required_os(&options, "out")?);
    let manifest_id = ManifestId::parse(required_text(&options, "manifest-id")?)
        .map_err(|error| untrusted_failure("invalid manifest: ", error))?;
    let channel = Channel::parse(required_text(&options, "channel")?)
        .map_err(|error| untrusted_failure("invalid manifest: ", error))?;
    let platform = Platform::parse(required_text(&options, "platform")?)
        .map_err(|error| untrusted_failure("invalid manifest: ", error))?;
    let created_at = required_text(&options, "created-at")?.to_owned();
    let base_url = scan::normalise_base_url(required_text(&options, "base-url")?)?;

    let files = scan::scan_source(source, &base_url)?;
    let manifest = Manifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        manifest_id,
        channel,
        platform,
        created_at,
        files,
        signature: None,
    };
    // Parse the exact encoded manifest before writing: this applies the schema
    // validation to createdAt and the manifest-wide limits.
    let encoded = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| ToolError::failure(format!("failed to encode manifest: {error}")))?;
    let validated = Manifest::from_json(&encoded)
        .map_err(|error| untrusted_failure("generated manifest is invalid: ", error))?;
    write_manifest(&validated, out)?;
    println!(
        "wrote manifest with {} files: {}",
        validated.files.len(),
        out.display()
    );
    Ok(())
}

fn sign_command(arguments: &[OsString]) -> Result<(), ToolError> {
    let options = parse_options(arguments, SIGN_OPTIONS)?;
    let manifest_path = Path::new(required_os(&options, "manifest")?);
    let output_path = optional_os(&options, "out").map_or(manifest_path, Path::new);
    let key_id = optional_text(&options, "key-id")?.unwrap_or(DEFAULT_KEY_ID);

    let mut manifest = read_manifest(manifest_path)?;
    let signing_key = signing_key_from_env(key_id)?;
    sign_manifest(&mut manifest, &signing_key)
        .map_err(|error| untrusted_failure("failed to sign manifest: ", error))?;
    write_manifest(&manifest, output_path)?;
    println!("signed manifest: {}", output_path.display());
    Ok(())
}

fn signing_key_from_env(key_id: &str) -> Result<SigningKeyHandle, ToolError> {
    let raw = env::var(SIGNING_KEY_ENV).map_err(|error| match error {
        env::VarError::NotPresent => ToolError::failure(format!("{SIGNING_KEY_ENV} is not set")),
        env::VarError::NotUnicode(_) => {
            ToolError::failure(format!("{SIGNING_KEY_ENV} is not valid Unicode"))
        }
    })?;
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(ToolError::failure(format!(
            "{SIGNING_KEY_ENV} must not be empty"
        )));
    }
    if raw.len() != 64 {
        return Err(ToolError::failure(format!(
            "{SIGNING_KEY_ENV} must be 64 hex characters"
        )));
    }
    // The decoder error is deliberately discarded so key material never
    // appears in diagnostics.
    let seed = hex::decode(raw)
        .map_err(|_| ToolError::failure(format!("{SIGNING_KEY_ENV} must be 64 hex characters")))?;
    SigningKeyHandle::from_bytes(key_id, &seed)
        .map_err(|error| untrusted_failure("invalid signing key: ", error))
}

fn verify_command(arguments: &[OsString]) -> Result<(), ToolError> {
    let options = parse_options(arguments, VERIFY_OPTIONS)?;
    let manifest_path = Path::new(required_os(&options, "manifest")?);
    let keys_spec = required_text(&options, "keys")?;
    let trusted = VerificationKeySet::from_spec(keys_spec)
        .map_err(|error| untrusted_failure("invalid trusted keys: ", error))?;
    let manifest = read_manifest(manifest_path)?;
    let result = trusted
        .verify_manifest(&manifest)
        .map_err(|error| untrusted_failure("cannot verify manifest: ", error))?;

    match result {
        VerificationResult::Valid => {
            let key_id = manifest
                .signature
                .as_ref()
                .map_or("", |signature| signature.key_id.as_str());
            println!("signature is valid (key ID {})", escape_controls(key_id));
            Ok(())
        }
        VerificationResult::Invalid { reason } => {
            Err(untrusted_failure("signature is invalid: ", reason))
        }
    }
}

fn check_command(arguments: &[OsString]) -> Result<(), ToolError> {
    let options = parse_options(arguments, CHECK_OPTIONS)?;
    let manifest_path = Path::new(required_os(&options, "manifest")?);
    let source = Path::new(required_os(&options, "source")?);
    let manifest = read_manifest(manifest_path)?;

    let mismatches = scan::check_source(&manifest, source)?;
    if mismatches.is_empty() {
        println!("checked {} files: all match", manifest.files.len());
        return Ok(());
    }
    let mut message = format!(
        "manifest check failed with {} mismatches:",
        mismatches.len()
    );
    for mismatch in mismatches {
        message.push_str("\n  ");
        message.push_str(&escape_controls(&mismatch));
    }
    Err(ToolError::failure(message))
}

fn read_manifest(path: &Path) -> Result<Manifest, ToolError> {
    let bytes = fs::read(path).map_err(|error| {
        ToolError::failure(format!(
            "cannot read manifest {}: {error}",
            escape_controls(&path.display().to_string())
        ))
    })?;
    Manifest::from_json(&bytes).map_err(|error| {
        let detail = format!("invalid manifest {}: {error}", path.display());
        ToolError::failure(escape_controls(&detail))
    })
}

fn write_manifest(manifest: &Manifest, path: &Path) -> Result<(), ToolError> {
    let mut bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|error| ToolError::failure(format!("failed to encode manifest: {error}")))?;
    bytes.push(b'\n');
    // Write next to the destination and rename so a failed or interrupted
    // write never leaves a truncated manifest, including for in-place signing.
    let temporary = temporary_path_for(path)?;
    let result = write_temporary_manifest(&temporary, &bytes).and_then(|()| {
        fs::rename(&temporary, path).inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
    });
    result.map_err(|error| {
        ToolError::failure(format!(
            "cannot write manifest {}: {error}",
            escape_controls(&path.display().to_string())
        ))
    })
}

fn write_temporary_manifest(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}

fn temporary_path_for(path: &Path) -> Result<PathBuf, ToolError> {
    static NEXT_TEMPORARY: AtomicU64 = AtomicU64::new(0);
    let Some(file_name) = path.file_name() else {
        return Err(ToolError::failure(format!(
            "manifest path {} has no file name",
            path.display()
        )));
    };
    let mut name = OsString::from(".");
    name.push(file_name);
    name.push(format!(
        ".tmp-{}-{}",
        std::process::id(),
        NEXT_TEMPORARY.fetch_add(1, Ordering::Relaxed)
    ));
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    Ok(parent.join(name))
}

fn parse_options(
    arguments: &[OsString],
    allowed: &[&str],
) -> Result<BTreeMap<String, OsString>, ToolError> {
    let mut options = BTreeMap::new();
    let mut index = 0;
    while index < arguments.len() {
        let Some(argument) = arguments[index].to_str() else {
            return Err(ToolError::Usage(format!(
                "unexpected argument '{}'",
                escape_controls(&arguments[index].to_string_lossy())
            )));
        };
        let Some(body) = argument.strip_prefix("--") else {
            return Err(ToolError::Usage(format!(
                "unexpected argument {argument:?}"
            )));
        };
        let (name, inline_value) = match body.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (body, None),
        };
        if name.is_empty() {
            return Err(ToolError::Usage(format!(
                "unexpected argument {argument:?}"
            )));
        }
        if !allowed.contains(&name) {
            return Err(ToolError::Usage(format!("unknown option '--{name}'")));
        }
        let value = if let Some(value) = inline_value {
            OsString::from(value)
        } else {
            index += 1;
            let Some(value) = arguments.get(index) else {
                return Err(ToolError::Usage(format!(
                    "option '--{name}' requires a value"
                )));
            };
            value.clone()
        };
        if options.insert(name.to_owned(), value).is_some() {
            return Err(ToolError::Usage(format!(
                "option '--{name}' is given more than once"
            )));
        }
        index += 1;
    }
    Ok(options)
}

fn required_os<'a>(
    options: &'a BTreeMap<String, OsString>,
    name: &str,
) -> Result<&'a OsStr, ToolError> {
    options
        .get(name)
        .map(OsString::as_os_str)
        .ok_or_else(|| ToolError::Usage(format!("missing required option '--{name}'")))
}

fn optional_os<'a>(options: &'a BTreeMap<String, OsString>, name: &str) -> Option<&'a OsStr> {
    options.get(name).map(OsString::as_os_str)
}

fn required_text<'a>(
    options: &'a BTreeMap<String, OsString>,
    name: &str,
) -> Result<&'a str, ToolError> {
    required_os(options, name)?
        .to_str()
        .ok_or_else(|| ToolError::Usage(format!("option '--{name}' must be valid UTF-8")))
}

fn optional_text<'a>(
    options: &'a BTreeMap<String, OsString>,
    name: &str,
) -> Result<Option<&'a str>, ToolError> {
    let Some(value) = optional_os(options, name) else {
        return Ok(None);
    };
    value
        .to_str()
        .map(Some)
        .ok_or_else(|| ToolError::Usage(format!("option '--{name}' must be valid UTF-8")))
}
