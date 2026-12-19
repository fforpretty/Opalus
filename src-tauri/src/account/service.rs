//! Process-wide account auth state. Single owner of session secrets.

use std::sync::Mutex;

use super::config::{load_supabase_config, SupabaseConfig};
use super::credentials::{
    is_session_tombstone, AccountCredentialStore, ACCOUNT_SESSION_CREDENTIAL_ID,
    ACCOUNT_SESSION_TOMBSTONE,
};
use super::error::AuthError;
use super::http::{self, UreqAuthClient};
#[cfg(test)]
use super::http::AuthHttpPort;
use super::lifecycle::{
    access_freshness, is_refresh_rejected, parse_persisted_session_json, status_for_freshness,
    AccessFreshness, SessionStatus, REFRESH_SKEW_SECS,
};
use super::results::{
    PasswordResetRequestResult, ResendVerificationResult, SignOutResult, SignUpResult,
};
use super::session::{OwnedSession, SignupParse};
use super::view::AccountView;
use crate::services::credential_store::{CredentialError, CredentialPort};

/// In-memory public snapshot (no tokens).
#[derive(Debug, Clone)]
pub struct AccountAuthSnapshot {
    pub signed_in: bool,
    pub email: Option<String>,
    pub user_id: Option<String>,
    pub expires_at: Option<String>,
    pub keyring_available: bool,
    pub session_status: SessionStatus,
}

impl Default for AccountAuthSnapshot {
    fn default() -> Self {
        Self {
            signed_in: false,
            email: None,
            user_id: None,
            expires_at: None,
            keyring_available: true,
            session_status: SessionStatus::SignedOut,
        }
    }
}

struct InnerState {
    snapshot: AccountAuthSnapshot,
    /// Access / refresh tokens — never serialized to frontend.
    session: Option<OwnedSession>,
}

/// Unified account authentication service (Rust-owned sessions).
pub struct AccountAuthService {
    config: SupabaseConfig,
    credentials: AccountCredentialStore,
    http: UreqAuthClient,
    state: Mutex<InnerState>,
    /// Serializes sign-in / sign-out / refresh mutations (one refresh at a time).
    mutation_gate: Mutex<()>,
}

impl AccountAuthService {
    /// Soft bootstrap: never fails the process. May attempt one refresh if needed.
    pub fn bootstrap() -> Self {
        let config = load_supabase_config();
        let credentials = AccountCredentialStore::new();
        let keyring_available = credentials.probe_available();
        let service = Self {
            config,
            credentials,
            http: UreqAuthClient::new(),
            state: Mutex::new(InnerState {
                snapshot: AccountAuthSnapshot {
                    signed_in: false,
                    email: None,
                    user_id: None,
                    expires_at: None,
                    keyring_available,
                    session_status: if keyring_available {
                        SessionStatus::SignedOut
                    } else {
                        SessionStatus::KeyringUnavailable
                    },
                },
                session: None,
            }),
            mutation_gate: Mutex::new(()),
        };
        {
            let _gate = service
                .mutation_gate
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            service.restore_from_keyring_locked();
        }
        service
    }

    pub fn config(&self) -> &SupabaseConfig {
        &self.config
    }

    /// Snapshot for UI. Retries keyring persist when needed; soft-refreshes within skew.
    pub fn account_view(&self) -> AccountView {
        let _gate = self.mutation_gate.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.retry_persist_if_needed_locked();
        let _ = self.ensure_fresh_locked();
        self.account_view_unlocked()
    }

    pub fn sign_up(&self, email: String, password: String) -> Result<SignUpResult, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap_or_else(|e| e.into_inner());
        let email = normalize_email(&email)?;
        validate_new_password(&password)?;
        ensure_configured(&self.config)?;

        let parsed = http::signup(&self.http, &self.config, &email, &password)?;
        match parsed {
            SignupParse::Pending(pending) => Ok(SignUpResult {
                pending_email_verification: true,
                email: pending.email.or(Some(email)),
                account: self.account_view_unlocked(),
            }),
            SignupParse::Session(session) => {
                self.persist_and_activate_locked(session)?;
                Ok(SignUpResult {
                    pending_email_verification: false,
                    email: Some(email),
                    account: self.account_view_unlocked(),
                })
            }
        }
    }

    pub fn sign_in(&self, email: String, password: String) -> Result<AccountView, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap_or_else(|e| e.into_inner());
        let email = normalize_email(&email)?;
        validate_password_for_login(&password)?;
        ensure_configured(&self.config)?;
        self.require_keyring_locked()?;

        let session = http::sign_in_password(&self.http, &self.config, &email, &password)?;
        self.persist_and_activate_locked(session)?;
        Ok(self.account_view_unlocked())
    }

    pub fn resend_verification(
        &self,
        email: String,
    ) -> Result<ResendVerificationResult, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap_or_else(|e| e.into_inner());
        let email = normalize_email(&email)?;
        ensure_configured(&self.config)?;
        http::resend_signup(&self.http, &self.config, &email)?;
        Ok(ResendVerificationResult { sent: true })
    }

    pub fn sign_out(&self) -> Result<SignOutResult, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap_or_else(|e| e.into_inner());

        let access_token = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state
                .session
                .as_ref()
                .map(|s| s.access_token.clone())
        };

        let remote_ok = match (self.config.is_configured(), access_token.as_deref()) {
            (true, Some(token)) => Some(http::logout(&self.http, &self.config, token).is_ok()),
            _ => None,
        };

        self.clear_memory_locked(SessionStatus::SignedOut);

        let keyring_cleared = self.clear_keyring_session_locked();

        if !keyring_cleared {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state.snapshot.session_status = SessionStatus::PersistFailed;
            state.snapshot.signed_in = false;
        }

        Ok(SignOutResult {
            local_cleared: keyring_cleared,
            remote_ok,
            account: self.account_view_unlocked(),
        })
    }

    pub fn request_password_reset(
        &self,
        email: String,
    ) -> Result<PasswordResetRequestResult, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap_or_else(|e| e.into_inner());
        let email = normalize_email(&email)?;
        ensure_configured(&self.config)?;
        http::request_password_recovery(&self.http, &self.config, &email)?;
        Ok(PasswordResetRequestResult { sent: true })
    }

    /// Verify recovery OTP, set the new password, and persist a signed-in session.
    pub fn reset_password_with_otp(
        &self,
        email: String,
        token: String,
        new_password: String,
    ) -> Result<AccountView, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap_or_else(|e| e.into_inner());
        let email = normalize_email(&email)?;
        let token = normalize_otp(&token)?;
        validate_new_password(&new_password)?;
        ensure_configured(&self.config)?;
        self.require_keyring_locked()?;

        let session =
            http::verify_email_otp(&self.http, &self.config, &email, &token, "recovery")?;
        http::update_user_password(
            &self.http,
            &self.config,
            &session.access_token,
            &new_password,
        )?;
        self.persist_and_activate_locked(session)?;
        Ok(self.account_view_unlocked())
    }

    /// Re-authenticate with the current password, then set a new password.
    pub fn change_password(
        &self,
        current_password: String,
        new_password: String,
    ) -> Result<AccountView, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap_or_else(|e| e.into_inner());
        validate_password_for_login(&current_password)?;
        validate_new_password(&new_password)?;
        if current_password == new_password {
            return Err(AuthError::WeakPassword);
        }
        ensure_configured(&self.config)?;
        self.require_keyring_locked()?;

        let email = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if !state.snapshot.signed_in {
                return Err(AuthError::SessionInvalid);
            }
            state
                .snapshot
                .email
                .clone()
                .ok_or(AuthError::SessionInvalid)?
        };

        let session =
            http::sign_in_password(&self.http, &self.config, &email, &current_password)?;
        http::update_user_password(
            &self.http,
            &self.config,
            &session.access_token,
            &new_password,
        )?;
        self.persist_and_activate_locked(session)?;
        Ok(self.account_view_unlocked())
    }

    /// Soft restore from keyring (+ optional refresh). Never panics; never touches SQLite.
    fn restore_from_keyring_locked(&self) {
        if !self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .snapshot
            .keyring_available
        {
            return;
        }
        if !self.config.is_configured() {
            return;
        }

        let raw = match self.credentials.get(ACCOUNT_SESSION_CREDENTIAL_ID) {
            Ok(Some(v)) => v,
            Ok(None) => return,
            Err(CredentialError::Unavailable) => {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                state.snapshot.keyring_available = false;
                state.snapshot.session_status = SessionStatus::KeyringUnavailable;
                return;
            }
            Err(_) => return,
        };

        if is_session_tombstone(&raw) {
            let _ = self.credentials.delete(ACCOUNT_SESSION_CREDENTIAL_ID);
            self.clear_memory_locked(SessionStatus::SignedOut);
            return;
        }

        let session = match parse_persisted_session_json(&raw) {
            Ok(s) => s,
            Err(_) => {
                // Corrupt blob: delete and stay signed out.
                let _ = self.credentials.delete(ACCOUNT_SESSION_CREDENTIAL_ID);
                self.clear_memory_locked(SessionStatus::Invalid);
                return;
            }
        };

        let freshness = access_freshness(&session, super::lifecycle::now_unix(), REFRESH_SKEW_SECS);
        match freshness {
            AccessFreshness::Fresh | AccessFreshness::Expiring => {
                // Usable access token — restore without claiming remote revalidation.
                let status = status_for_freshness(freshness);
                self.activate_memory_locked(session, status);
                if matches!(freshness, AccessFreshness::Expiring) {
                    let _ = self.refresh_locked();
                }
            }
            AccessFreshness::Expired => {
                // Keep session in memory for refresh attempt; do not mark signed_in yet.
                {
                    let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    state.snapshot.email = session.email.clone();
                    state.snapshot.user_id = Some(session.user_id.clone());
                    state.snapshot.expires_at = session.expires_at_iso();
                    state.snapshot.signed_in = false;
                    state.snapshot.session_status = SessionStatus::Refreshing;
                    state.session = Some(session);
                }
                match self.refresh_locked() {
                    Ok(()) => {}
                    Err(AuthError::NetworkError) | Err(AuthError::ServerError) | Err(AuthError::RateLimited) => {
                        // Keep keyring; do not forge signed_in.
                        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                        state.snapshot.signed_in = false;
                        state.snapshot.session_status = SessionStatus::NetworkError;
                    }
                    Err(err) if is_refresh_rejected(&err) => {
                        self.clear_invalid_session_locked();
                    }
                    Err(_) => {
                        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                        state.snapshot.signed_in = false;
                        state.snapshot.session_status = SessionStatus::NetworkError;
                    }
                }
            }
        }
    }

    fn ensure_fresh_locked(&self) -> Result<(), AuthError> {
        let freshness = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            match &state.session {
                None => return Ok(()),
                Some(session) => {
                    access_freshness(session, super::lifecycle::now_unix(), REFRESH_SKEW_SECS)
                }
            }
        };
        match freshness {
            AccessFreshness::Fresh => {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if state.snapshot.signed_in
                    && state.snapshot.session_status != SessionStatus::PersistFailed
                {
                    state.snapshot.session_status = SessionStatus::Valid;
                }
                Ok(())
            }
            AccessFreshness::Expiring | AccessFreshness::Expired => self.refresh_locked(),
        }
    }

    /// After refresh rotation, Keyring may still hold a dead RT. Retry writing the
    /// in-memory session without clearing it on failure.
    fn retry_persist_if_needed_locked(&self) -> Result<(), AuthError> {
        let session = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.snapshot.session_status != SessionStatus::PersistFailed {
                return Ok(());
            }
            state.session.clone()
        };
        let Some(session) = session else {
            return Ok(());
        };
        if self.require_keyring_locked().is_err() {
            return Err(AuthError::KeyringUnavailable);
        }
        let blob = session.to_keyring_json()?;
        match self.credentials.set(ACCOUNT_SESSION_CREDENTIAL_ID, &blob) {
            Ok(()) => {
                let freshness =
                    access_freshness(&session, super::lifecycle::now_unix(), REFRESH_SKEW_SECS);
                self.activate_memory_locked(session, status_for_freshness(freshness));
                Ok(())
            }
            Err(CredentialError::Unavailable) => Err(AuthError::KeyringUnavailable),
            Err(_) => Err(AuthError::SessionPersistFailed),
        }
    }

    /// Delete session secret; if delete fails, overwrite with a tombstone so
    /// bootstrap will not restore a live session. Returns whether local wipe succeeded.
    fn clear_keyring_session_locked(&self) -> bool {
        match self.credentials.delete(ACCOUNT_SESSION_CREDENTIAL_ID) {
            Ok(()) => true,
            Err(CredentialError::NotFound) => true,
            Err(_) => match self
                .credentials
                .set(ACCOUNT_SESSION_CREDENTIAL_ID, ACCOUNT_SESSION_TOMBSTONE)
            {
                Ok(()) => true,
                Err(_) => false,
            },
        }
    }

    fn refresh_locked(&self) -> Result<(), AuthError> {
        if !self.config.is_configured() {
            return Err(AuthError::NotConfigured);
        }
        let refresh_token = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let refresh_token = match state.session.as_ref() {
                Some(session) => session.refresh_token.clone(),
                None => return Err(AuthError::SessionInvalid),
            };
            state.snapshot.session_status = SessionStatus::Refreshing;
            refresh_token
        };

        let new_session = match http::refresh_session(&self.http, &self.config, &refresh_token) {
            Ok(s) => s,
            Err(err) if is_refresh_rejected(&err) => {
                self.clear_invalid_session_locked();
                return Err(err);
            }
            Err(AuthError::NetworkError) => {
                self.mark_network_error_locked();
                return Err(AuthError::NetworkError);
            }
            Err(err) => {
                // Transient server / rate limit: keep credentials.
                self.mark_network_error_locked();
                return Err(err);
            }
        };

        // Rotation: server already issued a new refresh token — must not keep using the old one.
        self.persist_rotated_session_locked(new_session)
    }

    fn mark_network_error_locked(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let now = super::lifecycle::now_unix();
        let snapshot = state.session.as_ref().map(|session| {
            (
                access_freshness(session, now, REFRESH_SKEW_SECS),
                session.email.clone(),
                session.user_id.clone(),
                session.expires_at_iso(),
            )
        });
        match snapshot {
            Some((AccessFreshness::Fresh | AccessFreshness::Expiring, email, user_id, expires_at)) => {
                state.snapshot.signed_in = true;
                state.snapshot.session_status = SessionStatus::NetworkError;
                state.snapshot.email = email;
                state.snapshot.user_id = Some(user_id);
                state.snapshot.expires_at = expires_at;
            }
            Some((AccessFreshness::Expired, _, _, _)) | None => {
                state.snapshot.signed_in = false;
                state.snapshot.session_status = SessionStatus::NetworkError;
            }
        }
    }

    fn clear_invalid_session_locked(&self) {
        let _ = self.credentials.delete(ACCOUNT_SESSION_CREDENTIAL_ID);
        self.clear_memory_locked(SessionStatus::Invalid);
    }

    fn clear_memory_locked(&self, status: SessionStatus) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.session = None;
        state.snapshot.signed_in = false;
        state.snapshot.email = None;
        state.snapshot.user_id = None;
        state.snapshot.expires_at = None;
        state.snapshot.session_status = status;
    }

    fn activate_memory_locked(&self, session: OwnedSession, status: SessionStatus) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.snapshot.signed_in = true;
        state.snapshot.email = session.email.clone();
        state.snapshot.user_id = Some(session.user_id.clone());
        state.snapshot.expires_at = session.expires_at_iso();
        state.snapshot.session_status = status;
        state.session = Some(session);
    }

    fn require_keyring_locked(&self) -> Result<(), AuthError> {
        let available = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .snapshot
            .keyring_available;
        if available {
            Ok(())
        } else {
            Err(AuthError::KeyringUnavailable)
        }
    }

    fn persist_and_activate_locked(&self, session: OwnedSession) -> Result<(), AuthError> {
        self.require_keyring_locked()?;
        let blob = session.to_keyring_json()?;
        match self.credentials.set(ACCOUNT_SESSION_CREDENTIAL_ID, &blob) {
            Ok(()) => {}
            Err(CredentialError::Unavailable) => return Err(AuthError::KeyringUnavailable),
            Err(_) => return Err(AuthError::SessionPersistFailed),
        }

        let freshness = access_freshness(&session, super::lifecycle::now_unix(), REFRESH_SKEW_SECS);
        self.activate_memory_locked(session, status_for_freshness(freshness));
        Ok(())
    }

    /// After a successful refresh response the previous refresh token is dead.
    /// Keep the new session in memory even if keyring write fails, and surface PersistFailed.
    fn persist_rotated_session_locked(&self, session: OwnedSession) -> Result<(), AuthError> {
        if self.require_keyring_locked().is_err() {
            self.activate_memory_locked(session, SessionStatus::PersistFailed);
            return Err(AuthError::SessionPersistFailed);
        }
        let blob = session.to_keyring_json()?;
        match self.credentials.set(ACCOUNT_SESSION_CREDENTIAL_ID, &blob) {
            Ok(()) => {
                let freshness =
                    access_freshness(&session, super::lifecycle::now_unix(), REFRESH_SKEW_SECS);
                self.activate_memory_locked(session, status_for_freshness(freshness));
                Ok(())
            }
            Err(_) => {
                self.activate_memory_locked(session, SessionStatus::PersistFailed);
                Err(AuthError::SessionPersistFailed)
            }
        }
    }

    fn account_view_unlocked(&self) -> AccountView {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        AccountView::from_snapshot(&state.snapshot, &self.config)
    }
}

/// Testable auth engine using injectable credential + HTTP ports.
#[cfg(test)]
pub struct AuthTestEngine<C: CredentialPort, H: AuthHttpPort> {
    pub config: SupabaseConfig,
    pub credentials: C,
    pub http: H,
    state: Mutex<InnerState>,
    mutation_gate: Mutex<()>,
}

#[cfg(test)]
impl<C: CredentialPort, H: AuthHttpPort> AuthTestEngine<C, H> {
    pub fn new(config: SupabaseConfig, credentials: C, http: H, keyring_available: bool) -> Self {
        Self {
            config,
            credentials,
            http,
            state: Mutex::new(InnerState {
                snapshot: AccountAuthSnapshot {
                    signed_in: false,
                    email: None,
                    user_id: None,
                    expires_at: None,
                    keyring_available,
                    session_status: if keyring_available {
                        SessionStatus::SignedOut
                    } else {
                        SessionStatus::KeyringUnavailable
                    },
                },
                session: None,
            }),
            mutation_gate: Mutex::new(()),
        }
    }

    pub fn restore(&self) {
        let _gate = self.mutation_gate.lock().unwrap();
        self.restore_from_keyring_locked();
    }

    pub fn account_view(&self) -> AccountView {
        let _gate = self.mutation_gate.lock().unwrap();
        let _ = self.retry_persist_if_needed_locked();
        let _ = self.ensure_fresh_locked();
        self.account_view_unlocked()
    }

    pub fn ensure_fresh(&self) -> Result<(), AuthError> {
        let _gate = self.mutation_gate.lock().unwrap();
        let _ = self.retry_persist_if_needed_locked();
        self.ensure_fresh_locked()
    }

    /// Read AccountView without triggering refresh (tests).
    pub fn peek_view(&self) -> AccountView {
        self.account_view_unlocked()
    }

    /// Inject an in-memory session without keyring IO (tests).
    pub fn inject_session(&self, session: OwnedSession, status: SessionStatus) {
        let _gate = self.mutation_gate.lock().unwrap();
        self.activate_memory_locked(session, status);
    }

    pub fn sign_up(&self, email: String, password: String) -> Result<SignUpResult, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap();
        let email = normalize_email(&email)?;
        validate_new_password(&password)?;
        ensure_configured(&self.config)?;
        let parsed = http::signup(&self.http, &self.config, &email, &password)?;
        match parsed {
            SignupParse::Pending(pending) => Ok(SignUpResult {
                pending_email_verification: true,
                email: pending.email.or(Some(email)),
                account: self.account_view_unlocked(),
            }),
            SignupParse::Session(session) => {
                self.persist_and_activate_locked(session)?;
                Ok(SignUpResult {
                    pending_email_verification: false,
                    email: Some(email),
                    account: self.account_view_unlocked(),
                })
            }
        }
    }

    pub fn sign_in(&self, email: String, password: String) -> Result<AccountView, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap();
        let email = normalize_email(&email)?;
        validate_password_for_login(&password)?;
        ensure_configured(&self.config)?;
        if !self.state.lock().unwrap().snapshot.keyring_available {
            return Err(AuthError::KeyringUnavailable);
        }
        let session = http::sign_in_password(&self.http, &self.config, &email, &password)?;
        self.persist_and_activate_locked(session)?;
        Ok(self.account_view_unlocked())
    }

    pub fn sign_out(&self) -> Result<SignOutResult, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap();
        let access_token = self
            .state
            .lock()
            .unwrap()
            .session
            .as_ref()
            .map(|s| s.access_token.clone());
        let remote_ok = match (self.config.is_configured(), access_token.as_deref()) {
            (true, Some(token)) => Some(http::logout(&self.http, &self.config, token).is_ok()),
            _ => None,
        };
        self.clear_memory_locked(SessionStatus::SignedOut);
        let keyring_cleared = self.clear_keyring_session_locked();
        if !keyring_cleared {
            let mut state = self.state.lock().unwrap();
            state.snapshot.session_status = SessionStatus::PersistFailed;
            state.snapshot.signed_in = false;
        }
        Ok(SignOutResult {
            local_cleared: keyring_cleared,
            remote_ok,
            account: self.account_view_unlocked(),
        })
    }

    pub fn request_password_reset(
        &self,
        email: String,
    ) -> Result<PasswordResetRequestResult, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap();
        let email = normalize_email(&email)?;
        ensure_configured(&self.config)?;
        http::request_password_recovery(&self.http, &self.config, &email)?;
        Ok(PasswordResetRequestResult { sent: true })
    }

    pub fn reset_password_with_otp(
        &self,
        email: String,
        token: String,
        new_password: String,
    ) -> Result<AccountView, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap();
        let email = normalize_email(&email)?;
        let token = normalize_otp(&token)?;
        validate_new_password(&new_password)?;
        ensure_configured(&self.config)?;
        if !self.state.lock().unwrap().snapshot.keyring_available {
            return Err(AuthError::KeyringUnavailable);
        }
        let session =
            http::verify_email_otp(&self.http, &self.config, &email, &token, "recovery")?;
        http::update_user_password(
            &self.http,
            &self.config,
            &session.access_token,
            &new_password,
        )?;
        self.persist_and_activate_locked(session)?;
        Ok(self.account_view_unlocked())
    }

    pub fn change_password(
        &self,
        current_password: String,
        new_password: String,
    ) -> Result<AccountView, AuthError> {
        let _gate = self.mutation_gate.lock().unwrap();
        validate_password_for_login(&current_password)?;
        validate_new_password(&new_password)?;
        if current_password == new_password {
            return Err(AuthError::WeakPassword);
        }
        ensure_configured(&self.config)?;
        if !self.state.lock().unwrap().snapshot.keyring_available {
            return Err(AuthError::KeyringUnavailable);
        }
        let email = {
            let state = self.state.lock().unwrap();
            if !state.snapshot.signed_in {
                return Err(AuthError::SessionInvalid);
            }
            state
                .snapshot
                .email
                .clone()
                .ok_or(AuthError::SessionInvalid)?
        };
        let session =
            http::sign_in_password(&self.http, &self.config, &email, &current_password)?;
        http::update_user_password(
            &self.http,
            &self.config,
            &session.access_token,
            &new_password,
        )?;
        self.persist_and_activate_locked(session)?;
        Ok(self.account_view_unlocked())
    }

    fn restore_from_keyring_locked(&self) {
        if !self.state.lock().unwrap().snapshot.keyring_available {
            return;
        }
        if !self.config.is_configured() {
            return;
        }
        let raw = match self.credentials.get(ACCOUNT_SESSION_CREDENTIAL_ID) {
            Ok(Some(v)) => v,
            Ok(None) => return,
            Err(_) => return,
        };
        if is_session_tombstone(&raw) {
            let _ = self.credentials.delete(ACCOUNT_SESSION_CREDENTIAL_ID);
            self.clear_memory_locked(SessionStatus::SignedOut);
            return;
        }
        let session = match parse_persisted_session_json(&raw) {
            Ok(s) => s,
            Err(_) => {
                let _ = self.credentials.delete(ACCOUNT_SESSION_CREDENTIAL_ID);
                self.clear_memory_locked(SessionStatus::Invalid);
                return;
            }
        };
        let freshness = access_freshness(&session, super::lifecycle::now_unix(), REFRESH_SKEW_SECS);
        match freshness {
            AccessFreshness::Fresh | AccessFreshness::Expiring => {
                let status = status_for_freshness(freshness);
                self.activate_memory_locked(session, status);
                if matches!(freshness, AccessFreshness::Expiring) {
                    let _ = self.refresh_locked();
                }
            }
            AccessFreshness::Expired => {
                {
                    let mut state = self.state.lock().unwrap();
                    state.snapshot.email = session.email.clone();
                    state.snapshot.user_id = Some(session.user_id.clone());
                    state.snapshot.expires_at = session.expires_at_iso();
                    state.snapshot.signed_in = false;
                    state.snapshot.session_status = SessionStatus::Refreshing;
                    state.session = Some(session);
                }
                match self.refresh_locked() {
                    Ok(()) => {}
                    Err(AuthError::NetworkError)
                    | Err(AuthError::ServerError)
                    | Err(AuthError::RateLimited) => {
                        let mut state = self.state.lock().unwrap();
                        state.snapshot.signed_in = false;
                        state.snapshot.session_status = SessionStatus::NetworkError;
                    }
                    Err(err) if is_refresh_rejected(&err) => {
                        self.clear_invalid_session_locked();
                    }
                    Err(_) => {
                        let mut state = self.state.lock().unwrap();
                        state.snapshot.signed_in = false;
                        state.snapshot.session_status = SessionStatus::NetworkError;
                    }
                }
            }
        }
    }

    fn ensure_fresh_locked(&self) -> Result<(), AuthError> {
        let freshness = {
            let state = self.state.lock().unwrap();
            match &state.session {
                None => return Ok(()),
                Some(session) => {
                    access_freshness(session, super::lifecycle::now_unix(), REFRESH_SKEW_SECS)
                }
            }
        };
        match freshness {
            AccessFreshness::Fresh => {
                let mut state = self.state.lock().unwrap();
                if state.snapshot.signed_in
                    && state.snapshot.session_status != SessionStatus::PersistFailed
                {
                    state.snapshot.session_status = SessionStatus::Valid;
                }
                Ok(())
            }
            AccessFreshness::Expiring | AccessFreshness::Expired => self.refresh_locked(),
        }
    }

    fn refresh_locked(&self) -> Result<(), AuthError> {
        if !self.config.is_configured() {
            return Err(AuthError::NotConfigured);
        }
        let refresh_token = {
            let mut state = self.state.lock().unwrap();
            let refresh_token = match state.session.as_ref() {
                Some(session) => session.refresh_token.clone(),
                None => return Err(AuthError::SessionInvalid),
            };
            state.snapshot.session_status = SessionStatus::Refreshing;
            refresh_token
        };
        let new_session = match http::refresh_session(&self.http, &self.config, &refresh_token) {
            Ok(s) => s,
            Err(err) if is_refresh_rejected(&err) => {
                self.clear_invalid_session_locked();
                return Err(err);
            }
            Err(AuthError::NetworkError) => {
                self.mark_network_error_locked();
                return Err(AuthError::NetworkError);
            }
            Err(err) => {
                self.mark_network_error_locked();
                return Err(err);
            }
        };
        self.persist_rotated_session_locked(new_session)
    }

    fn mark_network_error_locked(&self) {
        let mut state = self.state.lock().unwrap();
        let now = super::lifecycle::now_unix();
        let snapshot = state.session.as_ref().map(|session| {
            (
                access_freshness(session, now, REFRESH_SKEW_SECS),
                session.email.clone(),
                session.user_id.clone(),
                session.expires_at_iso(),
            )
        });
        match snapshot {
            Some((AccessFreshness::Fresh | AccessFreshness::Expiring, email, user_id, expires_at)) => {
                state.snapshot.signed_in = true;
                state.snapshot.session_status = SessionStatus::NetworkError;
                state.snapshot.email = email;
                state.snapshot.user_id = Some(user_id);
                state.snapshot.expires_at = expires_at;
            }
            Some((AccessFreshness::Expired, _, _, _)) | None => {
                state.snapshot.signed_in = false;
                state.snapshot.session_status = SessionStatus::NetworkError;
            }
        }
    }

    fn clear_invalid_session_locked(&self) {
        let _ = self.credentials.delete(ACCOUNT_SESSION_CREDENTIAL_ID);
        self.clear_memory_locked(SessionStatus::Invalid);
    }

    fn clear_memory_locked(&self, status: SessionStatus) {
        let mut state = self.state.lock().unwrap();
        state.session = None;
        state.snapshot.signed_in = false;
        state.snapshot.email = None;
        state.snapshot.user_id = None;
        state.snapshot.expires_at = None;
        state.snapshot.session_status = status;
    }

    fn activate_memory_locked(&self, session: OwnedSession, status: SessionStatus) {
        let mut state = self.state.lock().unwrap();
        state.snapshot.signed_in = true;
        state.snapshot.email = session.email.clone();
        state.snapshot.user_id = Some(session.user_id.clone());
        state.snapshot.expires_at = session.expires_at_iso();
        state.snapshot.session_status = status;
        state.session = Some(session);
    }

    fn persist_and_activate_locked(&self, session: OwnedSession) -> Result<(), AuthError> {
        if !self.state.lock().unwrap().snapshot.keyring_available {
            return Err(AuthError::KeyringUnavailable);
        }
        let blob = session.to_keyring_json()?;
        match self.credentials.set(ACCOUNT_SESSION_CREDENTIAL_ID, &blob) {
            Ok(()) => {}
            Err(CredentialError::Unavailable) => return Err(AuthError::KeyringUnavailable),
            Err(_) => return Err(AuthError::SessionPersistFailed),
        }
        let freshness = access_freshness(&session, super::lifecycle::now_unix(), REFRESH_SKEW_SECS);
        self.activate_memory_locked(session, status_for_freshness(freshness));
        Ok(())
    }

    fn persist_rotated_session_locked(&self, session: OwnedSession) -> Result<(), AuthError> {
        if !self.state.lock().unwrap().snapshot.keyring_available {
            self.activate_memory_locked(session, SessionStatus::PersistFailed);
            return Err(AuthError::SessionPersistFailed);
        }
        let blob = session.to_keyring_json()?;
        match self.credentials.set(ACCOUNT_SESSION_CREDENTIAL_ID, &blob) {
            Ok(()) => {
                let freshness =
                    access_freshness(&session, super::lifecycle::now_unix(), REFRESH_SKEW_SECS);
                self.activate_memory_locked(session, status_for_freshness(freshness));
                Ok(())
            }
            Err(_) => {
                self.activate_memory_locked(session, SessionStatus::PersistFailed);
                Err(AuthError::SessionPersistFailed)
            }
        }
    }

    fn retry_persist_if_needed_locked(&self) -> Result<(), AuthError> {
        let session = {
            let state = self.state.lock().unwrap();
            if state.snapshot.session_status != SessionStatus::PersistFailed {
                return Ok(());
            }
            state.session.clone()
        };
        let Some(session) = session else {
            return Ok(());
        };
        if !self.state.lock().unwrap().snapshot.keyring_available {
            return Err(AuthError::KeyringUnavailable);
        }
        let blob = session.to_keyring_json()?;
        match self.credentials.set(ACCOUNT_SESSION_CREDENTIAL_ID, &blob) {
            Ok(()) => {
                let freshness =
                    access_freshness(&session, super::lifecycle::now_unix(), REFRESH_SKEW_SECS);
                self.activate_memory_locked(session, status_for_freshness(freshness));
                Ok(())
            }
            Err(CredentialError::Unavailable) => Err(AuthError::KeyringUnavailable),
            Err(_) => Err(AuthError::SessionPersistFailed),
        }
    }

    fn clear_keyring_session_locked(&self) -> bool {
        match self.credentials.delete(ACCOUNT_SESSION_CREDENTIAL_ID) {
            Ok(()) => true,
            Err(CredentialError::NotFound) => true,
            Err(_) => match self
                .credentials
                .set(ACCOUNT_SESSION_CREDENTIAL_ID, ACCOUNT_SESSION_TOMBSTONE)
            {
                Ok(()) => true,
                Err(_) => false,
            },
        }
    }

    fn account_view_unlocked(&self) -> AccountView {
        let state = self.state.lock().unwrap();
        AccountView::from_snapshot(&state.snapshot, &self.config)
    }
}

fn ensure_configured(config: &SupabaseConfig) -> Result<(), AuthError> {
    if config.is_configured() {
        Ok(())
    } else {
        Err(AuthError::NotConfigured)
    }
}

fn normalize_email(email: &str) -> Result<String, AuthError> {
    let trimmed = email.trim();
    if trimmed.is_empty() || !trimmed.contains('@') {
        return Err(AuthError::InvalidCredentials);
    }
    Ok(trimmed.to_string())
}

const MIN_PASSWORD_LEN: usize = 8;
const MAX_PASSWORD_LEN: usize = 2048;

/// Login / current-password check: length only (legacy passwords may lack digits).
fn validate_password_for_login(password: &str) -> Result<(), AuthError> {
    let len = password.len();
    if password.is_empty() || len > MAX_PASSWORD_LEN {
        return Err(AuthError::InvalidCredentials);
    }
    if len < MIN_PASSWORD_LEN {
        return Err(AuthError::WeakPassword);
    }
    Ok(())
}

/// New passwords (sign-up / reset / change): min length + letter + digit.
fn validate_new_password(password: &str) -> Result<(), AuthError> {
    validate_password_for_login(password)?;
    let has_letter = password.chars().any(|c| c.is_ascii_alphabetic());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    if !has_letter || !has_digit {
        return Err(AuthError::WeakPassword);
    }
    Ok(())
}

fn normalize_otp(token: &str) -> Result<String, AuthError> {
    let trimmed = token.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(AuthError::InvalidOtp);
    }
    Ok(trimmed.to_string())
}

/// Persist helper: refuses plaintext when keyring is unavailable.
pub fn persist_session_secret<S: CredentialPort>(
    store: &S,
    credential_id: &str,
    secret: &str,
    keyring_available: bool,
) -> Result<(), CredentialError> {
    if !keyring_available {
        return Err(CredentialError::Unavailable);
    }
    store.set(credential_id, secret)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::config::{DEFAULT_SUPABASE_PROJECT_URL, SupabaseConfig};
    use crate::account::credentials::MemoryAccountCredentialStore;
    use crate::account::http::mock::ScriptedAuthHttp;
    use crate::account::session::PersistedSession;
    use crate::error::CommandError;
    use std::sync::Arc;
    use std::thread;

    fn cfg() -> SupabaseConfig {
        SupabaseConfig::from_parts(
            DEFAULT_SUPABASE_PROJECT_URL,
            "sb_publishable_test_value_not_real",
        )
    }

    fn now() -> i64 {
        crate::account::lifecycle::now_unix()
    }

    fn seed_session(
        store: &MemoryAccountCredentialStore,
        access: &str,
        refresh: &str,
        expires_at: i64,
    ) {
        let persisted = PersistedSession {
            access_token: access.into(),
            refresh_token: refresh.into(),
            expires_at: Some(expires_at),
            user_id: "uid-1".into(),
            email: Some("a@example.com".into()),
        };
        store
            .set(
                ACCOUNT_SESSION_CREDENTIAL_ID,
                &serde_json::to_string(&persisted).unwrap(),
            )
            .unwrap();
    }

    fn refresh_body(access: &str, refresh: &str, expires_at: i64) -> Vec<u8> {
        format!(
            r#"{{"access_token":"{access}","refresh_token":"{refresh}","expires_at":{expires_at},"token_type":"bearer","user":{{"id":"uid-1","email":"a@example.com"}}}}"#
        )
        .into_bytes()
    }

    #[test]
    fn bootstrap_without_config_still_yields_signed_out_view() {
        let store = MemoryAccountCredentialStore::new();
        let http = ScriptedAuthHttp::new(Vec::<(String, u16, Vec<u8>)>::new());
        let engine = AuthTestEngine::new(SupabaseConfig::unconfigured(), store, http, true);
        let view = engine.account_view();
        assert!(!view.signed_in);
        assert!(!view.auth_configured);
        assert_eq!(view.session_status, SessionStatus::SignedOut);
    }

    #[test]
    fn restore_valid_keyring_session() {
        let store = MemoryAccountCredentialStore::new();
        seed_session(&store, "at-old", "rt-old", now() + 3600);
        let http = ScriptedAuthHttp::new(Vec::<(String, u16, Vec<u8>)>::new());
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine.restore();
        let view = engine.account_view();
        assert!(view.signed_in);
        assert_eq!(view.user_id.as_deref(), Some("uid-1"));
        assert_eq!(view.session_status, SessionStatus::Valid);
        assert_eq!(engine.http.calls(), 0);
    }

    #[test]
    fn expired_session_triggers_refresh_and_rotates_refresh_token() {
        let store = MemoryAccountCredentialStore::new();
        seed_session(&store, "at-old", "rt-old", now() - 10);
        let new_exp = now() + 3600;
        let http = ScriptedAuthHttp::new(vec![(
            "grant_type=refresh_token",
            200,
            refresh_body("at-new", "rt-new", new_exp),
        )]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine.restore();
        let view = engine.account_view();
        assert!(view.signed_in);
        assert_eq!(view.session_status, SessionStatus::Valid);
        let stored = engine
            .credentials
            .get(ACCOUNT_SESSION_CREDENTIAL_ID)
            .unwrap()
            .unwrap();
        assert!(stored.contains("rt-new"));
        assert!(!stored.contains("rt-old"));
        assert!(stored.contains("at-new"));
        assert_eq!(engine.http.calls(), 1);
    }

    #[test]
    fn concurrent_ensure_fresh_reuses_single_refresh() {
        let store = MemoryAccountCredentialStore::new();
        // Within skew → refresh on ensure_fresh
        seed_session(&store, "at-old", "rt-old", now() + 60);
        let new_exp = now() + 3600;
        let http = ScriptedAuthHttp::new(vec![(
            "grant_type=refresh_token",
            200,
            refresh_body("at-new", "rt-new", new_exp),
        )]);
        let engine = Arc::new(AuthTestEngine::new(cfg(), store, http, true));
        engine.restore();
        // First restore may already refresh once when expiring.
        let calls_after_restore = engine.http.calls();
        assert!(calls_after_restore <= 1);

        // Force expired-ish by seeding again mid-flight is hard; instead call ensure_fresh
        // twice while still needing refresh (after restore, if already refreshed, calls stay).
        let e1 = Arc::clone(&engine);
        let e2 = Arc::clone(&engine);
        let t1 = thread::spawn(move || e1.ensure_fresh());
        let t2 = thread::spawn(move || e2.ensure_fresh());
        let _ = t1.join().unwrap();
        let _ = t2.join().unwrap();
        // At most one refresh for the concurrent pair after restore (serialized gate).
        assert!(
            engine.http.calls() <= calls_after_restore + 1,
            "refresh must not be double-consumed; calls={}",
            engine.http.calls()
        );
        let stored = engine
            .credentials
            .get(ACCOUNT_SESSION_CREDENTIAL_ID)
            .unwrap()
            .unwrap();
        assert!(stored.contains("rt-new") || stored.contains("rt-old"));
    }

    #[test]
    fn network_error_does_not_delete_valid_credentials() {
        let store = MemoryAccountCredentialStore::new();
        seed_session(&store, "at-old", "rt-keep", now() - 5);
        let http = ScriptedAuthHttp::new(vec![("grant_type=refresh_token", 0, Vec::new())]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine.restore();
        assert!(engine.credentials.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
        let stored = engine
            .credentials
            .get(ACCOUNT_SESSION_CREDENTIAL_ID)
            .unwrap()
            .unwrap();
        assert!(stored.contains("rt-keep"));
        let view = engine.peek_view();
        assert!(!view.signed_in);
        assert_eq!(view.session_status, SessionStatus::NetworkError);
    }

    #[test]
    fn invalid_refresh_token_clears_session() {
        let store = MemoryAccountCredentialStore::new();
        seed_session(&store, "at-old", "rt-dead", now() - 5);
        let http = ScriptedAuthHttp::new(vec![(
            "grant_type=refresh_token",
            401,
            br#"{"error_code":"refresh_token_not_found","msg":"Invalid Refresh Token"}"#.to_vec(),
        )]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine.restore();
        assert!(!engine.credentials.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
        let view = engine.account_view();
        assert!(!view.signed_in);
        assert_eq!(view.session_status, SessionStatus::Invalid);
    }

    #[test]
    fn keyring_write_failure_on_refresh_does_not_report_persist_success() {
        let store = MemoryAccountCredentialStore::new();
        let new_exp = now() + 3600;
        let http = ScriptedAuthHttp::new(vec![(
            "grant_type=refresh_token",
            200,
            refresh_body("at-new", "rt-new", new_exp),
        )]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine.inject_session(
            OwnedSession {
                access_token: "at-old".into(),
                refresh_token: "rt-old".into(),
                expires_at_unix: Some(now() + 30),
                user_id: "uid-1".into(),
                email: Some("a@example.com".into()),
            },
            SessionStatus::Expiring,
        );
        engine.credentials.set_unavailable(true);
        let err = engine.ensure_fresh().unwrap_err();
        assert_eq!(err, AuthError::SessionPersistFailed);
        assert_eq!(engine.peek_view().session_status, SessionStatus::PersistFailed);
    }

    #[test]
    fn sign_out_keyring_delete_failure_reports_incomplete_local_clear() {
        let store = MemoryAccountCredentialStore::new();
        seed_session(&store, "at", "rt", now() + 3600);
        let http = ScriptedAuthHttp::new(Vec::<(String, u16, Vec<u8>)>::new());
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine.restore();
        assert!(engine.account_view().signed_in);
        engine.credentials.set_unavailable(true);
        let result = engine.sign_out().unwrap();
        assert!(!result.local_cleared);
        assert!(!result.account.signed_in);
        assert_eq!(result.account.session_status, SessionStatus::PersistFailed);
    }

    #[test]
    fn sign_out_delete_failure_writes_tombstone_so_restore_stays_signed_out() {
        let store = MemoryAccountCredentialStore::new();
        seed_session(&store, "at-live", "rt-live", now() + 3600);
        let http = ScriptedAuthHttp::new(Vec::<(String, u16, Vec<u8>)>::new());
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine.restore();
        assert!(engine.peek_view().signed_in);
        engine.credentials.set_delete_fails(true);
        let result = engine.sign_out().unwrap();
        assert!(result.local_cleared);
        assert!(!result.account.signed_in);
        let raw = engine
            .credentials
            .raw_get(ACCOUNT_SESSION_CREDENTIAL_ID)
            .expect("tombstone remains until restore");
        assert!(crate::account::credentials::is_session_tombstone(&raw));
        assert!(!raw.contains("rt-live"));

        // Simulate app restart: delete works again; tombstone is removed and not restored.
        engine.credentials.set_delete_fails(false);
        let http2 = ScriptedAuthHttp::new(Vec::<(String, u16, Vec<u8>)>::new());
        let engine2 = AuthTestEngine::new(cfg(), engine.credentials, http2, true);
        engine2.restore();
        assert!(!engine2.peek_view().signed_in);
        assert!(!engine2.credentials.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
    }

    #[test]
    fn persist_failed_retries_keyring_write_on_account_view() {
        let store = MemoryAccountCredentialStore::new();
        let new_exp = now() + 3600;
        let http = ScriptedAuthHttp::new(vec![(
            "grant_type=refresh_token",
            200,
            refresh_body("at-new", "rt-new", new_exp),
        )]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine.inject_session(
            OwnedSession {
                access_token: "at-old".into(),
                refresh_token: "rt-old".into(),
                expires_at_unix: Some(now() + 30),
                user_id: "uid-1".into(),
                email: Some("a@example.com".into()),
            },
            SessionStatus::Expiring,
        );
        engine.credentials.set_unavailable(true);
        let err = engine.ensure_fresh().unwrap_err();
        assert_eq!(err, AuthError::SessionPersistFailed);
        assert_eq!(engine.peek_view().session_status, SessionStatus::PersistFailed);

        engine.credentials.set_unavailable(false);
        let view = engine.account_view();
        assert!(view.signed_in);
        assert_eq!(view.session_status, SessionStatus::Valid);
        let stored = engine
            .credentials
            .get(ACCOUNT_SESSION_CREDENTIAL_ID)
            .unwrap()
            .unwrap();
        assert!(stored.contains("rt-new"));
        assert!(!stored.contains("rt-old"));
    }

    #[test]
    fn account_view_never_exposes_tokens() {
        let store = MemoryAccountCredentialStore::new();
        seed_session(&store, "at-secret", "rt-secret", now() + 3600);
        let http = ScriptedAuthHttp::new(Vec::<(String, u16, Vec<u8>)>::new());
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine.restore();
        let view = engine.account_view();
        let json = serde_json::to_value(&view).unwrap();
        let obj = json.as_object().unwrap();
        assert!(!obj.contains_key("access_token"));
        assert!(!obj.contains_key("refresh_token"));
        assert!(!serde_json::to_string(&view).unwrap().contains("at-secret"));
    }

    #[test]
    fn signup_empty_session_is_pending_not_signed_in() {
        let store = MemoryAccountCredentialStore::new();
        let http = ScriptedAuthHttp::new(vec![(
            "/signup",
            200,
            br#"{"id":"user-1","email":"a@example.com","email_confirmed_at":null}"#.to_vec(),
        )]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        let result = engine
            .sign_up("a@example.com".into(), "good-pass1".into())
            .unwrap();
        assert!(result.pending_email_verification);
        assert!(!result.account.signed_in);
        assert!(!engine.credentials.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
    }

    #[test]
    fn sign_in_persists_session_to_memory_store() {
        let store = MemoryAccountCredentialStore::new();
        let body = refresh_body("at-secret", "rt-secret", now() + 3600);
        let http = ScriptedAuthHttp::new(vec![("/token?grant_type=password", 200, body)]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        let view = engine
            .sign_in("a@example.com".into(), "good-pass1".into())
            .unwrap();
        assert!(view.signed_in);
        assert!(engine.credentials.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
    }

    #[test]
    fn keyring_unavailable_rejects_persisted_sign_in() {
        let store = MemoryAccountCredentialStore::new();
        let body = refresh_body("at", "rt", now() + 3600);
        let http = ScriptedAuthHttp::new(vec![("/token?grant_type=password", 200, body)]);
        let engine = AuthTestEngine::new(cfg(), store, http, false);
        let err = engine
            .sign_in("a@example.com".into(), "good-pass1".into())
            .unwrap_err();
        assert_eq!(err, AuthError::KeyringUnavailable);
        assert!(!engine.account_view().signed_in);
    }

    #[test]
    fn sign_out_clears_local_even_when_remote_fails() {
        let store = MemoryAccountCredentialStore::new();
        let login_body = refresh_body("at-secret", "rt-secret", now() + 3600);
        let http = ScriptedAuthHttp::new(vec![
            ("/token?grant_type=password", 200, login_body),
            ("/logout", 500, br#"{"msg":"boom"}"#.to_vec()),
        ]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine
            .sign_in("a@example.com".into(), "good-pass1".into())
            .unwrap();
        let result = engine.sign_out().unwrap();
        assert_eq!(result.remote_ok, Some(false));
        assert!(result.local_cleared);
        assert!(!result.account.signed_in);
        assert!(!engine.credentials.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
    }

    #[test]
    fn http_error_mapping_does_not_leak_secrets_in_command_error() {
        let body = br#"{"error_code":"invalid_credentials","msg":"bad","access_token":"tok","password":"pw"}"#;
        let err = crate::account::error::map_auth_error_payload(400, body);
        let cmd = CommandError::from(err);
        assert!(!cmd.message.contains("tok"));
        assert!(!cmd.message.contains("pw"));
        assert_eq!(cmd.code, "AUTH_INVALID_CREDENTIALS");
    }

    #[test]
    fn persist_refuses_when_keyring_unavailable() {
        let store = MemoryAccountCredentialStore::new();
        let err = persist_session_secret(&store, ACCOUNT_SESSION_CREDENTIAL_ID, "blob", false)
            .unwrap_err();
        assert_eq!(err, CredentialError::Unavailable);
        assert!(!store.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
    }

    #[test]
    fn request_password_reset_calls_recover() {
        let store = MemoryAccountCredentialStore::new();
        let http = ScriptedAuthHttp::new(vec![("/recover", 200, br#"{}"#.to_vec())]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        let result = engine
            .request_password_reset("a@example.com".into())
            .unwrap();
        assert!(result.sent);
        assert_eq!(engine.http.calls(), 1);
    }

    #[test]
    fn reset_password_with_otp_verifies_updates_and_persists() {
        let store = MemoryAccountCredentialStore::new();
        let new_exp = now() + 3600;
        let verify_body = refresh_body("at-rec", "rt-rec", new_exp);
        let http = ScriptedAuthHttp::new(vec![
            ("/verify", 200, verify_body),
            ("/user", 200, br#"{"id":"uid-1"}"#.to_vec()),
        ]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        let view = engine
            .reset_password_with_otp(
                "a@example.com".into(),
                "123456".into(),
                "new-pass99".into(),
            )
            .unwrap();
        assert!(view.signed_in);
        assert!(engine.credentials.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
        let methods = engine.http.last_methods.lock().unwrap();
        assert_eq!(methods.as_slice(), ["POST", "PUT"]);
        let bodies = engine.http.last_bodies.lock().unwrap();
        assert_eq!(bodies[0]["type"], "recovery");
        assert_eq!(bodies[0]["token"], "123456");
        assert_eq!(bodies[1]["password"], "new-pass99");
        let json = serde_json::to_string(&view).unwrap();
        assert!(!json.contains("at-rec"));
        assert!(!json.contains("rt-rec"));
    }

    #[test]
    fn reset_password_rejects_invalid_otp() {
        let store = MemoryAccountCredentialStore::new();
        let http = ScriptedAuthHttp::new(vec![(
            "/verify",
            401,
            br#"{"error_code":"otp_expired","msg":"Email OTP has expired"}"#.to_vec(),
        )]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        let err = engine
            .reset_password_with_otp(
                "a@example.com".into(),
                "000000".into(),
                "new-pass99".into(),
            )
            .unwrap_err();
        assert_eq!(err, AuthError::InvalidOtp);
        assert!(!engine.credentials.contains(ACCOUNT_SESSION_CREDENTIAL_ID));
    }

    #[test]
    fn change_password_reauths_and_updates() {
        let store = MemoryAccountCredentialStore::new();
        seed_session(&store, "at-old", "rt-old", now() + 3600);
        let new_exp = now() + 3600;
        let login_body = refresh_body("at-reauth", "rt-reauth", new_exp);
        let http = ScriptedAuthHttp::new(vec![
            ("/token?grant_type=password", 200, login_body),
            ("/user", 200, br#"{"id":"uid-1"}"#.to_vec()),
        ]);
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        engine.restore();
        assert!(engine.peek_view().signed_in);
        let view = engine
            .change_password("good-pass1".into(), "better-pass2".into())
            .unwrap();
        assert!(view.signed_in);
        let methods = engine.http.last_methods.lock().unwrap();
        assert_eq!(methods.as_slice(), ["POST", "PUT"]);
        let bodies = engine.http.last_bodies.lock().unwrap();
        assert_eq!(bodies[1]["password"], "better-pass2");
        let stored = engine
            .credentials
            .get(ACCOUNT_SESSION_CREDENTIAL_ID)
            .unwrap()
            .unwrap();
        assert!(stored.contains("rt-reauth"));
        assert!(!serde_json::to_string(&view).unwrap().contains("at-reauth"));
    }

    #[test]
    fn short_password_is_rejected_as_weak() {
        let store = MemoryAccountCredentialStore::new();
        let http = ScriptedAuthHttp::new(Vec::<(String, u16, Vec<u8>)>::new());
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        let err = engine
            .sign_in("a@example.com".into(), "short".into())
            .unwrap_err();
        assert_eq!(err, AuthError::WeakPassword);
        assert_eq!(engine.http.calls(), 0);
    }

    #[test]
    fn new_password_requires_letter_and_digit() {
        let store = MemoryAccountCredentialStore::new();
        let http = ScriptedAuthHttp::new(Vec::<(String, u16, Vec<u8>)>::new());
        let engine = AuthTestEngine::new(cfg(), store, http, true);
        let letters_only = engine
            .sign_up("a@example.com".into(), "abcdefgh".into())
            .unwrap_err();
        assert_eq!(letters_only, AuthError::WeakPassword);
        let digits_only = engine
            .sign_up("a@example.com".into(), "12345678".into())
            .unwrap_err();
        assert_eq!(digits_only, AuthError::WeakPassword);
        assert_eq!(engine.http.calls(), 0);
    }
}
