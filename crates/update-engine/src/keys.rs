//! Trusted release verification keys and their configuration.
//!
//! A client trusts a set of keys, not a single key: during a release key
//! rotation the old and the new key are trusted at the same time, and the
//! signature names the key that produced it. The legacy single-key variable
//! stays supported and names the default key ID.

use gta6rp_verification::{VerificationKey, VerificationKeySet};

use crate::RELEASE_KEY_ID;

/// Environment variable with the comma-separated trusted keys.
///
/// Each entry has the form `key_id:hex_public_key`, separated by commas.
pub const RELEASE_VERIFICATION_KEYS_ENV: &str = "GTA6RP_RELEASE_VERIFICATION_KEYS";
/// Environment variable with the single trusted key (legacy form).
///
/// The hex-encoded public key belongs to the default key ID [`RELEASE_KEY_ID`].
pub const RELEASE_VERIFICATION_KEY_ENV: &str = "GTA6RP_RELEASE_VERIFICATION_KEY";

/// Load the trusted release keys from the environment.
///
/// [`RELEASE_VERIFICATION_KEYS_ENV`] takes a list of `key_id:hex` entries;
/// [`RELEASE_VERIFICATION_KEY_ENV`] is the single-key form with the default
/// key ID. Setting both is rejected so the trust set is unambiguous.
///
/// # Errors
/// Returns a description of the failure when neither variable is set, both
/// are set, or a value cannot be used as a trusted key list.
pub fn trusted_release_keys_from_env() -> Result<VerificationKeySet, String> {
    trusted_release_keys(
        std::env::var(RELEASE_VERIFICATION_KEYS_ENV).ok().as_deref(),
        std::env::var(RELEASE_VERIFICATION_KEY_ENV).ok().as_deref(),
    )
}

fn trusted_release_keys(
    key_list: Option<&str>,
    single_key: Option<&str>,
) -> Result<VerificationKeySet, String> {
    match (key_list, single_key) {
        (Some(_), Some(_)) => Err(format!(
            "set only one of {RELEASE_VERIFICATION_KEYS_ENV} and {RELEASE_VERIFICATION_KEY_ENV}"
        )),
        (Some(spec), None) => VerificationKeySet::from_spec(spec).map_err(|error| {
            format!("{RELEASE_VERIFICATION_KEYS_ENV} is not a valid key list: {error}")
        }),
        (None, Some(hex_key)) => {
            let bytes = hex::decode(hex_key.trim())
                .map_err(|_| format!("{RELEASE_VERIFICATION_KEY_ENV} is not hex-encoded"))?;
            let key = VerificationKey::from_bytes(RELEASE_KEY_ID, &bytes).map_err(|error| {
                format!("{RELEASE_VERIFICATION_KEY_ENV} is not a valid key: {error}")
            })?;
            Ok(VerificationKeySet::from_key(key))
        }
        (None, None) => Err(format!(
            "{RELEASE_VERIFICATION_KEY_ENV} or {RELEASE_VERIFICATION_KEYS_ENV} is not set"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gta6rp_verification::SigningKeyHandle;

    fn public_hex(key: &VerificationKey) -> String {
        hex::encode(key.as_bytes())
    }

    #[test]
    fn reads_the_single_key_form_with_the_default_key_id() {
        let (_signing, verification) = SigningKeyHandle::generate(RELEASE_KEY_ID).expect("key");
        let trusted = trusted_release_keys(None, Some(&public_hex(&verification))).expect("key");

        assert!(
            trusted.key(RELEASE_KEY_ID).is_some(),
            "the legacy variable must use the default key ID"
        );
    }

    #[test]
    fn reads_the_key_list_form() {
        let (_old_signing, old) = SigningKeyHandle::generate("release-key-1").expect("old key");
        let (_new_signing, new) = SigningKeyHandle::generate("release-key-2").expect("new key");
        let spec = format!(
            "release-key-1:{},release-key-2:{}",
            public_hex(&old),
            public_hex(&new)
        );

        let trusted = trusted_release_keys(Some(&spec), None).expect("key list");
        assert!(trusted.key("release-key-1").is_some());
        assert!(trusted.key("release-key-2").is_some());
    }

    #[test]
    fn rejects_a_conflicting_or_missing_configuration() {
        let (_signing, verification) = SigningKeyHandle::generate(RELEASE_KEY_ID).expect("key");
        let hex_key = public_hex(&verification);
        let spec = format!("{RELEASE_KEY_ID}:{hex_key}");

        let error = trusted_release_keys(Some(&spec), Some(&hex_key)).expect_err("both set");
        assert!(error.contains("only one"), "unexpected error: {error}");

        let error = trusted_release_keys(None, None).expect_err("neither set");
        assert!(error.contains("not set"), "unexpected error: {error}");

        let error = trusted_release_keys(Some(""), None).expect_err("empty list");
        assert!(error.contains("key list"), "unexpected error: {error}");

        let error = trusted_release_keys(None, Some("not hex")).expect_err("bad key");
        assert!(error.contains("hex"), "unexpected error: {error}");
    }
}
