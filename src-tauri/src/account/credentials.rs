//! Account session persistence via OS keyring (isolated from AI provider keys).

use std::sync::{Mutex, MutexGuard};

use keyring::Entry;

use crate::services::credential_store::{CredentialError, CredentialPort};

/// Windows Credential Manager / OS keyring service for OPALUS account sessions.
pub const ACCOUNT_CREDENTIAL_SERVICE: &str = "com.opalus.app.account";

/// Single credential id for the persisted auth session blob.
pub const ACCOUNT_SESSION_CREDENTIAL_ID: &str = "supabase-session";

/// Written when delete fails during sign-out so bootstrap will not restore a live session.
/// Must not parse as a valid [`PersistedSession`].
pub const ACCOUNT_SESSION_TOMBSTONE: &str = "{\"opalus_session\":\"revoked\"}";

/// AI provider service name — must remain distinct (ADR-024).
pub const AI_PROVIDER_CREDENTIAL_SERVICE: &str = "com.opalus.app.ai-provider";

pub fn is_session_tombstone(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed == ACCOUNT_SESSION_TOMBSTONE || trimmed.contains("\"opalus_session\":\"revoked\"")
}

/// Account-scoped credential store. Uses `ACCOUNT_CREDENTIAL_SERVICE` only.
pub struct AccountCredentialStore {
    lock: Mutex<()>,
    mutation_gate: Mutex<()>,
}

impl AccountCredentialStore {
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(()),
            mutation_gate: Mutex::new(()),
        }
    }

    pub fn service_name(&self) -> &'static str {
        ACCOUNT_CREDENTIAL_SERVICE
    }

    pub fn get(&self, credential_id: &str) -> Result<Option<String>, CredentialError> {
        validate_id(credential_id)?;
        let _guard = lock_mutex(&self.lock)?;
        let entry =
            Entry::new(ACCOUNT_CREDENTIAL_SERVICE, credential_id).map_err(map_keyring_error)?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    pub fn set(&self, credential_id: &str, secret: &str) -> Result<(), CredentialError> {
        validate_id(credential_id)?;
        validate_secret(secret)?;
        let _guard = lock_mutex(&self.lock)?;
        let entry =
            Entry::new(ACCOUNT_CREDENTIAL_SERVICE, credential_id).map_err(map_keyring_error)?;
        entry.set_password(secret).map_err(map_keyring_error)
    }

    pub fn delete(&self, credential_id: &str) -> Result<(), CredentialError> {
        validate_id(credential_id)?;
        let _guard = lock_mutex(&self.lock)?;
        let entry =
            Entry::new(ACCOUNT_CREDENTIAL_SERVICE, credential_id).map_err(map_keyring_error)?;
        match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    /// Probe whether the OS store is usable without requiring a prior entry.
    pub fn probe_available(&self) -> bool {
        match self.get(ACCOUNT_SESSION_CREDENTIAL_ID) {
            Ok(_) => true,
            Err(CredentialError::NotFound) => true,
            Err(CredentialError::Unavailable) => false,
            Err(_) => false,
        }
    }

    pub fn with_mutation<R, F>(&self, f: F) -> Result<R, CredentialError>
    where
        F: FnOnce() -> R,
    {
        let _gate = lock_mutex(&self.mutation_gate)?;
        Ok(f())
    }
}

impl Default for AccountCredentialStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialPort for AccountCredentialStore {
    fn get(&self, credential_id: &str) -> Result<Option<String>, CredentialError> {
        AccountCredentialStore::get(self, credential_id)
    }

    fn set(&self, credential_id: &str, secret: &str) -> Result<(), CredentialError> {
        AccountCredentialStore::set(self, credential_id, secret)
    }

    fn delete(&self, credential_id: &str) -> Result<(), CredentialError> {
        AccountCredentialStore::delete(self, credential_id)
    }

    fn with_provider_mutation<R, F>(&self, f: F) -> Result<R, CredentialError>
    where
        F: FnOnce() -> R,
    {
        self.with_mutation(f)
    }
}

fn validate_id(credential_id: &str) -> Result<(), CredentialError> {
    if credential_id.is_empty() {
        return Err(CredentialError::InvalidInput);
    }
    Ok(())
}

fn validate_secret(secret: &str) -> Result<(), CredentialError> {
    if secret.is_empty() {
        return Err(CredentialError::InvalidInput);
    }
    Ok(())
}

fn lock_mutex(lock: &Mutex<()>) -> Result<MutexGuard<'_, ()>, CredentialError> {
    lock.lock().map_err(|_| CredentialError::Internal)
}

fn map_keyring_error(error: keyring::Error) -> CredentialError {
    match error {
        keyring::Error::NoEntry => CredentialError::NotFound,
        keyring::Error::NoStorageAccess(_) | keyring::Error::PlatformFailure(_) => {
            CredentialError::Unavailable
        }
        keyring::Error::TooLong(_, _) | keyring::Error::Invalid(_, _) => {
            CredentialError::InvalidInput
        }
        keyring::Error::Ambiguous(_) => CredentialError::Ambiguous,
        keyring::Error::BadEncoding(_) => CredentialError::Internal,
        _ => CredentialError::Internal,
    }
}

/// In-memory account credentials for tests (never touches the OS; never files).
#[cfg(test)]
pub struct MemoryAccountCredentialStore {
    entries: Mutex<std::collections::HashMap<String, String>>,
    unavailable: Mutex<bool>,
    delete_fails: Mutex<bool>,
    mutation_gate: Mutex<()>,
}

#[cfg(test)]
impl MemoryAccountCredentialStore {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(std::collections::HashMap::new()),
            unavailable: Mutex::new(false),
            delete_fails: Mutex::new(false),
            mutation_gate: Mutex::new(()),
        }
    }

    pub fn set_unavailable(&self, value: bool) {
        *self.unavailable.lock().expect("unavailable lock") = value;
    }

    pub fn set_delete_fails(&self, value: bool) {
        *self.delete_fails.lock().expect("delete_fails") = value;
    }

    pub fn contains(&self, credential_id: &str) -> bool {
        self.entries
            .lock()
            .expect("entries")
            .contains_key(credential_id)
    }

    pub fn raw_get(&self, credential_id: &str) -> Option<String> {
        self.entries
            .lock()
            .expect("entries")
            .get(credential_id)
            .cloned()
    }
}

#[cfg(test)]
impl CredentialPort for MemoryAccountCredentialStore {
    fn get(&self, credential_id: &str) -> Result<Option<String>, CredentialError> {
        validate_id(credential_id)?;
        if *self.unavailable.lock().map_err(|_| CredentialError::Internal)? {
            return Err(CredentialError::Unavailable);
        }
        Ok(self
            .entries
            .lock()
            .map_err(|_| CredentialError::Internal)?
            .get(credential_id)
            .cloned())
    }

    fn set(&self, credential_id: &str, secret: &str) -> Result<(), CredentialError> {
        validate_id(credential_id)?;
        validate_secret(secret)?;
        if *self.unavailable.lock().map_err(|_| CredentialError::Internal)? {
            return Err(CredentialError::Unavailable);
        }
        self.entries
            .lock()
            .map_err(|_| CredentialError::Internal)?
            .insert(credential_id.to_string(), secret.to_string());
        Ok(())
    }

    fn delete(&self, credential_id: &str) -> Result<(), CredentialError> {
        validate_id(credential_id)?;
        if *self.unavailable.lock().map_err(|_| CredentialError::Internal)? {
            return Err(CredentialError::Unavailable);
        }
        if *self.delete_fails.lock().map_err(|_| CredentialError::Internal)? {
            return Err(CredentialError::Internal);
        }
        self.entries
            .lock()
            .map_err(|_| CredentialError::Internal)?
            .remove(credential_id);
        Ok(())
    }

    fn with_provider_mutation<R, F>(&self, f: F) -> Result<R, CredentialError>
    where
        F: FnOnce() -> R,
    {
        let _gate = lock_mutex(&self.mutation_gate)?;
        Ok(f())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::credential_store::SERVICE_NAME as AI_SERVICE;

    #[test]
    fn account_service_name_differs_from_ai() {
        assert_eq!(ACCOUNT_CREDENTIAL_SERVICE, "com.opalus.app.account");
        assert_eq!(AI_PROVIDER_CREDENTIAL_SERVICE, "com.opalus.app.ai-provider");
        assert_eq!(AI_SERVICE, "com.opalus.app.ai-provider");
        assert_ne!(ACCOUNT_CREDENTIAL_SERVICE, AI_SERVICE);
        assert_ne!(ACCOUNT_CREDENTIAL_SERVICE, AI_PROVIDER_CREDENTIAL_SERVICE);
    }

    #[test]
    fn memory_store_round_trip_and_delete() {
        let store = MemoryAccountCredentialStore::new();
        assert!(store.get(ACCOUNT_SESSION_CREDENTIAL_ID).unwrap().is_none());
        store
            .set(ACCOUNT_SESSION_CREDENTIAL_ID, "{\"session\":true}")
            .unwrap();
        assert!(store.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
        let got = store.get(ACCOUNT_SESSION_CREDENTIAL_ID).unwrap().unwrap();
        assert_eq!(got, "{\"session\":true}");
        store.delete(ACCOUNT_SESSION_CREDENTIAL_ID).unwrap();
        assert!(!store.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
    }

    #[test]
    fn unavailable_store_does_not_fallback_to_plaintext() {
        let store = MemoryAccountCredentialStore::new();
        store.set_unavailable(true);
        let err = store
            .set(ACCOUNT_SESSION_CREDENTIAL_ID, "secret-value")
            .unwrap_err();
        assert_eq!(err, CredentialError::Unavailable);
        store.set_unavailable(false);
        assert!(!store.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
    }
}
