import { getLocale, t, type Locale } from "../i18n";
import type { AccountView, SessionStatus } from "../services/account";
import { AppError } from "../services/errors";

const EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
export const MIN_PASSWORD_LENGTH = 8;

export function isValidEmail(email: string): boolean {
  return EMAIL_RE.test(email.trim());
}

/** New passwords must include at least one ASCII letter and one digit. */
export function passwordHasLetterAndDigit(password: string): boolean {
  return /[A-Za-z]/.test(password) && /[0-9]/.test(password);
}

export type NewPasswordPolicyError = "passwordTooShort" | "passwordNeedsLetterAndDigit";

export function validateNewPasswordPolicy(
  password: string,
): NewPasswordPolicyError | null {
  if (password.length < MIN_PASSWORD_LENGTH) {
    return "passwordTooShort";
  }
  if (!passwordHasLetterAndDigit(password)) {
    return "passwordNeedsLetterAndDigit";
  }
  return null;
}

export type SignUpValidationError =
  | "emailInvalid"
  | "passwordRequired"
  | "passwordTooShort"
  | "passwordNeedsLetterAndDigit"
  | "passwordMismatch";

export function validateSignUpForm(
  email: string,
  password: string,
  confirmPassword: string,
): SignUpValidationError | null {
  if (!isValidEmail(email)) {
    return "emailInvalid";
  }
  if (password.length === 0) {
    return "passwordRequired";
  }
  const policy = validateNewPasswordPolicy(password);
  if (policy) {
    return policy;
  }
  if (password !== confirmPassword) {
    return "passwordMismatch";
  }
  return null;
}

export type SignInValidationError =
  | "emailInvalid"
  | "passwordRequired"
  | "passwordTooShort";

export function validateSignInForm(
  email: string,
  password: string,
): SignInValidationError | null {
  if (!isValidEmail(email)) {
    return "emailInvalid";
  }
  if (password.length === 0) {
    return "passwordRequired";
  }
  if (password.length < MIN_PASSWORD_LENGTH) {
    return "passwordTooShort";
  }
  return null;
}

export type ForgotPasswordValidationError = "emailInvalid";

export function validateForgotPasswordForm(
  email: string,
): ForgotPasswordValidationError | null {
  if (!isValidEmail(email)) {
    return "emailInvalid";
  }
  return null;
}

export type ResetWithOtpValidationError =
  | "emailInvalid"
  | "otpRequired"
  | "passwordRequired"
  | "passwordTooShort"
  | "passwordNeedsLetterAndDigit"
  | "passwordMismatch";

export function validateResetWithOtpForm(
  email: string,
  otp: string,
  password: string,
  confirmPassword: string,
): ResetWithOtpValidationError | null {
  if (!isValidEmail(email)) {
    return "emailInvalid";
  }
  if (otp.trim().length === 0) {
    return "otpRequired";
  }
  if (password.length === 0) {
    return "passwordRequired";
  }
  const policy = validateNewPasswordPolicy(password);
  if (policy) {
    return policy;
  }
  if (password !== confirmPassword) {
    return "passwordMismatch";
  }
  return null;
}

export type ChangePasswordValidationError =
  | "passwordRequired"
  | "passwordTooShort"
  | "passwordNeedsLetterAndDigit"
  | "passwordMismatch"
  | "passwordUnchanged";

export function validateChangePasswordForm(
  currentPassword: string,
  newPassword: string,
  confirmPassword: string,
): ChangePasswordValidationError | null {
  if (currentPassword.length === 0 || newPassword.length === 0) {
    return "passwordRequired";
  }
  if (currentPassword.length < MIN_PASSWORD_LENGTH) {
    return "passwordTooShort";
  }
  const policy = validateNewPasswordPolicy(newPassword);
  if (policy) {
    return policy;
  }
  if (newPassword !== confirmPassword) {
    return "passwordMismatch";
  }
  if (currentPassword === newPassword) {
    return "passwordUnchanged";
  }
  return null;
}

/** Map auth command errors to safe, localized copy. Never echo HTTP bodies. */
export function formatAuthError(
  error: unknown,
  locale: Locale = getLocale(),
): string {
  if (error instanceof AppError) {
    switch (error.code) {
      case "AUTH_NOT_CONFIGURED":
        return t("errors.auth.notConfigured", locale);
      case "AUTH_INVALID_CREDENTIALS":
        return t("errors.auth.invalidCredentials", locale);
      case "AUTH_EMAIL_NOT_CONFIRMED":
        return t("errors.auth.emailNotConfirmed", locale);
      case "AUTH_EMAIL_ALREADY_REGISTERED":
        return t("errors.auth.emailAlreadyRegistered", locale);
      case "AUTH_RATE_LIMITED":
        return t("errors.auth.rateLimited", locale);
      case "AUTH_NETWORK_ERROR":
        return t("errors.auth.networkError", locale);
      case "AUTH_SERVER_ERROR":
        return t("errors.auth.serverError", locale);
      case "AUTH_KEYRING_UNAVAILABLE":
        return t("errors.auth.keyringUnavailable", locale);
      case "AUTH_SESSION_PERSIST_FAILED":
        return t("errors.auth.sessionPersistFailed", locale);
      case "AUTH_SESSION_INVALID":
        return t("errors.auth.sessionInvalid", locale);
      case "AUTH_WEAK_PASSWORD":
        return t("errors.auth.weakPassword", locale);
      case "AUTH_INVALID_OTP":
        return t("errors.auth.invalidOtp", locale);
      default:
        return t("errors.generic", locale);
    }
  }
  return t("errors.generic", locale);
}

export function sessionStatusLabel(
  status: SessionStatus,
  locale: Locale = getLocale(),
): string {
  switch (status) {
    case "valid":
      return t("settings.account.session.valid", locale);
    case "expiring":
      return t("settings.account.session.expiring", locale);
    case "refreshing":
      return t("settings.account.session.refreshing", locale);
    case "network_error":
      return t("settings.account.session.networkError", locale);
    case "invalid":
      return t("settings.account.session.invalid", locale);
    case "keyring_unavailable":
      return t("settings.account.session.keyringUnavailable", locale);
    case "persist_failed":
      return t("settings.account.session.persistFailed", locale);
    case "signed_out":
    default:
      return t("settings.account.session.signedOut", locale);
  }
}

/** True when session_status warrants a caution line while signed in. */
export function shouldShowSessionCaution(account: AccountView): boolean {
  if (!account.signed_in) {
    return false;
  }
  return (
    account.session_status === "network_error" ||
    account.session_status === "persist_failed" ||
    account.session_status === "expiring" ||
    account.session_status === "keyring_unavailable"
  );
}

/** Ensure UI helpers never treat pending verification as signed in. */
export function isSignedInAccount(account: AccountView): boolean {
  return account.signed_in === true;
}
