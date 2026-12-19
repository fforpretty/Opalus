import { invokeCommand } from "./tauri";

/** Desensitized session lifecycle (mirrors Rust SessionStatus). */
export type SessionStatus =
  | "signed_out"
  | "valid"
  | "expiring"
  | "refreshing"
  | "network_error"
  | "invalid"
  | "keyring_unavailable"
  | "persist_failed";

/** Desensitized account snapshot from Rust. Never includes tokens. */
export type AccountView = {
  signed_in: boolean;
  email: string | null;
  user_id: string | null;
  expires_at: string | null;
  auth_configured: boolean;
  keyring_available: boolean;
  session_status: SessionStatus;
};

export type SignUpResult = {
  pending_email_verification: boolean;
  email: string | null;
  account: AccountView;
};

export type ResendVerificationResult = {
  sent: boolean;
};

export type SignOutResult = {
  local_cleared: boolean;
  remote_ok: boolean | null;
  account: AccountView;
};

export type PasswordResetRequestResult = {
  sent: boolean;
};

export function getAccount(): Promise<AccountView> {
  return invokeCommand<AccountView>("auth_get_account");
}

export function signUp(email: string, password: string): Promise<SignUpResult> {
  return invokeCommand<SignUpResult>("auth_sign_up", { email, password });
}

export function signIn(email: string, password: string): Promise<AccountView> {
  return invokeCommand<AccountView>("auth_sign_in", { email, password });
}

export function resendVerification(
  email: string,
): Promise<ResendVerificationResult> {
  return invokeCommand<ResendVerificationResult>("auth_resend_verification", {
    email,
  });
}

export function signOut(): Promise<SignOutResult> {
  return invokeCommand<SignOutResult>("auth_sign_out");
}

export function requestPasswordReset(
  email: string,
): Promise<PasswordResetRequestResult> {
  return invokeCommand<PasswordResetRequestResult>(
    "auth_request_password_reset",
    { email },
  );
}

export function resetPasswordWithOtp(
  email: string,
  token: string,
  newPassword: string,
): Promise<AccountView> {
  // Tauri IPC: camelCase args map to Rust snake_case command params.
  return invokeCommand<AccountView>("auth_reset_password_with_otp", {
    email,
    token,
    newPassword,
  });
}

export function changePassword(
  currentPassword: string,
  newPassword: string,
): Promise<AccountView> {
  // Tauri IPC: camelCase args map to Rust snake_case command params.
  return invokeCommand<AccountView>("auth_change_password", {
    currentPassword,
    newPassword,
  });
}
