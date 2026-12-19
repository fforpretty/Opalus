//! Supabase Auth HTTP (ureq). Shared request path; bodies never logged.

use std::io::Read;
use std::time::Duration;

use serde_json::{json, Value};

use super::config::SupabaseConfig;
use super::error::{map_auth_error_payload, AuthError};
use super::session::{parse_signup_success, parse_token_session, OwnedSession, SignupParse};

const MAX_BODY_BYTES: usize = 256 * 1024;
const DEFAULT_TIMEOUT_SECS: u64 = 30;

#[derive(Debug)]
pub struct RawAuthResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Transport port so unit tests can script Auth API responses without network.
pub trait AuthHttpPort: Send + Sync {
    fn post_json(
        &self,
        url: &str,
        apikey: &str,
        bearer: Option<&str>,
        body: &Value,
    ) -> Result<RawAuthResponse, AuthError>;

    fn put_json(
        &self,
        url: &str,
        apikey: &str,
        bearer: Option<&str>,
        body: &Value,
    ) -> Result<RawAuthResponse, AuthError>;
}

#[derive(Debug, Default)]
pub struct UreqAuthClient {
    timeout: Duration,
}

impl UreqAuthClient {
    pub fn new() -> Self {
        Self {
            timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECS),
        }
    }

    fn send_json(
        &self,
        method: &str,
        url: &str,
        apikey: &str,
        bearer: Option<&str>,
        body: &Value,
    ) -> Result<RawAuthResponse, AuthError> {
        let body_bytes = serde_json::to_vec(body).map_err(|_| AuthError::ProtocolError)?;

        let agent = ureq::AgentBuilder::new()
            .timeout(self.timeout)
            .timeout_connect(self.timeout)
            .redirects(0)
            .build();

        let mut request = match method {
            "PUT" => agent.put(url),
            _ => agent.post(url),
        };
        request = request
            .set("apikey", apikey)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json");

        if let Some(token) = bearer {
            request = request.set("Authorization", &format!("Bearer {token}"));
        } else {
            // GoTrue accepts publishable key as Bearer for anonymous auth routes.
            request = request.set("Authorization", &format!("Bearer {apikey}"));
        }

        let response = match request.send_bytes(&body_bytes) {
            Ok(response) => response,
            Err(ureq::Error::Status(status, response)) => {
                let body = read_body_capped(response)?;
                return Ok(RawAuthResponse { status, body });
            }
            Err(ureq::Error::Transport(_)) => {
                // Never forward transport Display (may include URL fragments).
                return Err(AuthError::NetworkError);
            }
        };

        let status = response.status();
        let body = read_body_capped(response)?;
        Ok(RawAuthResponse { status, body })
    }
}

impl AuthHttpPort for UreqAuthClient {
    fn post_json(
        &self,
        url: &str,
        apikey: &str,
        bearer: Option<&str>,
        body: &Value,
    ) -> Result<RawAuthResponse, AuthError> {
        self.send_json("POST", url, apikey, bearer, body)
    }

    fn put_json(
        &self,
        url: &str,
        apikey: &str,
        bearer: Option<&str>,
        body: &Value,
    ) -> Result<RawAuthResponse, AuthError> {
        self.send_json("PUT", url, apikey, bearer, body)
    }
}

fn read_body_capped(response: ureq::Response) -> Result<Vec<u8>, AuthError> {
    if let Some(content_length) = response.header("Content-Length") {
        if let Ok(len) = content_length.parse::<usize>() {
            if len > MAX_BODY_BYTES {
                return Err(AuthError::ServerError);
            }
        }
    }
    let mut reader = response.into_reader().take((MAX_BODY_BYTES as u64) + 1);
    let mut buf = Vec::new();
    reader
        .read_to_end(&mut buf)
        .map_err(|_| AuthError::NetworkError)?;
    if buf.len() > MAX_BODY_BYTES {
        return Err(AuthError::ServerError);
    }
    Ok(buf)
}

fn auth_url(config: &SupabaseConfig, path_and_query: &str) -> Result<String, AuthError> {
    let base = config.project_url().trim_end_matches('/');
    if base.is_empty() {
        return Err(AuthError::NotConfigured);
    }
    let path = if path_and_query.starts_with('/') {
        path_and_query.to_string()
    } else {
        format!("/{path_and_query}")
    };
    Ok(format!("{base}/auth/v1{path}"))
}

fn require_configured(config: &SupabaseConfig) -> Result<(), AuthError> {
    if config.is_configured() {
        Ok(())
    } else {
        Err(AuthError::NotConfigured)
    }
}

fn parse_json_body(body: &[u8]) -> Result<Value, AuthError> {
    if body.is_empty() {
        return Ok(Value::Object(serde_json::Map::new()));
    }
    serde_json::from_slice(body).map_err(|_| AuthError::ProtocolError)
}

fn ensure_success(status: u16, body: &[u8]) -> Result<(), AuthError> {
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(map_auth_error_payload(status, body))
    }
}

/// POST /auth/v1/signup
pub fn signup(
    http: &impl AuthHttpPort,
    config: &SupabaseConfig,
    email: &str,
    password: &str,
) -> Result<SignupParse, AuthError> {
    require_configured(config)?;
    let url = auth_url(config, "/signup")?;
    let body = json!({ "email": email, "password": password });
    let raw = http.post_json(&url, config.publishable_key(), None, &body)?;
    ensure_success(raw.status, &raw.body)?;
    let value = parse_json_body(&raw.body)?;
    parse_signup_success(&value)
}

/// POST /auth/v1/token?grant_type=password
pub fn sign_in_password(
    http: &impl AuthHttpPort,
    config: &SupabaseConfig,
    email: &str,
    password: &str,
) -> Result<OwnedSession, AuthError> {
    require_configured(config)?;
    let url = auth_url(config, "/token?grant_type=password")?;
    let body = json!({ "email": email, "password": password });
    let raw = http.post_json(&url, config.publishable_key(), None, &body)?;
    ensure_success(raw.status, &raw.body)?;
    let value = parse_json_body(&raw.body)?;
    parse_token_session(&value)
}

/// POST /auth/v1/token?grant_type=refresh_token
pub fn refresh_session(
    http: &impl AuthHttpPort,
    config: &SupabaseConfig,
    refresh_token: &str,
) -> Result<OwnedSession, AuthError> {
    require_configured(config)?;
    if refresh_token.trim().is_empty() {
        return Err(AuthError::SessionInvalid);
    }
    let url = auth_url(config, "/token?grant_type=refresh_token")?;
    let body = json!({ "refresh_token": refresh_token });
    let raw = http.post_json(&url, config.publishable_key(), None, &body)?;
    ensure_success(raw.status, &raw.body)?;
    let value = parse_json_body(&raw.body)?;
    parse_token_session(&value)
}

/// POST /auth/v1/resend  { type: signup, email }
pub fn resend_signup(
    http: &impl AuthHttpPort,
    config: &SupabaseConfig,
    email: &str,
) -> Result<(), AuthError> {
    require_configured(config)?;
    let url = auth_url(config, "/resend")?;
    let body = json!({ "type": "signup", "email": email });
    let raw = http.post_json(&url, config.publishable_key(), None, &body)?;
    ensure_success(raw.status, &raw.body)?;
    Ok(())
}

/// POST /auth/v1/recover — request password-reset email (OTP / link).
pub fn request_password_recovery(
    http: &impl AuthHttpPort,
    config: &SupabaseConfig,
    email: &str,
) -> Result<(), AuthError> {
    require_configured(config)?;
    let url = auth_url(config, "/recover")?;
    let body = json!({ "email": email });
    let raw = http.post_json(&url, config.publishable_key(), None, &body)?;
    ensure_success(raw.status, &raw.body)?;
    Ok(())
}

/// POST /auth/v1/verify — email OTP (e.g. type=recovery).
pub fn verify_email_otp(
    http: &impl AuthHttpPort,
    config: &SupabaseConfig,
    email: &str,
    token: &str,
    otp_type: &str,
) -> Result<OwnedSession, AuthError> {
    require_configured(config)?;
    let url = auth_url(config, "/verify")?;
    let body = json!({
        "email": email,
        "token": token,
        "type": otp_type,
    });
    let raw = http.post_json(&url, config.publishable_key(), None, &body)?;
    ensure_success(raw.status, &raw.body)?;
    let value = parse_json_body(&raw.body)?;
    parse_token_session(&value)
}

/// PUT /auth/v1/user — update password for the authenticated user.
pub fn update_user_password(
    http: &impl AuthHttpPort,
    config: &SupabaseConfig,
    access_token: &str,
    new_password: &str,
) -> Result<(), AuthError> {
    require_configured(config)?;
    let url = auth_url(config, "/user")?;
    let body = json!({ "password": new_password });
    let raw = http.put_json(
        &url,
        config.publishable_key(),
        Some(access_token),
        &body,
    )?;
    ensure_success(raw.status, &raw.body)?;
    Ok(())
}

/// POST /auth/v1/logout — best-effort; caller always clears local state.
pub fn logout(
    http: &impl AuthHttpPort,
    config: &SupabaseConfig,
    access_token: &str,
) -> Result<(), AuthError> {
    require_configured(config)?;
    let url = auth_url(config, "/logout")?;
    let body = json!({});
    let raw = http.post_json(
        &url,
        config.publishable_key(),
        Some(access_token),
        &body,
    )?;
    // 204 No Content is success; some gateways return 200.
    if (200..300).contains(&raw.status) {
        Ok(())
    } else {
        Err(map_auth_error_payload(raw.status, &raw.body))
    }
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use std::sync::Mutex;

    pub struct ScriptedAuthHttp {
        /// FIFO of (url_contains, status, body). status 0 → transport/network error.
        scripts: Mutex<Vec<(String, u16, Vec<u8>)>>,
        pub last_bodies: Mutex<Vec<Value>>,
        pub last_methods: Mutex<Vec<String>>,
        pub call_count: Mutex<usize>,
    }

    impl ScriptedAuthHttp {
        pub fn new(scripts: Vec<(impl Into<String>, u16, impl Into<Vec<u8>>)>) -> Self {
            Self {
                scripts: Mutex::new(
                    scripts
                        .into_iter()
                        .map(|(p, s, b)| (p.into(), s, b.into()))
                        .collect(),
                ),
                last_bodies: Mutex::new(Vec::new()),
                last_methods: Mutex::new(Vec::new()),
                call_count: Mutex::new(0),
            }
        }

        pub fn calls(&self) -> usize {
            *self.call_count.lock().expect("call_count")
        }

        fn next(
            &self,
            method: &str,
            url: &str,
            body: &Value,
        ) -> Result<RawAuthResponse, AuthError> {
            *self.call_count.lock().expect("call_count") += 1;
            self.last_methods
                .lock()
                .expect("methods")
                .push(method.to_string());
            self.last_bodies
                .lock()
                .expect("bodies")
                .push(body.clone());
            let mut scripts = self.scripts.lock().expect("scripts");
            let (needle, status, body_bytes) =
                scripts.first().cloned().ok_or(AuthError::NetworkError)?;
            if !url.contains(&needle) {
                return Err(AuthError::ProtocolError);
            }
            scripts.remove(0);
            if status == 0 {
                return Err(AuthError::NetworkError);
            }
            Ok(RawAuthResponse {
                status,
                body: body_bytes,
            })
        }
    }

    impl AuthHttpPort for ScriptedAuthHttp {
        fn post_json(
            &self,
            url: &str,
            _apikey: &str,
            _bearer: Option<&str>,
            body: &Value,
        ) -> Result<RawAuthResponse, AuthError> {
            self.next("POST", url, body)
        }

        fn put_json(
            &self,
            url: &str,
            _apikey: &str,
            _bearer: Option<&str>,
            body: &Value,
        ) -> Result<RawAuthResponse, AuthError> {
            self.next("PUT", url, body)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::mock::ScriptedAuthHttp;
    use crate::account::config::{DEFAULT_SUPABASE_PROJECT_URL, SupabaseConfig};

    fn configured() -> SupabaseConfig {
        SupabaseConfig::from_parts(
            DEFAULT_SUPABASE_PROJECT_URL,
            "sb_publishable_test_value_not_real",
        )
    }

    #[test]
    fn signup_pending_user_schema() {
        let http = ScriptedAuthHttp::new(vec![(
            "/signup",
            200,
            br#"{"id":"u1","email":"a@example.com"}"#.to_vec(),
        )]);
        let parsed = signup(&http, &configured(), "a@example.com", "password-value").unwrap();
        assert!(matches!(parsed, SignupParse::Pending(_)));
        // Request body must not be logged; assert password was sent over the port only.
        let bodies = http.last_bodies.lock().unwrap();
        assert_eq!(bodies[0]["password"], "password-value");
    }
}
