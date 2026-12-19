//! Frontend-facing account snapshot. Tokens never appear here.

use serde::Serialize;

use super::config::SupabaseConfig;
use super::lifecycle::SessionStatus;
use super::service::AccountAuthSnapshot;

/// Desensitized account state for Tauri → React.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AccountView {
    pub signed_in: bool,
    pub email: Option<String>,
    pub user_id: Option<String>,
    /// ISO-8601 expiry of the access token when known; never a raw token.
    pub expires_at: Option<String>,
    pub auth_configured: bool,
    /// False when the OS credential store cannot be used for persistence.
    pub keyring_available: bool,
    /// Lifecycle status (snake_case string). Never a token.
    pub session_status: SessionStatus,
}

impl AccountView {
    pub fn signed_out(config: &SupabaseConfig, keyring_available: bool) -> Self {
        Self {
            signed_in: false,
            email: None,
            user_id: None,
            expires_at: None,
            auth_configured: config.is_configured(),
            keyring_available,
            session_status: if keyring_available {
                SessionStatus::SignedOut
            } else {
                SessionStatus::KeyringUnavailable
            },
        }
    }

    pub fn from_snapshot(snapshot: &AccountAuthSnapshot, config: &SupabaseConfig) -> Self {
        Self {
            signed_in: snapshot.signed_in,
            email: snapshot.email.clone(),
            user_id: snapshot.user_id.clone(),
            expires_at: snapshot.expires_at.clone(),
            auth_configured: config.is_configured(),
            keyring_available: snapshot.keyring_available,
            session_status: snapshot.session_status,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::config::SupabaseConfig;

    #[test]
    fn serialized_view_has_no_token_fields() {
        let cfg = SupabaseConfig::unconfigured();
        let view = AccountView::signed_out(&cfg, true);
        let json = serde_json::to_value(&view).expect("serialize");
        let obj = json.as_object().expect("object");
        for forbidden in [
            "access_token",
            "refresh_token",
            "token",
            "publishable_key",
            "secret",
        ] {
            assert!(
                !obj.contains_key(forbidden),
                "AccountView must not expose {forbidden}"
            );
        }
        // session_status is allowed; raw "session" blob is not.
        assert!(obj.contains_key("session_status"));
        assert_eq!(obj.get("signed_in"), Some(&serde_json::json!(false)));
        assert_eq!(obj.get("auth_configured"), Some(&serde_json::json!(false)));
        assert_eq!(
            obj.get("session_status"),
            Some(&serde_json::json!("signed_out"))
        );
    }
}
