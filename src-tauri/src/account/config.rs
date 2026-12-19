//! Public Supabase Auth client configuration (never Secret / service_role).

use std::fmt;

/// Confirmed Project URL for `opalus-account` (Singapore). Public, not a secret.
pub const DEFAULT_SUPABASE_PROJECT_URL: &str = "https://fiizdjciqxlrzxyekidh.supabase.co";

/// Publishable / anon client key prefix for the current Supabase key format.
pub const PUBLISHABLE_KEY_PREFIX: &str = "sb_publishable_";

/// Secret key prefix — must never be accepted as a client publishable key.
const SECRET_KEY_PREFIX: &str = "sb_secret_";

/// Legacy JWT-shaped anon keys (eyJ…) are also accepted if still issued.
const LEGACY_ANON_JWT_PREFIX: &str = "eyJ";

#[derive(Clone, PartialEq, Eq)]
pub struct SupabaseConfig {
    project_url: String,
    publishable_key: String,
    configured: bool,
}

impl fmt::Debug for SupabaseConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SupabaseConfig")
            .field("project_url", &self.project_url)
            .field("publishable_key", &"[redacted]")
            .field("configured", &self.configured)
            .finish()
    }
}

impl SupabaseConfig {
    pub fn project_url(&self) -> &str {
        &self.project_url
    }

    pub fn publishable_key(&self) -> &str {
        &self.publishable_key
    }

    pub fn is_configured(&self) -> bool {
        self.configured
    }

    /// Build from explicit values (tests). Does not log inputs.
    pub fn from_parts(project_url: impl Into<String>, publishable_key: impl Into<String>) -> Self {
        let project_url = project_url.into().trim().to_string();
        let publishable_key = publishable_key.into().trim().to_string();
        let configured = is_valid_project_url(&project_url)
            && is_acceptable_publishable_key(&publishable_key);
        Self {
            project_url,
            publishable_key,
            configured,
        }
    }

    pub fn unconfigured() -> Self {
        Self {
            project_url: DEFAULT_SUPABASE_PROJECT_URL.to_string(),
            publishable_key: String::new(),
            configured: false,
        }
    }
}

/// Resolve config from process env, then compile-time `cargo:rustc-env`.
/// Missing or invalid publishable key → `configured = false` (app still starts).
pub fn load_supabase_config() -> SupabaseConfig {
    let url = read_config_value("OPALUS_SUPABASE_URL")
        .unwrap_or_else(|| DEFAULT_SUPABASE_PROJECT_URL.to_string());
    let key = read_config_value("OPALUS_SUPABASE_PUBLISHABLE_KEY").unwrap_or_default();
    SupabaseConfig::from_parts(url, key)
}

fn read_config_value(name: &str) -> Option<String> {
    if let Ok(value) = std::env::var(name) {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    match name {
        "OPALUS_SUPABASE_URL" => option_env!("OPALUS_SUPABASE_URL")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        "OPALUS_SUPABASE_PUBLISHABLE_KEY" => option_env!("OPALUS_SUPABASE_PUBLISHABLE_KEY")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        _ => None,
    }
}

fn is_valid_project_url(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://localhost"))
        && !url.contains(' ')
        && url.len() < 512
}

fn is_acceptable_publishable_key(key: &str) -> bool {
    if key.is_empty() || key.len() > 2048 {
        return false;
    }
    // Never treat Secret / service_role material as a client key if mis-pasted.
    if key.starts_with(SECRET_KEY_PREFIX)
        || key.contains("service_role")
        || key.contains("SERVICE_ROLE")
    {
        return false;
    }
    key.starts_with(PUBLISHABLE_KEY_PREFIX) || key.starts_with(LEGACY_ANON_JWT_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_key_is_unconfigured() {
        let cfg = SupabaseConfig::from_parts(DEFAULT_SUPABASE_PROJECT_URL, "");
        assert!(!cfg.is_configured());
    }

    #[test]
    fn publishable_prefix_configures() {
        let cfg = SupabaseConfig::from_parts(
            DEFAULT_SUPABASE_PROJECT_URL,
            "sb_publishable_test_value_not_real",
        );
        assert!(cfg.is_configured());
        assert_eq!(cfg.project_url(), DEFAULT_SUPABASE_PROJECT_URL);
        assert!(cfg.publishable_key().starts_with(PUBLISHABLE_KEY_PREFIX));
    }

    #[test]
    fn rejects_service_role_shaped_key() {
        let cfg = SupabaseConfig::from_parts(
            DEFAULT_SUPABASE_PROJECT_URL,
            "eyJservice_role_should_never_be_accepted",
        );
        assert!(!cfg.is_configured());
    }

    #[test]
    fn rejects_secret_key_prefix() {
        let cfg = SupabaseConfig::from_parts(
            DEFAULT_SUPABASE_PROJECT_URL,
            "sb_secret_should_never_be_accepted",
        );
        assert!(!cfg.is_configured());
    }

    #[test]
    fn debug_redacts_publishable_key() {
        let cfg = SupabaseConfig::from_parts(
            DEFAULT_SUPABASE_PROJECT_URL,
            "sb_publishable_test_value_not_real",
        );
        let rendered = format!("{cfg:?}");
        assert!(rendered.contains("[redacted]"));
        assert!(!rendered.contains("sb_publishable_test_value_not_real"));
    }
}
