import { beforeEach, describe, expect, it } from "vitest";
import { setLocaleState, t } from "../i18n";
import type { AccountView } from "../services/account";
import { AppError } from "../services/errors";
import {
  formatAuthError,
  isSignedInAccount,
  isValidEmail,
  sessionStatusLabel,
  shouldShowSessionCaution,
  validateChangePasswordForm,
  validateForgotPasswordForm,
  validateResetWithOtpForm,
  validateSignInForm,
  validateSignUpForm,
} from "./settingsAccount";

beforeEach(() => {
  setLocaleState("en-US");
});

function account(partial: Partial<AccountView>): AccountView {
  return {
    signed_in: false,
    email: null,
    user_id: null,
    expires_at: null,
    auth_configured: true,
    keyring_available: true,
    session_status: "signed_out",
    ...partial,
  };
}

describe("settingsAccount validation", () => {
  it("validates email and password for sign-in", () => {
    expect(isValidEmail("a@example.com")).toBe(true);
    expect(validateSignInForm("bad", "x")).toBe("emailInvalid");
    expect(validateSignInForm("a@example.com", "")).toBe("passwordRequired");
    expect(validateSignInForm("a@example.com", "short")).toBe(
      "passwordTooShort",
    );
    expect(validateSignInForm("a@example.com", "long-enough")).toBeNull();
  });

  it("requires matching passwords with letters and digits on sign-up", () => {
    expect(validateSignUpForm("a@example.com", "one", "two")).toBe(
      "passwordTooShort",
    );
    expect(
      validateSignUpForm("a@example.com", "abcdefgh", "abcdefgh"),
    ).toBe("passwordNeedsLetterAndDigit");
    expect(
      validateSignUpForm("a@example.com", "pass1234", "different!"),
    ).toBe("passwordMismatch");
    expect(
      validateSignUpForm("a@example.com", "pass1234", "pass1234"),
    ).toBeNull();
  });

  it("validates forgot / reset / change password forms", () => {
    expect(validateForgotPasswordForm("bad")).toBe("emailInvalid");
    expect(validateForgotPasswordForm("a@example.com")).toBeNull();
    expect(
      validateResetWithOtpForm("a@example.com", "", "pass1234", "pass1234"),
    ).toBe("otpRequired");
    expect(
      validateResetWithOtpForm(
        "a@example.com",
        "123456",
        "pass1234",
        "pass1234",
      ),
    ).toBeNull();
    expect(
      validateChangePasswordForm("pass1234", "pass1234", "pass1234"),
    ).toBe("passwordUnchanged");
    expect(
      validateChangePasswordForm("old-pass1", "new-pass2", "new-pass2"),
    ).toBeNull();
  });
});

describe("formatAuthError", () => {
  it("maps auth codes to safe messages without echoing bodies", () => {
    const message = formatAuthError(
      new AppError(
        "AUTH_INVALID_CREDENTIALS",
        '{"access_token":"leak","password":"secret"}',
      ),
    );
    expect(message).toContain("incorrect");
    expect(message).not.toContain("access_token");
    expect(message).not.toContain("secret");
    expect(message).not.toContain("leak");
  });

  it("covers required auth error codes", () => {
    const codes = [
      "AUTH_NOT_CONFIGURED",
      "AUTH_INVALID_CREDENTIALS",
      "AUTH_EMAIL_NOT_CONFIRMED",
      "AUTH_EMAIL_ALREADY_REGISTERED",
      "AUTH_RATE_LIMITED",
      "AUTH_NETWORK_ERROR",
      "AUTH_SERVER_ERROR",
      "AUTH_KEYRING_UNAVAILABLE",
      "AUTH_SESSION_PERSIST_FAILED",
      "AUTH_SESSION_INVALID",
      "AUTH_WEAK_PASSWORD",
      "AUTH_INVALID_OTP",
    ] as const;
    for (const code of codes) {
      const message = formatAuthError(new AppError(code, "raw-body-token"));
      expect(message.length).toBeGreaterThan(0);
      expect(message).not.toContain("raw-body-token");
      expect(message).not.toBe(code);
    }
  });
});

describe("account signed-in helpers", () => {
  it("does not treat pending/unauthenticated views as signed in", () => {
    expect(
      isSignedInAccount(
        account({
          signed_in: false,
          email: "a@example.com",
          session_status: "signed_out",
        }),
      ),
    ).toBe(false);
    expect(
      isSignedInAccount(
        account({
          signed_in: true,
          email: "a@example.com",
          session_status: "valid",
        }),
      ),
    ).toBe(true);
  });

  it("surfaces caution for network and persist failures when signed in", () => {
    expect(
      shouldShowSessionCaution(
        account({ signed_in: true, session_status: "network_error" }),
      ),
    ).toBe(true);
    expect(
      shouldShowSessionCaution(
        account({ signed_in: true, session_status: "persist_failed" }),
      ),
    ).toBe(true);
    expect(
      shouldShowSessionCaution(
        account({ signed_in: true, session_status: "valid" }),
      ),
    ).toBe(false);
  });
});

describe("sessionStatusLabel i18n", () => {
  it("has English and Chinese labels", () => {
    setLocaleState("en-US");
    expect(sessionStatusLabel("valid")).toMatch(/valid/i);
    setLocaleState("zh-Hans");
    expect(sessionStatusLabel("valid")).toContain("有效");
    expect(sessionStatusLabel("network_error")).toContain("会话");
  });
});

describe("sign-out messaging contract", () => {
  it("keeps incomplete local clear distinct from full success (en + zh)", () => {
    const successEn = t("settings.account.signOut.success", "en-US");
    const incompleteEn = t(
      "settings.account.signOut.localClearFailed",
      "en-US",
    );
    expect(incompleteEn).not.toBe(successEn);
    expect(incompleteEn.toLowerCase()).toContain("could not fully clear");

    const successZh = t("settings.account.signOut.success", "zh-Hans");
    const incompleteZh = t(
      "settings.account.signOut.localClearFailed",
      "zh-Hans",
    );
    expect(incompleteZh).not.toBe(successZh);
    expect(incompleteZh).toContain("未能完全清除");
  });
});
