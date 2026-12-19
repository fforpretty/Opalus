//! Stable account-auth error codes for Tauri. Messages never include tokens or passwords.

use crate::error::CommandError;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AuthError {
    #[error("account authentication is not configured")]
    NotConfigured,
    #[error("invalid email or password")]
    InvalidCredentials,
    #[error("email address has not been confirmed")]
    EmailNotConfirmed,
    #[error("email address is already registered")]
    EmailAlreadyRegistered,
    #[error("too many authentication requests; try again later")]
    RateLimited,
    #[error("authentication network request failed")]
    NetworkError,
    #[error("authentication service returned an error")]
    ServerError,
    #[error("system credential store is unavailable for account sessions")]
    KeyringUnavailable,
    #[error("failed to persist account session")]
    SessionPersistFailed,
    #[error("account session is invalid or revoked")]
    SessionInvalid,
    #[error("password does not meet strength requirements")]
    WeakPassword,
    #[error("invalid or expired verification code")]
    InvalidOtp,
    #[error("authentication response was invalid")]
    ProtocolError,
}

impl AuthError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotConfigured => "AUTH_NOT_CONFIGURED",
            Self::InvalidCredentials => "AUTH_INVALID_CREDENTIALS",
            Self::EmailNotConfirmed => "AUTH_EMAIL_NOT_CONFIRMED",
            Self::EmailAlreadyRegistered => "AUTH_EMAIL_ALREADY_REGISTERED",
            Self::RateLimited => "AUTH_RATE_LIMITED",
            Self::NetworkError => "AUTH_NETWORK_ERROR",
            Self::ServerError => "AUTH_SERVER_ERROR",
            Self::KeyringUnavailable => "AUTH_KEYRING_UNAVAILABLE",
            Self::SessionPersistFailed => "AUTH_SESSION_PERSIST_FAILED",
            Self::SessionInvalid => "AUTH_SESSION_INVALID",
            Self::WeakPassword => "AUTH_WEAK_PASSWORD",
            Self::InvalidOtp => "AUTH_INVALID_OTP",
            Self::ProtocolError => "AUTH_SERVER_ERROR",
        }
    }
}

impl From<AuthError> for CommandError {
    fn from(error: AuthError) -> Self {
        Self {
            code: error.code().to_string(),
            message: error.to_string(),
        }
    }
}

/// Map GoTrue / Supabase Auth error payloads without forwarding raw bodies.
pub fn map_auth_error_payload(status: u16, body: &[u8]) -> AuthError {
    if status == 429 {
        return AuthError::RateLimited;
    }

    let value: serde_json::Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => {
            return if (500..600).contains(&status) {
                AuthError::ServerError
            } else if status == 0 {
                AuthError::NetworkError
            } else {
                AuthError::ServerError
            };
        }
    };

    let error_code = value
        .get("error_code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let error = value
        .get("error")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let msg = value
        .get("msg")
        .or_else(|| value.get("message"))
        .or_else(|| value.get("error_description"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let blob = format!("{error_code} {error} {msg}");

    if blob.contains("over_email_send_rate_limit")
        || blob.contains("over_request_rate_limit")
        || blob.contains("rate limit")
    {
        return AuthError::RateLimited;
    }
    if error_code == "email_not_confirmed"
        || blob.contains("email not confirmed")
        || blob.contains("email_not_confirmed")
    {
        return AuthError::EmailNotConfirmed;
    }
    if error_code == "user_already_exists"
        || error_code == "email_exists"
        || blob.contains("user already registered")
        || blob.contains("already been registered")
        || blob.contains("email address is already registered")
    {
        return AuthError::EmailAlreadyRegistered;
    }
    if error_code == "refresh_token_not_found"
        || error_code == "session_not_found"
        || error_code == "invalid_grant"
        || blob.contains("invalid refresh token")
        || blob.contains("refresh token not found")
        || blob.contains("already used")
    {
        return AuthError::SessionInvalid;
    }
    if error_code == "weak_password"
        || blob.contains("weak_password")
        || (blob.contains("password") && blob.contains("weak"))
        || blob.contains("password should be")
        || blob.contains("password is too short")
    {
        return AuthError::WeakPassword;
    }
    if error_code == "otp_expired"
        || error_code == "otp_disabled"
        || error_code == "invalid_otp"
        || blob.contains("otp_expired")
        || blob.contains("invalid otp")
        || blob.contains("token has expired")
        || blob.contains("invalid token")
        || blob.contains("email otp")
    {
        return AuthError::InvalidOtp;
    }
    if error_code == "invalid_credentials"
        || blob.contains("invalid login credentials")
        || blob.contains("invalid email or password")
    {
        return AuthError::InvalidCredentials;
    }
    if status == 422 {
        // Unprocessable — often password policy; prefer WeakPassword over generic.
        return AuthError::WeakPassword;
    }
    if (500..600).contains(&status) {
        return AuthError::ServerError;
    }
    if status == 401 || status == 403 {
        return AuthError::InvalidCredentials;
    }
    AuthError::ServerError
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_are_stable() {
        assert_eq!(AuthError::NotConfigured.code(), "AUTH_NOT_CONFIGURED");
        assert_eq!(
            AuthError::InvalidCredentials.code(),
            "AUTH_INVALID_CREDENTIALS"
        );
        assert_eq!(
            AuthError::EmailNotConfirmed.code(),
            "AUTH_EMAIL_NOT_CONFIRMED"
        );
        assert_eq!(
            AuthError::EmailAlreadyRegistered.code(),
            "AUTH_EMAIL_ALREADY_REGISTERED"
        );
        assert_eq!(AuthError::RateLimited.code(), "AUTH_RATE_LIMITED");
        assert_eq!(AuthError::NetworkError.code(), "AUTH_NETWORK_ERROR");
        assert_eq!(AuthError::ServerError.code(), "AUTH_SERVER_ERROR");
        assert_eq!(
            AuthError::KeyringUnavailable.code(),
            "AUTH_KEYRING_UNAVAILABLE"
        );
        assert_eq!(
            AuthError::SessionPersistFailed.code(),
            "AUTH_SESSION_PERSIST_FAILED"
        );
        assert_eq!(AuthError::SessionInvalid.code(), "AUTH_SESSION_INVALID");
        assert_eq!(AuthError::WeakPassword.code(), "AUTH_WEAK_PASSWORD");
        assert_eq!(AuthError::InvalidOtp.code(), "AUTH_INVALID_OTP");
    }

    #[test]
    fn maps_weak_password_and_invalid_otp() {
        let weak = map_auth_error_payload(
            422,
            br#"{"error_code":"weak_password","msg":"Password is too weak"}"#,
        );
        assert_eq!(weak, AuthError::WeakPassword);
        let otp = map_auth_error_payload(
            401,
            br#"{"error_code":"otp_expired","msg":"Email OTP has expired"}"#,
        );
        assert_eq!(otp, AuthError::InvalidOtp);
    }

    #[test]
    fn mapped_errors_do_not_embed_raw_body() {
        let body = br#"{"error_code":"invalid_credentials","msg":"Invalid login credentials","access_token":"leak-token","password":"secret-pass"}"#;
        let err = map_auth_error_payload(400, body);
        assert_eq!(err, AuthError::InvalidCredentials);
        let cmd = CommandError::from(err);
        assert_eq!(cmd.code, "AUTH_INVALID_CREDENTIALS");
        assert!(!cmd.message.contains("leak-token"));
        assert!(!cmd.message.contains("secret-pass"));
        assert!(!cmd.message.contains("access_token"));
    }
}
