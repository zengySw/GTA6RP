//! Refresh-token storage.
//!
//! The token is kept in the operating system's secure storage (Windows
//! Credential Manager, macOS Keychain, Linux Secret Service). If that storage
//! is unavailable, for example on a Linux session without a secret service,
//! the token is kept in memory only: sign-in keeps working, but the session is
//! not remembered after the application closes. Callers learn which of the two
//! happened from [`Persistence`] so the UI can say so.

use std::sync::Mutex;

const SERVICE_NAME: &str = "gta6rp-launcher";
const REFRESH_TOKEN_ACCOUNT: &str = "refresh-token";

/// Where a stored token ended up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Persistence {
    /// Saved in the OS secure storage and survives restarts.
    Secure,
    /// Kept in memory only; lost when the application closes.
    MemoryOnly,
}

/// Minimal secure-storage interface, so the fallback logic is testable.
pub trait SecretBackend: Send + Sync {
    fn set(&self, secret: &str) -> Result<(), ()>;
    fn get(&self) -> Option<String>;
    fn delete(&self);
}

/// Backend that talks to the OS secure storage through `keyring`.
pub struct KeyringBackend;

impl KeyringBackend {
    fn entry() -> Option<keyring::v1::Entry> {
        keyring::v1::Entry::new(SERVICE_NAME, REFRESH_TOKEN_ACCOUNT).ok()
    }
}

impl SecretBackend for KeyringBackend {
    fn set(&self, secret: &str) -> Result<(), ()> {
        Self::entry()
            .ok_or(())?
            .set_password(secret)
            .map_err(|_| ())
    }

    fn get(&self) -> Option<String> {
        Self::entry()?.get_password().ok()
    }

    fn delete(&self) {
        if let Some(entry) = Self::entry() {
            let _ = entry.delete_credential();
        }
    }
}

/// Stores the refresh token with an in-memory fallback.
pub struct TokenVault<B: SecretBackend> {
    backend: B,
    memory: Mutex<Option<String>>,
}

impl<B: SecretBackend> TokenVault<B> {
    pub const fn new(backend: B) -> Self {
        Self {
            backend,
            memory: Mutex::new(None),
        }
    }

    /// Saves the token, preferring secure storage.
    pub fn store(&self, token: &str) -> Persistence {
        if self.backend.set(token).is_ok() {
            self.set_memory(None);
            Persistence::Secure
        } else {
            self.set_memory(Some(token.to_owned()));
            Persistence::MemoryOnly
        }
    }

    /// Returns the current token: the in-memory one if the secure storage
    /// was unavailable when it was saved, otherwise the stored one.
    pub fn load(&self) -> Option<String> {
        self.memory
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
            .or_else(|| self.backend.get())
    }

    /// Removes the token from both places.
    pub fn delete(&self) {
        self.backend.delete();
        self.set_memory(None);
    }

    fn set_memory(&self, value: Option<String>) {
        if let Ok(mut guard) = self.memory.lock() {
            *guard = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    struct FakeBackend {
        available: bool,
        stored: Mutex<Option<String>>,
    }

    impl FakeBackend {
        fn new(available: bool) -> Self {
            Self {
                available,
                stored: Mutex::new(None),
            }
        }
    }

    impl SecretBackend for FakeBackend {
        fn set(&self, secret: &str) -> Result<(), ()> {
            if !self.available {
                return Err(());
            }
            *self.stored.lock().map_err(|_| ())? = Some(secret.to_owned());
            Ok(())
        }

        fn get(&self) -> Option<String> {
            self.stored.lock().ok().and_then(|guard| guard.clone())
        }

        fn delete(&self) {
            if let Ok(mut guard) = self.stored.lock() {
                *guard = None;
            }
        }
    }

    #[test]
    fn stores_in_secure_storage_when_available() {
        let vault = TokenVault::new(FakeBackend::new(true));
        assert_eq!(vault.store("rt_one"), Persistence::Secure);
        assert_eq!(vault.load().as_deref(), Some("rt_one"));
    }

    #[test]
    fn falls_back_to_memory_when_storage_is_unavailable() {
        let vault = TokenVault::new(FakeBackend::new(false));
        assert_eq!(vault.store("rt_one"), Persistence::MemoryOnly);
        assert_eq!(vault.load().as_deref(), Some("rt_one"));
    }

    #[test]
    fn rotated_token_replaces_the_previous_one() {
        let vault = TokenVault::new(FakeBackend::new(false));
        vault.store("rt_one");
        vault.store("rt_two");
        assert_eq!(vault.load().as_deref(), Some("rt_two"));
    }

    #[test]
    fn secure_store_clears_a_stale_memory_token() {
        let vault = TokenVault::new(FakeBackend::new(true));
        vault.set_memory(Some("stale".to_owned()));
        vault.store("fresh");
        assert_eq!(vault.load().as_deref(), Some("fresh"));
    }

    #[test]
    fn delete_removes_the_token_everywhere() {
        let vault = TokenVault::new(FakeBackend::new(true));
        vault.store("rt_one");
        vault.delete();
        assert_eq!(vault.load(), None);

        let memory_only = TokenVault::new(FakeBackend::new(false));
        memory_only.store("rt_one");
        memory_only.delete();
        assert_eq!(memory_only.load(), None);
    }
}
