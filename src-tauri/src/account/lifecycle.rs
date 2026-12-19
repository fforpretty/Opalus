//! Session expiry / restore helpers (no network, no tokens in logs).

use super::error::AuthError;
use super::session::{OwnedSession, PersistedSession};

/// Refresh when remaining access-token lifetime is at or below this many seconds.
pub const REFRESH_SKEW_SECS: i64 = 120;

/// Desensitized session lifecycle state for AccountView.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    /// No usable in-memory session.
    SignedOut,
    /// Access token usable and outside refresh skew.
    Valid,
    /// Access token still usable but within refresh skew (refresh recommended).
    Expiring,
    /// A refresh is in progress (brief; may rarely be observed).
    Refreshing,
    /// Refresh / restore blocked by network; credentials may still be in keyring.
    NetworkError,
    /// Refresh token rejected or session revoked; local session cleared.
    Invalid,
    /// OS keyring cannot be used.
    KeyringUnavailable,
    /// Session changed in memory but keyring write failed.
    PersistFailed,
}

impl SessionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignedOut => "signed_out",
            Self::Valid => "valid",
            Self::Expiring => "expiring",
            Self::Refreshing => "refreshing",
            Self::NetworkError => "network_error",
            Self::Invalid => "invalid",
            Self::KeyringUnavailable => "keyring_unavailable",
            Self::PersistFailed => "persist_failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessFreshness {
    /// expires_at - now > skew
    Fresh,
    /// 0 < expires_at - now <= skew
    Expiring,
    /// expires_at <= now (or missing expiry treated carefully)
    Expired,
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn access_freshness(session: &OwnedSession, now: i64, skew_secs: i64) -> AccessFreshness {
    match session.expires_at_unix {
        Some(exp) if exp > now.saturating_add(skew_secs) => AccessFreshness::Fresh,
        Some(exp) if exp > now => AccessFreshness::Expiring,
        Some(_) => AccessFreshness::Expired,
        // Unknown expiry: treat as expiring so we refresh before relying on it.
        None => AccessFreshness::Expiring,
    }
}

pub fn status_for_freshness(freshness: AccessFreshness) -> SessionStatus {
    match freshness {
        AccessFreshness::Fresh => SessionStatus::Valid,
        AccessFreshness::Expiring => SessionStatus::Expiring,
        AccessFreshness::Expired => SessionStatus::Invalid,
    }
}

/// Parse and validate keyring JSON. Corrupt / incomplete → Err.
pub fn parse_persisted_session_json(raw: &str) -> Result<OwnedSession, AuthError> {
    let persisted: PersistedSession =
        serde_json::from_str(raw).map_err(|_| AuthError::ProtocolError)?;
    if persisted.access_token.trim().is_empty()
        || persisted.refresh_token.trim().is_empty()
        || persisted.user_id.trim().is_empty()
    {
        return Err(AuthError::ProtocolError);
    }
    Ok(persisted.into_owned())
}

/// Whether an AuthError means the refresh token / session is definitely dead.
pub fn is_refresh_rejected(error: &AuthError) -> bool {
    matches!(
        error,
        AuthError::InvalidCredentials | AuthError::SessionInvalid | AuthError::EmailNotConfirmed
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freshness_respects_skew() {
        let session = OwnedSession {
            access_token: "a".into(),
            refresh_token: "r".into(),
            expires_at_unix: Some(1_000_200),
            user_id: "u".into(),
            email: None,
        };
        assert_eq!(
            access_freshness(&session, 1_000_000, 120),
            AccessFreshness::Fresh
        );
        assert_eq!(
            access_freshness(&session, 1_000_100, 120),
            AccessFreshness::Expiring
        );
        assert_eq!(
            access_freshness(&session, 1_000_200, 120),
            AccessFreshness::Expired
        );
    }

    #[test]
    fn rejects_corrupt_persisted_json() {
        assert!(parse_persisted_session_json("{not-json").is_err());
        assert!(parse_persisted_session_json(
            r#"{"access_token":"","refresh_token":"r","user_id":"u"}"#
        )
        .is_err());
    }
}
