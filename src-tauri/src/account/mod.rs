//! Optional OPALUS account identity (Supabase Auth as current provider).
//!
//! Session secrets stay in Rust + OS keyring. Local SQLite writing data is
//! independent of this module.

mod config;
mod credentials;
mod error;
mod http;
mod lifecycle;
mod results;
mod service;
mod session;
mod view;

pub use lifecycle::SessionStatus;

pub use config::{load_supabase_config, SupabaseConfig};
pub use credentials::{
    AccountCredentialStore, ACCOUNT_CREDENTIAL_SERVICE, ACCOUNT_SESSION_CREDENTIAL_ID,
    ACCOUNT_SESSION_TOMBSTONE,
};
pub use error::AuthError;
pub use results::{
    PasswordResetRequestResult, ResendVerificationResult, SignOutResult, SignUpResult,
};
pub use service::AccountAuthService;
pub use view::AccountView;
