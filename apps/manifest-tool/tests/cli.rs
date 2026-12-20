use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use gta6rp_manifest_engine::{MANIFEST_SCHEMA_VERSION, Manifest};
use gta6rp_verification::SigningKeyHandle;
use sha2::{Digest, Sha256};

const SIGNING_KEY_ENV: &str = "GTA6RP_MANIFEST_SIGNING_KEY";
const KEY_ID: &str = "release-key-1";
const SEED_A: [u8; 32] = [7; 32];
const SEED_B: [u8; 32] = [9; 32];

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!(
            "gta6rp-manifest-tool-{}-{id}-{label}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn manifest_bin() -> &'static str {
    env!("CARGO_BIN_EXE_gta6rp-manifest")
}

fn run(arguments: &[String], env_vars: &[(&str, &str)]) -> Output {
    let os_arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    run_os(&os_arguments, env_vars)
}

fn run_os(arguments: &[OsString], env_vars: &[(&str, &str)]) -> Output {
    let mut command = Command::new(manifest_bin());
    command.env_remove(SIGNING_KEY_ENV);
    for (name, value) in env_vars {
        command.env(name, value);
    }
    command.args(arguments);
    command.output().expect("run gta6rp-manifest")
}

fn strings(arguments: &[&str]) -> Vec<String> {
    arguments.iter().map(|value| (*value).to_owned()).collect()
}

fn path_text(path: &Path) -> String {
    path.to_str().expect("temporary path is UTF-8").to_owned()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn describe(output: &Output) -> String {
    format!(
        "status: {:?}\nstdout: {}\nstderr: {}",
        output.status.code(),
        stdout(output),
        stderr(output)
    )
}

fn assert_success(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{}", describe(output));
}

fn assert_exit_code(output: &Output, expected: i32) {
    assert_eq!(output.status.code(), Some(expected), "{}", describe(output));
}

fn write_file(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent directory");
    }
    fs::write(path, bytes).expect("write fixture file");
}

fn seed_hex(seed: &[u8; 32]) -> String {
    hex::encode(seed)
}

fn public_hex(seed: &[u8; 32], key_id: &str) -> String {
    let signing = SigningKeyHandle::from_bytes(key_id, seed).expect("test signing key");
    hex::encode(signing.verification_key().as_bytes())
}

fn keys_spec(key_id: &str, public_hex: &str) -> String {
    format!("{key_id}:{public_hex}")
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn build_args(source: &Path, out: &Path, base_url: &str) -> Vec<String> {
    vec![
        "build".to_owned(),
        "--source".to_owned(),
        path_text(source),
        "--out".to_owned(),
        path_text(out),
        "--manifest-id".to_owned(),
        "manifest-test-001".to_owned(),
        "--channel".to_owned(),
        "stable".to_owned(),
        "--platform".to_owned(),
        "windows-x64".to_owned(),
        "--created-at".to_owned(),
        "2026-12-20T10:00:00Z".to_owned(),
        "--base-url".to_owned(),
        base_url.to_owned(),
    ]
}

fn set_option(arguments: &mut [String], name: &str, value: &str) {
    let index = arguments
        .iter()
        .position(|argument| argument == name)
        .expect("option is present");
    value.clone_into(&mut arguments[index + 1]);
}

fn remove_option(arguments: &mut Vec<String>, name: &str) {
    let index = arguments
        .iter()
        .position(|argument| argument == name)
        .expect("option is present");
    arguments.drain(index..=index + 1);
}

fn sign_args(manifest: &Path, extra: &[&str]) -> Vec<String> {
    let mut arguments = vec![
        "sign".to_owned(),
        "--manifest".to_owned(),
        path_text(manifest),
    ];
    for value in extra {
        arguments.push((*value).to_owned());
    }
    arguments
}

fn verify_args(manifest: &Path, keys: &str) -> Vec<String> {
    vec![
        "verify".to_owned(),
        "--manifest".to_owned(),
        path_text(manifest),
        "--keys".to_owned(),
        keys.to_owned(),
    ]
}

fn check_args(manifest: &Path, source: &Path) -> Vec<String> {
    vec![
        "check".to_owned(),
        "--manifest".to_owned(),
        path_text(manifest),
        "--source".to_owned(),
        path_text(source),
    ]
}

fn prepare_built_manifest(temp: &TempDir) -> (PathBuf, PathBuf) {
    let source = temp.path().join("source");
    write_file(&source, "data/file.bin", b"payload");
    let manifest = temp.path().join("manifest.json");
    let output = run(
        &build_args(&source, &manifest, "https://cdn.example.invalid/releases"),
        &[],
    );
    assert_success(&output);
    (source, manifest)
}

#[test]
fn build_sign_verify_round_trip() {
    let temp = TempDir::new("round-trip");
    let source = temp.path().join("source");
    write_file(&source, "zeta.bin", b"last file");
    write_file(&source, "alpha/one.txt", b"hello world");
    write_file(&source, "alpha/two words.txt", b"with space");
    let manifest_path = temp.path().join("manifest.json");

    let output = run(
        &build_args(
            &source,
            &manifest_path,
            "https://cdn.example.invalid/releases/",
        ),
        &[],
    );
    assert_success(&output);

    let built = Manifest::from_json(&fs::read(&manifest_path).expect("read built manifest"))
        .expect("built manifest is valid");
    assert_eq!(built.schema_version, MANIFEST_SCHEMA_VERSION);
    assert_eq!(built.manifest_id.as_str(), "manifest-test-001");
    assert_eq!(built.channel.as_str(), "stable");
    assert_eq!(built.platform.as_str(), "windows-x64");
    assert_eq!(built.created_at, "2026-12-20T10:00:00Z");
    assert!(built.signature.is_none());

    let paths: Vec<&str> = built.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(
        paths,
        vec!["alpha/one.txt", "alpha/two words.txt", "zeta.bin"]
    );
    assert_eq!(built.files[0].size, 11);
    assert_eq!(built.files[0].sha256.as_str(), sha256_hex(b"hello world"));
    assert_eq!(
        built.files[0].download.url.as_str(),
        "https://cdn.example.invalid/releases/alpha/one.txt"
    );
    assert_eq!(
        built.files[1].download.url.as_str(),
        "https://cdn.example.invalid/releases/alpha/two%20words.txt"
    );
    assert_eq!(built.files[2].size, 9);
    assert_eq!(built.files[2].sha256.as_str(), sha256_hex(b"last file"));
    assert_eq!(
        built.files[2].download.url.as_str(),
        "https://cdn.example.invalid/releases/zeta.bin"
    );

    let signed_path = temp.path().join("signed.json");
    let secret = seed_hex(&SEED_A);
    let output = run(
        &sign_args(&manifest_path, &["--out", &path_text(&signed_path)]),
        &[(SIGNING_KEY_ENV, &secret)],
    );
    assert_success(&output);

    let signed = Manifest::from_json(&fs::read(&signed_path).expect("read signed manifest"))
        .expect("signed manifest is valid");
    let signature = signed.signature.as_ref().expect("signature is present");
    assert_eq!(signature.algorithm, "Ed25519");
    assert_eq!(signature.key_id, KEY_ID);
    assert_eq!(signature.value.len(), 128);
    assert_eq!(signed.manifest_id.as_str(), built.manifest_id.as_str());

    let keys = keys_spec(KEY_ID, &public_hex(&SEED_A, KEY_ID));
    let output = run(&verify_args(&signed_path, &keys), &[]);
    assert_success(&output);
    assert!(stdout(&output).contains("signature is valid"));
}

#[test]
fn sign_without_out_rewrites_the_manifest_in_place() {
    let temp = TempDir::new("sign-in-place");
    let (_, manifest_path) = prepare_built_manifest(&temp);
    let secret = seed_hex(&SEED_A);

    let output = run(
        &sign_args(&manifest_path, &[]),
        &[(SIGNING_KEY_ENV, &secret)],
    );
    assert_success(&output);

    let signed = Manifest::from_json(&fs::read(&manifest_path).expect("read signed manifest"))
        .expect("signed manifest is valid");
    assert_eq!(
        signed
            .signature
            .as_ref()
            .map(|signature| signature.key_id.as_str()),
        Some(KEY_ID)
    );
    let keys = keys_spec(KEY_ID, &public_hex(&SEED_A, KEY_ID));
    assert_success(&run(&verify_args(&manifest_path, &keys), &[]));
    let leftovers: Vec<String> = fs::read_dir(temp.path())
        .expect("read temp dir")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.contains(".tmp-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "temporary files left behind: {leftovers:?}"
    );
}

#[test]
fn verify_rejects_unsigned_foreign_untrusted_and_tampered_manifests() {
    let temp = TempDir::new("verify-rejections");
    let (_, manifest_path) = prepare_built_manifest(&temp);
    let secret_a = seed_hex(&SEED_A);
    let public_a = public_hex(&SEED_A, KEY_ID);
    let keys_a = keys_spec(KEY_ID, &public_a);

    let output = run(&verify_args(&manifest_path, &keys_a), &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("no signature"),
        "{}",
        describe(&output)
    );

    // A signature produced by a different key with the same key ID.
    let foreign_path = temp.path().join("foreign.json");
    let output = run(
        &sign_args(&manifest_path, &["--out", &path_text(&foreign_path)]),
        &[(SIGNING_KEY_ENV, &seed_hex(&SEED_B))],
    );
    assert_success(&output);
    let output = run(&verify_args(&foreign_path, &keys_a), &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("signature verification failed"),
        "{}",
        describe(&output)
    );

    // A valid signature whose key ID is not in the trusted set.
    let rotated_path = temp.path().join("rotated.json");
    let output = run(
        &sign_args(
            &manifest_path,
            &[
                "--out",
                &path_text(&rotated_path),
                "--key-id",
                "release-key-2",
            ],
        ),
        &[(SIGNING_KEY_ENV, &seed_hex(&SEED_B))],
    );
    assert_success(&output);
    let output = run(&verify_args(&rotated_path, &keys_a), &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("not trusted"),
        "{}",
        describe(&output)
    );

    // Rotating the trust list accepts the new key while the old key stays valid.
    let keys_rotated = format!(
        "{},{}",
        keys_spec(KEY_ID, &public_a),
        keys_spec("release-key-2", &public_hex(&SEED_B, "release-key-2"))
    );
    let output = run(&verify_args(&rotated_path, &keys_rotated), &[]);
    assert_success(&output);
    assert!(stdout(&output).contains("release-key-2"));

    // Tampering with the signed content invalidates the signature.
    let signed_path = temp.path().join("signed.json");
    let output = run(
        &sign_args(&manifest_path, &["--out", &path_text(&signed_path)]),
        &[(SIGNING_KEY_ENV, &secret_a)],
    );
    assert_success(&output);
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&signed_path).expect("read signed manifest"))
            .expect("parse signed manifest");
    let size = value["files"][0]["size"]
        .as_u64()
        .expect("file size is a number");
    value["files"][0]["size"] = serde_json::Value::from(size + 1);
    let tampered_path = temp.path().join("tampered.json");
    fs::write(
        &tampered_path,
        serde_json::to_vec_pretty(&value).expect("encode tampered manifest"),
    )
    .expect("write tampered manifest");

    let output = run(&verify_args(&tampered_path, &keys_a), &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("signature verification failed"),
        "{}",
        describe(&output)
    );
}

#[test]
fn check_detects_changed_missing_and_extra_files() {
    let temp = TempDir::new("check");
    let (source, manifest_path) = prepare_built_manifest(&temp);

    let output = run(&check_args(&manifest_path, &source), &[]);
    assert_success(&output);
    assert!(stdout(&output).contains("all match"));

    // Same size, different bytes.
    write_file(&source, "data/file.bin", b"PAYLOAD");
    let output = run(&check_args(&manifest_path, &source), &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("SHA-256 mismatch for data/file.bin"),
        "{}",
        describe(&output)
    );

    // Different size.
    write_file(&source, "data/file.bin", b"payload-plus");
    let output = run(&check_args(&manifest_path, &source), &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("size mismatch for data/file.bin"),
        "{}",
        describe(&output)
    );
    assert!(stderr(&output).contains("manifest 7, source 12"));

    // Extra file not listed in the manifest.
    write_file(&source, "data/file.bin", b"payload");
    write_file(&source, "data/extra.bin", b"extra");
    let output = run(&check_args(&manifest_path, &source), &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("not listed in manifest: data/extra.bin"),
        "{}",
        describe(&output)
    );

    // Listed file missing from the source.
    fs::remove_file(source.join("data/extra.bin")).expect("remove extra file");
    fs::remove_file(source.join("data/file.bin")).expect("remove source file");
    let output = run(&check_args(&manifest_path, &source), &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("missing from source: data/file.bin"),
        "{}",
        describe(&output)
    );
}

#[test]
fn build_rejects_an_empty_source_directory() {
    let temp = TempDir::new("empty-source");
    let source = temp.path().join("source");
    fs::create_dir_all(&source).expect("create empty source directory");
    let manifest_path = temp.path().join("manifest.json");

    let output = run(
        &build_args(
            &source,
            &manifest_path,
            "https://cdn.example.invalid/releases",
        ),
        &[],
    );
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("at least one file"),
        "{}",
        describe(&output)
    );
    assert!(!manifest_path.exists());
}

#[test]
fn build_rejects_empty_files() {
    let temp = TempDir::new("empty-file");
    let source = temp.path().join("source");
    write_file(&source, "empty.bin", b"");
    let manifest_path = temp.path().join("manifest.json");

    let output = run(
        &build_args(
            &source,
            &manifest_path,
            "https://cdn.example.invalid/releases",
        ),
        &[],
    );
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("is empty"),
        "{}",
        describe(&output)
    );
    assert!(!manifest_path.exists());
}

#[cfg(unix)]
#[test]
fn build_rejects_symlinks_special_names_and_non_utf8_entries() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::symlink;

    let temp = TempDir::new("symlink");
    let source = temp.path().join("source");
    write_file(&source, "real.bin", b"data");
    symlink(source.join("real.bin"), source.join("link.bin")).expect("create symlink");
    let manifest_path = temp.path().join("manifest.json");
    let output = run(
        &build_args(
            &source,
            &manifest_path,
            "https://cdn.example.invalid/releases",
        ),
        &[],
    );
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("symbolic link"),
        "{}",
        describe(&output)
    );
    assert!(!manifest_path.exists());
    fs::remove_file(source.join("link.bin")).expect("remove symlink");

    // A colon cannot appear in a manifest path.
    write_file(&source, "bad:name.bin", b"data");
    let output = run(
        &build_args(
            &source,
            &manifest_path,
            "https://cdn.example.invalid/releases",
        ),
        &[],
    );
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("invalid manifest path"),
        "{}",
        describe(&output)
    );
    fs::remove_file(source.join("bad:name.bin")).expect("remove invalid path");

    // A Windows reserved device name is rejected even on Linux.
    write_file(&source, "CON.txt", b"data");
    let output = run(
        &build_args(
            &source,
            &manifest_path,
            "https://cdn.example.invalid/releases",
        ),
        &[],
    );
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("invalid manifest path"),
        "{}",
        describe(&output)
    );
    fs::remove_file(source.join("CON.txt")).expect("remove reserved path");

    // A non-UTF-8 file name cannot be represented in a manifest.
    let non_utf8 = OsStr::from_bytes(b"bad-\xFF.bin");
    fs::write(source.join(non_utf8), b"data").expect("write non-UTF-8 file");
    let output = run(
        &build_args(
            &source,
            &manifest_path,
            "https://cdn.example.invalid/releases",
        ),
        &[],
    );
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("non-UTF-8"),
        "{}",
        describe(&output)
    );
}

#[test]
fn command_line_errors_use_the_usage_exit_code() {
    let temp = TempDir::new("arguments");
    let source = temp.path().join("source");
    write_file(&source, "data/file.bin", b"payload");
    let manifest_path = temp.path().join("manifest.json");
    let base_url = "https://cdn.example.invalid/releases";

    let output = run(&[], &[]);
    assert_exit_code(&output, 2);
    assert!(stderr(&output).contains("missing command"));
    assert!(stderr(&output).contains("usage:"));

    let output = run(&strings(&["unknown"]), &[]);
    assert_exit_code(&output, 2);
    assert!(stderr(&output).contains("unknown command"));

    let mut arguments = build_args(&source, &manifest_path, base_url);
    remove_option(&mut arguments, "--created-at");
    let output = run(&arguments, &[]);
    assert_exit_code(&output, 2);
    assert!(
        stderr(&output).contains("missing required option '--created-at'"),
        "{}",
        describe(&output)
    );

    let mut arguments = build_args(&source, &manifest_path, base_url);
    arguments.push("--unexpected".to_owned());
    arguments.push("value".to_owned());
    let output = run(&arguments, &[]);
    assert_exit_code(&output, 2);
    assert!(stderr(&output).contains("unknown option '--unexpected'"));

    let mut arguments = build_args(&source, &manifest_path, base_url);
    arguments.push("--channel".to_owned());
    arguments.push("beta".to_owned());
    let output = run(&arguments, &[]);
    assert_exit_code(&output, 2);
    assert!(stderr(&output).contains("more than once"));
    assert!(!manifest_path.exists());
}

#[test]
fn metadata_validation_failures_are_rejected() {
    let temp = TempDir::new("metadata");
    let source = temp.path().join("source");
    write_file(&source, "data/file.bin", b"payload");
    let manifest_path = temp.path().join("manifest.json");
    let base_url = "https://cdn.example.invalid/releases";

    let mut arguments = build_args(&source, &manifest_path, base_url);
    set_option(&mut arguments, "--created-at", "yesterday");
    let output = run(&arguments, &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("invalid createdAt"),
        "{}",
        describe(&output)
    );

    let mut arguments = build_args(&source, &manifest_path, base_url);
    set_option(
        &mut arguments,
        "--base-url",
        "http://cdn.example.invalid/releases",
    );
    let output = run(&arguments, &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("https://"),
        "{}",
        describe(&output)
    );

    let mut arguments = build_args(&source, &manifest_path, base_url);
    set_option(&mut arguments, "--manifest-id", "bad manifest id");
    let output = run(&arguments, &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("invalid manifest ID"),
        "{}",
        describe(&output)
    );
    assert!(!manifest_path.exists());
}

#[test]
fn signing_key_failures_do_not_leak_key_material() {
    let temp = TempDir::new("signing-key");
    let (_, manifest_path) = prepare_built_manifest(&temp);

    // Signing without a key in the environment fails without printing it.
    let output = run(&sign_args(&manifest_path, &[]), &[]);
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("GTA6RP_MANIFEST_SIGNING_KEY is not set"),
        "{}",
        describe(&output)
    );

    // Malformed key material is rejected and never echoed.
    let secret_like = "not-hex-secret";
    let output = run(
        &sign_args(&manifest_path, &[]),
        &[(SIGNING_KEY_ENV, secret_like)],
    );
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("must be 64 hex characters"),
        "{}",
        describe(&output)
    );
    assert!(!stderr(&output).contains(secret_like));

    let short_key = "deadbeefdeadbeef";
    let output = run(
        &sign_args(&manifest_path, &[]),
        &[(SIGNING_KEY_ENV, short_key)],
    );
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("must be 64 hex characters"),
        "{}",
        describe(&output)
    );
    assert!(!stderr(&output).contains(short_key));

    let secret = seed_hex(&SEED_A);
    let output = run(
        &sign_args(&manifest_path, &["--key-id", "bad key id"]),
        &[(SIGNING_KEY_ENV, &secret)],
    );
    assert_exit_code(&output, 1);
    assert!(
        stderr(&output).contains("invalid signing key"),
        "{}",
        describe(&output)
    );
    let manifest = Manifest::from_json(&fs::read(&manifest_path).expect("read manifest"))
        .expect("manifest remains valid");
    assert!(manifest.signature.is_none());
}

#[test]
fn build_encodes_reserved_characters_in_download_urls() {
    let temp = TempDir::new("encode-url");
    let source = temp.path().join("source");
    write_file(&source, "data/a#b%c&e.txt", b"payload");
    let manifest_path = temp.path().join("manifest.json");
    let output = run(
        &build_args(
            &source,
            &manifest_path,
            "https://cdn.example.invalid/releases",
        ),
        &[],
    );
    assert_success(&output);
    let manifest = Manifest::from_json(&fs::read(&manifest_path).expect("read manifest"))
        .expect("manifest is valid");
    assert_eq!(
        manifest.files[0].download.url.as_str(),
        "https://cdn.example.invalid/releases/data/a%23b%25c%26e.txt"
    );
}

#[test]
fn manifest_errors_escape_control_characters() {
    let temp = TempDir::new("escape-manifest");
    let (source, manifest_path) = prepare_built_manifest(&temp);
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest_path).expect("read manifest"))
            .expect("parse manifest");
    value["files"][0]["path"] = serde_json::Value::from("data/bad\nFAKE.bin");
    let hostile = temp.path().join("hostile.json");
    fs::write(
        &hostile,
        serde_json::to_vec_pretty(&value).expect("encode hostile manifest"),
    )
    .expect("write hostile manifest");

    let output = run(&check_args(&hostile, &source), &[]);
    assert_exit_code(&output, 1);
    let message = stderr(&output);
    assert!(message.contains("invalid path"), "{}", describe(&output));
    assert!(
        message.contains("data/bad\\nFAKE.bin"),
        "control characters must be escaped: {}",
        describe(&output)
    );
    assert!(
        !message.contains("data/bad\nFAKE.bin"),
        "raw control characters must not reach stderr: {}",
        describe(&output)
    );
}

#[cfg(unix)]
#[test]
fn unix_build_escapes_control_characters_in_file_names() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let temp = TempDir::new("escape-name");
    let source = temp.path().join("source");
    fs::create_dir_all(&source).expect("create source");
    fs::write(source.join(OsStr::from_bytes(b"evil\nFAKE.bin")), b"data")
        .expect("write file with newline in name");
    let manifest_path = temp.path().join("manifest.json");
    let output = run(
        &build_args(
            &source,
            &manifest_path,
            "https://cdn.example.invalid/releases",
        ),
        &[],
    );
    assert_exit_code(&output, 1);
    let message = stderr(&output);
    assert!(message.contains("evil\\nFAKE.bin"), "{}", describe(&output));
    assert!(
        !message.contains("evil\nFAKE.bin"),
        "raw control characters must not reach stderr: {}",
        describe(&output)
    );
    assert!(!manifest_path.exists());
}

#[cfg(unix)]
#[test]
fn unix_root_symlink_with_trailing_separator_is_rejected() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new("root-symlink");
    let real = temp.path().join("real");
    write_file(&real, "data/file.bin", b"payload");
    let link = temp.path().join("link");
    symlink(&real, &link).expect("create directory symlink");
    let manifest_path = temp.path().join("manifest.json");

    for suffix in ["/", "/."] {
        let source_text = format!("{}{suffix}", path_text(&link));
        let arguments = build_args(
            Path::new(&source_text),
            &manifest_path,
            "https://cdn.example.invalid/releases",
        );
        let output = run(&arguments, &[]);
        assert_exit_code(&output, 1);
        assert!(
            stderr(&output).contains("must not be a symbolic link"),
            "{}",
            describe(&output)
        );
        assert!(!manifest_path.exists());
    }
}

#[cfg(unix)]
#[test]
fn unix_non_utf8_arguments_do_not_panic() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    let temp = TempDir::new("non-utf8-args");
    let mut raw_name = b"source-".to_vec();
    raw_name.push(0xFF);
    let source = temp.path().join(OsString::from_vec(raw_name));
    write_file(&source, "data/file.bin", b"payload");
    let manifest_path = temp.path().join("manifest.json");
    let base_url = "https://cdn.example.invalid/releases";

    let placeholder = temp.path().join("unused");
    let mut arguments: Vec<OsString> = build_args(&placeholder, &manifest_path, base_url)
        .into_iter()
        .map(OsString::from)
        .collect();
    arguments[2] = source.into_os_string();
    let output = run_os(&arguments, &[]);
    assert_success(&output);
    let manifest = Manifest::from_json(&fs::read(&manifest_path).expect("read manifest"))
        .expect("manifest is valid");
    assert_eq!(manifest.files.len(), 1);

    // A non-UTF-8 value for a textual option is a clean usage error.
    let mut arguments: Vec<OsString> = build_args(&placeholder, &manifest_path, base_url)
        .into_iter()
        .map(OsString::from)
        .collect();
    arguments[6] = OsString::from_vec(vec![0xFF]);
    let output = run_os(&arguments, &[]);
    assert_exit_code(&output, 2);
    assert!(
        stderr(&output).contains("must be valid UTF-8"),
        "{}",
        describe(&output)
    );

    // A non-UTF-8 command token is a usage error, not a panic.
    let command = OsStr::from_bytes(b"b\xFF").to_os_string();
    let output = run_os(&[command], &[]);
    assert_exit_code(&output, 2);
    assert!(
        stderr(&output).contains("not valid UTF-8"),
        "{}",
        describe(&output)
    );
}
