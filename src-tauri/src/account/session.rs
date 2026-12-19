//! Rust-owned auth session. Tokens never cross into AccountView / Tauri DTOs.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::error::AuthError;

/// In-memory session held only by AccountAuthService.
#[derive(Clone)]
pub struct OwnedSession {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at_unix: Option<i64>,
    pub user_id: String,
    pub email: Option<String>,
}

impl fmt::Debug for OwnedSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnedSession")
            .field("access_token", &"[redacted]")
            .field("refresh_token", &"[redacted]")
            .field("expires_at_unix", &self.expires_at_unix)
            .field("user_id", &self.user_id)
            .field("email", &self.email)
            .finish()
    }
}

/// Shape persisted in OS keyring (`com.opalus.app.account`).
#[derive(Clone, Serialize, Deserialize)]
pub struct PersistedSession {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: Option<i64>,
    pub user_id: String,
    pub email: Option<String>,
}

impl fmt::Debug for PersistedSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PersistedSession")
            .field("access_token", &"[redacted]")
            .field("refresh_token", &"[redacted]")
            .field("expires_at", &self.expires_at)
            .field("user_id", &self.user_id)
            .field("email", &self.email)
            .finish()
    }
}

impl OwnedSession {
    pub fn to_persisted(&self) -> PersistedSession {
        PersistedSession {
            access_token: self.access_token.clone(),
            refresh_token: self.refresh_token.clone(),
            expires_at: self.expires_at_unix,
            user_id: self.user_id.clone(),
            email: self.email.clone(),
        }
    }

    pub fn expires_at_iso(&self) -> Option<String> {
        self.expires_at_unix.map(|ts| {
            // RFC3339-ish UTC without pulling chrono; sufficient for AccountView.
            format_unix_utc(ts)
        })
    }

    pub fn to_keyring_json(&self) -> Result<String, AuthError> {
        serde_json::to_string(&self.to_persisted()).map_err(|_| AuthError::SessionPersistFailed)
    }
}

impl PersistedSession {
    pub fn into_owned(self) -> OwnedSession {
        OwnedSession {
            access_token: self.access_token,
            refresh_token: self.refresh_token,
            expires_at_unix: self.expires_at,
            user_id: self.user_id,
            email: self.email,
        }
    }
}

/// Parse GoTrue AccessTokenResponseSchema (or signup with tokens).
pub fn parse_token_session(value: &Value) -> Result<OwnedSession, AuthError> {
    let access_token = non_empty_str(value, "access_token")?;
    let refresh_token = non_empty_str(value, "refresh_token")?;
    let user = value.get("user").ok_or(AuthError::ProtocolError)?;
    let user_id = non_empty_str(user, "id")?;
    let email = user
        .get("email")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let expires_at_unix = value
        .get("expires_at")
        .and_then(|v| v.as_i64())
        .or_else(|| {
            let expires_in = value.get("expires_in").and_then(|v| v.as_i64())?;
            Some(now_unix().saturating_add(expires_in))
        });

    Ok(OwnedSession {
        access_token,
        refresh_token,
        expires_at_unix,
        user_id,
        email,
    })
}

/// Signup with confirm-email: AccessTokenResponse with empty tokens, or bare UserSchema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingVerification {
    pub email: Option<String>,
    pub user_id: Option<String>,
}

pub fn parse_signup_success(value: &Value) -> Result<SignupParse, AuthError> {
    let access = value
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let refresh = value
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if access.is_some() && refresh.is_some() {
        return Ok(SignupParse::Session(parse_token_session(value)?));
    }

    // Bare UserSchema (confirm email enabled) — top-level id.
    if let Some(id) = value
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if value.get("access_token").is_none()
            || access.is_none()
        {
            let email = value
                .get("email")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            return Ok(SignupParse::Pending(PendingVerification {
                email,
                user_id: Some(id.to_string()),
            }));
        }
    }

    // AccessTokenResponse with null/empty tokens + user object.
    if let Some(user) = value.get("user") {
        if let Some(id) = user
            .get("id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let email = user
                .get("email")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            return Ok(SignupParse::Pending(PendingVerification {
                email,
                user_id: Some(id.to_string()),
            }));
        }
    }

    Err(AuthError::ProtocolError)
}

#[derive(Debug)]
pub enum SignupParse {
    Session(OwnedSession),
    Pending(PendingVerification),
}

fn non_empty_str(value: &Value, key: &str) -> Result<String, AuthError> {
    value
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or(AuthError::ProtocolError)
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn format_unix_utc(ts: i64) -> String {
    // Minimal UTC formatter (YYYY-MM-DDTHH:MM:SSZ) without chrono dependency.
    let secs = ts.max(0) as u64;
    let days = secs / 86400;
    let rem = secs % 86400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    let (year, month, day) = civil_from_days(days as i64);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
}

/// Howard Hinnant civil_from_days (proleptic Gregorian).
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signup_null_session_is_pending_not_signed_in() {
        let value = json!({
            "id": "user-1",
            "email": "a@example.com",
            "email_confirmed_at": null
        });
        match parse_signup_success(&value).unwrap() {
            SignupParse::Pending(p) => {
                assert_eq!(p.user_id.as_deref(), Some("user-1"));
                assert_eq!(p.email.as_deref(), Some("a@example.com"));
            }
            SignupParse::Session(_) => panic!("must not forge a session"),
        }
    }

    #[test]
    fn signup_empty_tokens_with_user_is_pending() {
        let value = json!({
            "access_token": "",
            "refresh_token": "",
            "user": { "id": "u2", "email": "b@example.com" }
        });
        assert!(matches!(
            parse_signup_success(&value).unwrap(),
            SignupParse::Pending(_)
        ));
    }

    #[test]
    fn token_response_parses_session() {
        let value = json!({
            "access_token": "at-1",
            "refresh_token": "rt-1",
            "expires_in": 3600,
            "expires_at": 1_700_000_000,
            "token_type": "bearer",
            "user": { "id": "u3", "email": "c@example.com" }
        });
        let session = parse_token_session(&value).unwrap();
        assert_eq!(session.access_token, "at-1");
        assert_eq!(session.refresh_token, "rt-1");
        assert_eq!(session.user_id, "u3");
        let json = session.to_keyring_json().unwrap();
        assert!(json.contains("at-1"));
        // AccountView path must not use this string; persistence only.
    }

    #[test]
    fn debug_output_redacts_tokens() {
        let session = OwnedSession {
            access_token: "at-secret-value".into(),
            refresh_token: "rt-secret-value".into(),
            expires_at_unix: Some(1),
            user_id: "u".into(),
            email: Some("a@example.com".into()),
        };
        let rendered = format!("{session:?}");
        assert!(rendered.contains("[redacted]"));
        assert!(!rendered.contains("at-secret-value"));
        assert!(!rendered.contains("rt-secret-value"));
    }
}
