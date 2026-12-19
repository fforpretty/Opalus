//! Account auth Tauri commands. Tokens never cross this boundary.

use tauri::State;

use crate::account::{
    AccountAuthService, AccountView, PasswordResetRequestResult, ResendVerificationResult,
    SignOutResult, SignUpResult,
};
use crate::error::CommandError;

/// Return the desensitized account snapshot (always ok; never blocks startup).
#[tauri::command]
pub fn auth_get_account(
    auth: State<'_, AccountAuthService>,
) -> Result<AccountView, CommandError> {
    Ok(auth.account_view())
}

#[tauri::command]
pub fn auth_sign_up(
    auth: State<'_, AccountAuthService>,
    email: String,
    password: String,
) -> Result<SignUpResult, CommandError> {
    auth.sign_up(email, password).map_err(CommandError::from)
}

#[tauri::command]
pub fn auth_sign_in(
    auth: State<'_, AccountAuthService>,
    email: String,
    password: String,
) -> Result<AccountView, CommandError> {
    auth.sign_in(email, password).map_err(CommandError::from)
}

#[tauri::command]
pub fn auth_resend_verification(
    auth: State<'_, AccountAuthService>,
    email: String,
) -> Result<ResendVerificationResult, CommandError> {
    auth.resend_verification(email)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn auth_sign_out(
    auth: State<'_, AccountAuthService>,
) -> Result<SignOutResult, CommandError> {
    auth.sign_out().map_err(CommandError::from)
}

#[tauri::command]
pub fn auth_request_password_reset(
    auth: State<'_, AccountAuthService>,
    email: String,
) -> Result<PasswordResetRequestResult, CommandError> {
    auth.request_password_reset(email)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn auth_reset_password_with_otp(
    auth: State<'_, AccountAuthService>,
    email: String,
    token: String,
    new_password: String,
) -> Result<AccountView, CommandError> {
    auth.reset_password_with_otp(email, token, new_password)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn auth_change_password(
    auth: State<'_, AccountAuthService>,
    current_password: String,
    new_password: String,
) -> Result<AccountView, CommandError> {
    auth.change_password(current_password, new_password)
        .map_err(CommandError::from)
}
