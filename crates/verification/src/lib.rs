//! Verification engine: Ed25519 signing and verification.
//!
//! MVP 6.2 covers manifest signature creation and verification. The scheme is
//! Ed25519: the private key stays on the server that publishes releases and
//! manifests, the client only holds the public key and can therefore verify
//! a signature but never produce one.
//!
//! A signature is computed over the canonical JSON bytes of the signed
//! content (without any existing signature field) and attached to it as
//! signature metadata.

use core::fmt;

use ed25519_dalek::{Signature, SignatureError, Signer, SigningKey, VerifyingKey};
use gta6rp_manifest_engine::{Manifest, ManifestError};

/// The algorithm name stored in the signature metadata.
pub const SIGNATURE_ALGORITHM: &str = "Ed25519";

/// Length of a private seed and of a public key, in bytes.
pub const KEY_LENGTH: usize = 32;

/// Length of an Ed25519 signature, in bytes.
pub const SIGNATURE_LENGTH: usize = 64;

/// A verification key used to validate signatures.
///
/// The key is the public half of an Ed25519 key pair. It is safe to ship to
/// clients: it can verify a signature, but cannot produce one.
#[derive(Clone, Debug)]
pub struct VerificationKey {
    inner: VerifyingKey,
    key_id: String,
}

/// A signing key used to produce signatures.
///
/// The private seed never leaves the server process. The type is deliberately
/// not cloneable so that the seed cannot be copied around by accident.
#[derive(Debug)]
pub struct SigningKeyHandle {
    inner: SigningKey,
    key_id: String,
}

/// Errors produced by the verification engine.
#[derive(Debug)]
pub enum VerificationError {
    InvalidKey(String),
    InvalidSignature(String),
    Signing(String),
    Manifest(ManifestError),
}

impl fmt::Display for VerificationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKey(message) => write!(formatter, "invalid key: {message}"),
            Self::InvalidSignature(message) => {
                write!(formatter, "invalid signature: {message}")
            }
            Self::Signing(message) => write!(formatter, "signing failed: {message}"),
            Self::Manifest(error) => write!(formatter, "manifest error: {error}"),
        }
    }
}

impl std::error::Error for VerificationError {}

impl From<ManifestError> for VerificationError {
    fn from(error: ManifestError) -> Self {
        Self::Manifest(error)
    }
}

/// Result of signature verification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerificationResult {
    Valid,
    Invalid { reason: String },
}

fn validate_key_id(key_id: &str) -> Result<(), VerificationError> {
    if key_id.is_empty() {
        return Err(VerificationError::InvalidKey(
            "key ID must not be empty".to_owned(),
        ));
    }
    if key_id.len() > VerificationKey::MAX_KEY_ID_LEN {
        return Err(VerificationError::InvalidKey(format!(
            "key ID exceeds {} characters",
            VerificationKey::MAX_KEY_ID_LEN
        )));
    }
    if !key_id
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'))
    {
        return Err(VerificationError::InvalidKey(
            "key ID may contain only ASCII letters, digits, '-', '_' and '.'".to_owned(),
        ));
    }
    Ok(())
}

impl VerificationKey {
    /// Maximum accepted length of a key ID, in characters.
    pub const MAX_KEY_ID_LEN: usize = 128;

    /// Create a verification key from the public key bytes.
    ///
    /// # Errors
    /// Returns [`VerificationError::InvalidKey`] when the key ID is invalid or
    /// the bytes are not a valid public key.
    pub fn from_bytes(key_id: &str, bytes: &[u8]) -> Result<Self, VerificationError> {
        validate_key_id(key_id)?;
        let bytes: [u8; KEY_LENGTH] = bytes.try_into().map_err(|_| {
            VerificationError::InvalidKey(format!("verification key must be {KEY_LENGTH} bytes"))
        })?;
        let inner = VerifyingKey::from_bytes(&bytes)
            .map_err(|error: SignatureError| VerificationError::InvalidKey(error.to_string()))?;
        Ok(Self {
            inner,
            key_id: key_id.to_owned(),
        })
    }

    /// The key identifier.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// The raw public key bytes.
    #[must_use]
    pub fn as_bytes(&self) -> [u8; KEY_LENGTH] {
        self.inner.to_bytes()
    }

    /// Verify a signature over `message`.
    ///
    /// The check is strict: weak keys and non-canonical signatures are
    /// rejected.
    ///
    /// # Errors
    /// Returns [`VerificationError::InvalidSignature`] when the signature does
    /// not belong to this key.
    pub fn verify_bytes(&self, message: &[u8], signature: &[u8]) -> Result<(), VerificationError> {
        let bytes: [u8; SIGNATURE_LENGTH] = signature.try_into().map_err(|_| {
            VerificationError::InvalidSignature(format!(
                "signature must be {SIGNATURE_LENGTH} bytes"
            ))
        })?;
        let signature = Signature::from_bytes(&bytes);
        self.inner
            .verify_strict(message, &signature)
            .map_err(|error| VerificationError::InvalidSignature(error.to_string()))
    }
}

impl SigningKeyHandle {
    /// Maximum accepted length of a key ID, in characters.
    pub const MAX_KEY_ID_LEN: usize = 128;

    /// Generate a new signing key from operating system entropy.
    ///
    /// # Errors
    /// Returns [`VerificationError::Signing`] when the entropy source fails or
    /// the key ID is invalid.
    pub fn generate(key_id: &str) -> Result<(Self, VerificationKey), VerificationError> {
        validate_key_id(key_id)?;
        let mut seed = [0_u8; KEY_LENGTH];
        getrandom::getrandom(&mut seed)
            .map_err(|_| VerificationError::Signing("failed to generate random key".to_owned()))?;
        let signing = Self::from_bytes(key_id, &seed)?;
        let verification = signing.verification_key();
        Ok((signing, verification))
    }

    /// Create a signing key from the private seed.
    ///
    /// # Errors
    /// Returns [`VerificationError::InvalidKey`] when the key ID is invalid or
    /// the seed has the wrong length.
    pub fn from_bytes(key_id: &str, bytes: &[u8]) -> Result<Self, VerificationError> {
        validate_key_id(key_id)?;
        let bytes: [u8; KEY_LENGTH] = bytes.try_into().map_err(|_| {
            VerificationError::InvalidKey(format!("signing key must be {KEY_LENGTH} bytes"))
        })?;
        Ok(Self {
            inner: SigningKey::from_bytes(&bytes),
            key_id: key_id.to_owned(),
        })
    }

    /// The key identifier.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// The private seed.
    ///
    /// The seed is the secret half of the key pair. It is only needed to store
    /// the key outside the process, for example in an environment variable on
    /// the server.
    #[must_use]
    pub fn seed_bytes(&self) -> [u8; KEY_LENGTH] {
        self.inner.to_bytes()
    }

    /// Derive the corresponding verification key.
    #[must_use]
    pub fn verification_key(&self) -> VerificationKey {
        VerificationKey {
            inner: self.inner.verifying_key(),
            key_id: self.key_id.clone(),
        }
    }

    /// Sign `message` with the private key.
    ///
    /// # Errors
    /// Returns [`VerificationError::Signing`] when the signature cannot be
    /// produced.
    pub fn sign_bytes(&self, message: &[u8]) -> Result<[u8; SIGNATURE_LENGTH], VerificationError> {
        self.inner
            .try_sign(message)
            .map(|signature| signature.to_bytes())
            .map_err(|error| VerificationError::Signing(error.to_string()))
    }
}

/// Sign a manifest's canonical content with an Ed25519 signing key.
///
/// The signature is computed over the manifest's canonical JSON bytes (without
/// any existing signature field) and attached to the manifest as signature
/// metadata.
///
/// # Errors
/// Returns [`VerificationError`] if signing fails.
pub fn sign_manifest(
    manifest: &mut Manifest,
    key: &SigningKeyHandle,
) -> Result<(), VerificationError> {
    let canonical = manifest.canonical_bytes()?;
    let signature = key.sign_bytes(&canonical)?;
    manifest.signature = Some(gta6rp_manifest_engine::ManifestSignature {
        algorithm: SIGNATURE_ALGORITHM.to_owned(),
        key_id: key.key_id().to_owned(),
        value: hex::encode(signature),
    });
    Ok(())
}

/// Verify a manifest's Ed25519 signature against a verification key.
///
/// Returns [`VerificationResult::Valid`] if the signature is valid, or
/// [`VerificationResult::Invalid`] with a reason if not.
///
/// # Errors
/// Returns [`VerificationError`] if the manifest cannot be canonicalised.
pub fn verify_manifest(
    manifest: &Manifest,
    key: &VerificationKey,
) -> Result<VerificationResult, VerificationError> {
    let Some(signature) = manifest.signature.as_ref() else {
        return Ok(VerificationResult::Invalid {
            reason: "manifest has no signature".to_owned(),
        });
    };

    if signature.algorithm != SIGNATURE_ALGORITHM {
        return Ok(VerificationResult::Invalid {
            reason: format!("unsupported signature algorithm: {}", signature.algorithm),
        });
    }

    if signature.key_id != key.key_id() {
        return Ok(VerificationResult::Invalid {
            reason: format!(
                "signature key ID {} does not match verification key {}",
                signature.key_id,
                key.key_id()
            ),
        });
    }

    let signature_bytes = hex::decode(&signature.value).map_err(|_| {
        VerificationError::InvalidSignature("signature is not valid hex".to_owned())
    })?;

    match key.verify_bytes(&manifest.canonical_bytes()?, &signature_bytes) {
        Ok(()) => Ok(VerificationResult::Valid),
        Err(_) => Ok(VerificationResult::Invalid {
            reason: "signature verification failed".to_owned(),
        }),
    }
}

/// A set of trusted verification keys, one per key ID.
///
/// The set exists for key rotation: a client trusts the old key and the new
/// key at the same time, and the signature names the key that produced it.
/// A signature whose key ID is not in the set is rejected.
#[derive(Clone, Debug)]
pub struct VerificationKeySet {
    keys: Vec<VerificationKey>,
}

impl VerificationKeySet {
    /// A set that trusts a single key.
    #[must_use]
    pub fn from_key(key: VerificationKey) -> Self {
        Self { keys: vec![key] }
    }

    /// Build a set from keys, checking that the list is not empty and that
    /// no two keys share a key ID.
    ///
    /// # Errors
    /// Returns [`VerificationError::InvalidKey`] when the list is empty or a
    /// key ID repeats.
    pub fn from_keys(keys: Vec<VerificationKey>) -> Result<Self, VerificationError> {
        if keys.is_empty() {
            return Err(VerificationError::InvalidKey(
                "at least one trusted key is required".to_owned(),
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for key in &keys {
            if !seen.insert(key.key_id()) {
                return Err(VerificationError::InvalidKey(format!(
                    "key ID {} is listed more than once",
                    key.key_id()
                )));
            }
        }
        Ok(Self { keys })
    }

    /// Parse a comma-separated list of `key_id:hex_public_key` entries.
    ///
    /// Whitespace around entries is ignored; key IDs may contain only ASCII
    /// letters, digits, `-`, `_` and `.`, so the colon is unambiguous.
    ///
    /// # Errors
    /// Returns [`VerificationError::InvalidKey`] when the list is empty or
    /// has an empty entry, an entry has no colon, the key ID is invalid or
    /// repeated, or the key material is not a 32-byte hex public key.
    pub fn from_spec(spec: &str) -> Result<Self, VerificationError> {
        let mut keys = Vec::new();
        for entry in spec.split(',') {
            let entry = entry.trim();
            if entry.is_empty() {
                return Err(VerificationError::InvalidKey(
                    "the trusted key list contains an empty entry".to_owned(),
                ));
            }
            let Some((key_id, hex_key)) = entry.split_once(':') else {
                return Err(VerificationError::InvalidKey(format!(
                    "trusted key entry '{entry}' must have the form key_id:hex_public_key"
                )));
            };
            let bytes = hex::decode(hex_key).map_err(|_| {
                VerificationError::InvalidKey(format!("key {key_id} is not hex-encoded"))
            })?;
            let bytes: [u8; KEY_LENGTH] = bytes.try_into().map_err(|_| {
                VerificationError::InvalidKey(format!(
                    "key {key_id} must be {KEY_LENGTH} bytes long"
                ))
            })?;
            keys.push(VerificationKey::from_bytes(key_id, &bytes)?);
        }
        Self::from_keys(keys)
    }

    /// The trusted key with the given key ID, if it is in the set.
    #[must_use]
    pub fn key(&self, key_id: &str) -> Option<&VerificationKey> {
        self.keys.iter().find(|key| key.key_id() == key_id)
    }

    /// Verify a manifest signature against the trusted keys.
    ///
    /// The key is chosen by the key ID in the signature; an unknown key ID
    /// is rejected, so the presence of a retired key does not help a forged
    /// signature.
    ///
    /// # Errors
    /// Returns [`VerificationError`] when the manifest cannot be canonicalised.
    pub fn verify_manifest(
        &self,
        manifest: &Manifest,
    ) -> Result<VerificationResult, VerificationError> {
        let Some(signature) = manifest.signature.as_ref() else {
            return Ok(VerificationResult::Invalid {
                reason: "manifest has no signature".to_owned(),
            });
        };
        if signature.algorithm != SIGNATURE_ALGORITHM {
            return Ok(VerificationResult::Invalid {
                reason: format!("unsupported signature algorithm: {:?}", signature.algorithm),
            });
        }
        let Some(key) = self.key(&signature.key_id) else {
            // The key ID comes from the signed content, which may come from
            // the network: format it with Debug so control characters cannot
            // forge the local log.
            return Ok(VerificationResult::Invalid {
                reason: format!("signature key ID {:?} is not trusted", signature.key_id),
            });
        };
        verify_manifest(manifest, key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gta6rp_manifest_engine::Manifest;

    #[allow(clippy::uninlined_format_args)]
    fn make_test_manifest() -> Manifest {
        let sha = "b".repeat(64);
        let json = format!(
            r#"{{
            "schemaVersion": 1,
            "manifestId": "test-manifest-001",
            "channel": "stable",
            "platform": "windows-x64",
            "createdAt": "2026-11-24T10:00:00Z",
            "files": [
                {{
                    "path": "data/test.bin",
                    "size": 1024,
                    "sha256": "{}",
                    "download": {{
                        "url": "https://cdn.example.invalid/objects/test.bin"
                    }}
                }}
            ]
        }}"#,
            sha
        );
        Manifest::from_json(json.as_bytes()).expect("valid test manifest")
    }

    #[test]
    fn generate_and_verify_valid_signature() {
        let mut manifest = make_test_manifest();
        let (signing_key, verify_key) = SigningKeyHandle::generate("test-key-1").expect("generate");

        sign_manifest(&mut manifest, &signing_key).expect("sign");
        assert!(manifest.signature.is_some());

        let result = verify_manifest(&manifest, &verify_key).expect("verify");
        assert_eq!(result, VerificationResult::Valid);
    }

    #[test]
    fn verify_rejects_wrong_key() {
        let mut manifest = make_test_manifest();
        let (signing_key, _) = SigningKeyHandle::generate("test-key-1").expect("generate");
        let (_other_signing, other_verify) =
            SigningKeyHandle::generate("test-key-2").expect("generate");

        sign_manifest(&mut manifest, &signing_key).expect("sign");

        let result = verify_manifest(&manifest, &other_verify).expect("verify");
        assert!(matches!(result, VerificationResult::Invalid { .. }));
    }

    #[test]
    fn verify_rejects_tampered_manifest() {
        let mut manifest = make_test_manifest();
        let (signing_key, verify_key) = SigningKeyHandle::generate("test-key-1").expect("generate");

        sign_manifest(&mut manifest, &signing_key).expect("sign");

        // Tamper: change a file size (signature should no longer match)
        manifest.files[0].size = 9999;

        let result = verify_manifest(&manifest, &verify_key).expect("verify");
        assert!(matches!(result, VerificationResult::Invalid { .. }));
    }

    #[test]
    fn verify_rejects_unsigned_manifest() {
        let manifest = make_test_manifest();
        let (_signing_key, verify_key) =
            SigningKeyHandle::generate("test-key-1").expect("generate");

        let result = verify_manifest(&manifest, &verify_key).expect("verify");
        assert!(matches!(result, VerificationResult::Invalid { .. }));
    }

    #[test]
    fn key_from_bytes_round_trip() {
        let (signing_key, verify_key) =
            SigningKeyHandle::generate("round-trip-key").expect("generate");

        let seed = signing_key.seed_bytes();
        let restored_signing =
            SigningKeyHandle::from_bytes("round-trip-key", &seed).expect("restore signing key");
        assert_eq!(restored_signing.key_id(), "round-trip-key");
        assert_eq!(restored_signing.seed_bytes(), seed);

        let public = verify_key.as_bytes();
        let restored_verify =
            VerificationKey::from_bytes("round-trip-key", &public).expect("restore verify key");
        assert_eq!(restored_verify.key_id(), "round-trip-key");
        assert_eq!(restored_verify.as_bytes(), public);
    }

    #[test]
    fn key_rejects_invalid_bytes() {
        let err =
            SigningKeyHandle::from_bytes("bad-key", &[0u8; 16]).expect_err("invalid key length");
        assert!(matches!(err, VerificationError::InvalidKey { .. }));

        let err =
            VerificationKey::from_bytes("bad-key", &[0u8; 16]).expect_err("invalid key length");
        assert!(matches!(err, VerificationError::InvalidKey { .. }));
    }

    #[test]
    fn key_id_rejects_empty() {
        let err = SigningKeyHandle::generate("").expect_err("empty key ID");
        assert!(matches!(err, VerificationError::InvalidKey { .. }));

        let err = VerificationKey::from_bytes("", &[0u8; 32]).expect_err("empty key ID");
        assert!(matches!(err, VerificationError::InvalidKey { .. }));
    }

    #[test]
    fn the_public_key_cannot_sign() {
        // The verification key only exposes verification: there is no signing
        // method on it, so a client holding it cannot produce a signature.
        let (_signing_key, verify_key) = SigningKeyHandle::generate("one-way").expect("generate");
        let message = b"release metadata";
        let signature = [0_u8; SIGNATURE_LENGTH];
        assert!(verify_key.verify_bytes(message, &signature).is_err());
    }

    #[test]
    fn key_id_rejects_unsafe_characters() {
        let error = SigningKeyHandle::generate("key id with spaces").expect_err("must reject");
        assert!(matches!(error, VerificationError::InvalidKey(_)));

        let error = VerificationKey::from_bytes("key/id", &[0u8; 32]).expect_err("must reject");
        assert!(matches!(error, VerificationError::InvalidKey(_)));
    }

    #[test]
    fn trusted_set_verifies_with_either_key() {
        let (old_signing, old_verification) =
            SigningKeyHandle::generate("release-key-1").expect("old key");
        let (new_signing, new_verification) =
            SigningKeyHandle::generate("release-key-2").expect("new key");
        let trusted = VerificationKeySet::from_keys(vec![old_verification, new_verification])
            .expect("trusted set");

        let mut old_manifest = make_test_manifest();
        sign_manifest(&mut old_manifest, &old_signing).expect("sign");
        assert_eq!(
            trusted.verify_manifest(&old_manifest).expect("verify"),
            VerificationResult::Valid
        );

        let mut new_manifest = make_test_manifest();
        sign_manifest(&mut new_manifest, &new_signing).expect("sign");
        assert_eq!(
            trusted.verify_manifest(&new_manifest).expect("verify"),
            VerificationResult::Valid
        );
    }

    #[test]
    fn trusted_set_rejects_an_unknown_key_id() {
        let (signing_key, verification_key) =
            SigningKeyHandle::generate("release-key-1").expect("key");
        let trusted = VerificationKeySet::from_key(verification_key);

        let mut manifest = make_test_manifest();
        sign_manifest(&mut manifest, &signing_key).expect("sign");
        if let Some(signature) = manifest.signature.as_mut() {
            signature.key_id = "release-key-9".to_owned();
        }

        let result = trusted.verify_manifest(&manifest).expect("verify");
        match result {
            VerificationResult::Invalid { reason } => {
                assert!(
                    reason.contains("not trusted"),
                    "unexpected reason: {reason}"
                );
            }
            VerificationResult::Valid => panic!("an unknown key ID must be rejected"),
        }
    }

    #[test]
    fn trusted_set_rejects_unsigned_manifest() {
        let (_signing_key, verification_key) =
            SigningKeyHandle::generate("release-key-1").expect("key");
        let trusted = VerificationKeySet::from_key(verification_key);
        let manifest = make_test_manifest();

        assert!(matches!(
            trusted.verify_manifest(&manifest).expect("verify"),
            VerificationResult::Invalid { .. }
        ));
    }

    #[test]
    fn trusted_set_parses_a_key_list() {
        let (_old_signing, old_verification) =
            SigningKeyHandle::generate("release-key-1").expect("old key");
        let (_new_signing, new_verification) =
            SigningKeyHandle::generate("release-key-2").expect("new key");
        let spec = format!(
            "release-key-1:{}, release-key-2:{}",
            hex::encode(old_verification.as_bytes()),
            hex::encode(new_verification.as_bytes())
        );

        let trusted = VerificationKeySet::from_spec(&spec).expect("valid key list");
        assert!(trusted.key("release-key-1").is_some());
        assert!(trusted.key("release-key-2").is_some());
        assert!(trusted.key("release-key-3").is_none());
    }

    #[test]
    fn trusted_set_rejects_a_malformed_key_list() {
        let public = hex::encode([1_u8; KEY_LENGTH]);
        let valid_entry = format!("release-key-1:{public}");
        let cases = [
            String::new(),
            format!("{valid_entry},"),
            "release-key-1".to_owned(),
            format!("release-key-1:{public}:extra"),
            format!("bad key:{public}"),
            format!("release-key-1:{}", "ab".repeat(16)),
            format!("release-key-1:{}", "zz".repeat(32)),
            format!("{valid_entry},{valid_entry}"),
        ];
        for spec in cases {
            let error =
                VerificationKeySet::from_spec(&spec).expect_err("malformed key list must fail");
            assert!(
                matches!(error, VerificationError::InvalidKey(_)),
                "unexpected error for '{spec}': {error}"
            );
        }

        let error = VerificationKeySet::from_keys(Vec::new()).expect_err("empty set");
        assert!(matches!(error, VerificationError::InvalidKey(_)));
    }
}
