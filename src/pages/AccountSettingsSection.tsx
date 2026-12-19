import { useEffect, useId, useRef, useState, type FormEvent } from "react";
import { useT } from "../i18n";
import {
  changePassword,
  getAccount,
  requestPasswordReset,
  resendVerification,
  resetPasswordWithOtp,
  signIn,
  signOut,
  signUp,
  type AccountView,
} from "../services/account";
import {
  formatAuthError,
  isSignedInAccount,
  sessionStatusLabel,
  shouldShowSessionCaution,
  validateChangePasswordForm,
  validateForgotPasswordForm,
  validateResetWithOtpForm,
  validateSignInForm,
  validateSignUpForm,
} from "./settingsAccount";

type PanelMode =
  | "home"
  | "signIn"
  | "signUp"
  | "pendingVerification"
  | "forgotPassword"
  | "resetWithOtp"
  | "changePassword";

type LoadStatus =
  | { kind: "loading" }
  | { kind: "ready"; account: AccountView }
  | { kind: "error"; error: unknown };

type Feedback =
  | { kind: "idle" }
  | { kind: "busy" }
  | { kind: "ok"; text: string }
  | { kind: "warn"; text: string }
  | { kind: "error"; text: string };

export function AccountSettingsSection() {
  const t = useT();
  const [load, setLoad] = useState<LoadStatus>({ kind: "loading" });
  const [mode, setMode] = useState<PanelMode>("home");
  const [pendingEmail, setPendingEmail] = useState<string | null>(null);
  const [resetEmail, setResetEmail] = useState<string>("");
  const [feedback, setFeedback] = useState<Feedback>({ kind: "idle" });
  const busyRef = useRef(false);
  const loadGenerationRef = useRef(0);

  async function reloadAccount() {
    const generation = ++loadGenerationRef.current;
    setLoad({ kind: "loading" });
    try {
      const account = await getAccount();
      if (generation !== loadGenerationRef.current) {
        return;
      }
      setLoad({ kind: "ready", account });
      if (isSignedInAccount(account)) {
        setMode("home");
        setPendingEmail(null);
      }
    } catch (error) {
      if (generation !== loadGenerationRef.current) {
        return;
      }
      setLoad({ kind: "error", error });
    }
  }

  useEffect(() => {
    void reloadAccount();
    return () => {
      loadGenerationRef.current += 1;
    };
  }, []);

  async function runExclusive(work: () => Promise<void>) {
    if (busyRef.current) {
      return;
    }
    busyRef.current = true;
    setFeedback({ kind: "busy" });
    try {
      await work();
    } finally {
      busyRef.current = false;
    }
  }

  if (load.kind === "loading") {
    return <p className="status">{t("settings.account.loading")}</p>;
  }

  if (load.kind === "error") {
    return (
      <div className="settings-stack">
        <div className="settings-row">
          <div className="settings-row__copy">
            <p className="settings-row__label">{t("settings.account.status.label")}</p>
            <p className="status status--error">{formatAuthError(load.error)}</p>
          </div>
          <div className="settings-row__control settings-row__control--actions">
            <button
              type="button"
              className="button--secondary button--sm"
              onClick={() => void reloadAccount()}
            >
              {t("settings.account.retry")}
            </button>
          </div>
        </div>
      </div>
    );
  }

  const account = load.account;

  if (!account.auth_configured) {
    return (
      <div className="settings-stack">
        <div className="settings-row">
          <div className="settings-row__copy">
            <p className="settings-row__label">
              {t("settings.account.status.signedOut")}
            </p>
            <p className="settings-row__hint">
              {t("settings.account.notConfigured")}
            </p>
          </div>
        </div>
      </div>
    );
  }

  if (isSignedInAccount(account) && mode === "changePassword") {
    return (
      <ChangePasswordForm
        feedback={feedback}
        busy={feedback.kind === "busy"}
        onCancel={() => {
          setMode("home");
          setFeedback({ kind: "idle" });
        }}
        onSubmit={(currentPassword, newPassword) =>
          void runExclusive(async () => {
            try {
              const next = await changePassword(currentPassword, newPassword);
              setLoad({ kind: "ready", account: next });
              setMode("home");
              setFeedback({
                kind: "ok",
                text: t("settings.account.changePassword.success"),
              });
            } catch (error) {
              setFeedback({
                kind: "error",
                text: formatAuthError(error),
              });
            }
          })
        }
      />
    );
  }

  if (isSignedInAccount(account) && mode === "home") {
    return (
      <SignedInView
        account={account}
        feedback={feedback}
        busy={feedback.kind === "busy"}
        onChangePassword={() => {
          setMode("changePassword");
          setFeedback({ kind: "idle" });
        }}
        onRetryPersist={() =>
          void runExclusive(async () => {
            try {
              const next = await getAccount();
              setLoad({ kind: "ready", account: next });
              if (next.session_status === "persist_failed") {
                setFeedback({
                  kind: "warn",
                  text: t("settings.account.persistRetry.failed"),
                });
                return;
              }
              setFeedback({
                kind: "ok",
                text: t("settings.account.persistRetry.success"),
              });
            } catch (error) {
              setFeedback({
                kind: "error",
                text: formatAuthError(error),
              });
            }
          })
        }
        onSignOut={() =>
          void runExclusive(async () => {
            const result = await signOut();
            setLoad({ kind: "ready", account: result.account });
            setMode("home");
            setPendingEmail(null);
            if (!result.local_cleared) {
              setFeedback({
                kind: "warn",
                text: t("settings.account.signOut.localClearFailed"),
              });
              return;
            }
            if (result.remote_ok === false) {
              setFeedback({
                kind: "ok",
                text: t("settings.account.signOut.remoteFailedLocalOk"),
              });
              return;
            }
            setFeedback({
              kind: "ok",
              text: t("settings.account.signOut.success"),
            });
          })
        }
      />
    );
  }

  if (mode === "pendingVerification" && pendingEmail) {
    return (
      <PendingVerificationView
        email={pendingEmail}
        feedback={feedback}
        busy={feedback.kind === "busy"}
        onResend={() =>
          void runExclusive(async () => {
            try {
              await resendVerification(pendingEmail);
              setFeedback({
                kind: "ok",
                text: t("settings.account.pending.resendOk"),
              });
            } catch (error) {
              setFeedback({
                kind: "error",
                text: formatAuthError(error),
              });
            }
          })
        }
        onBackToSignIn={() => {
          setMode("signIn");
          setFeedback({ kind: "idle" });
        }}
      />
    );
  }

  if (mode === "forgotPassword") {
    return (
      <ForgotPasswordForm
        initialEmail={resetEmail}
        feedback={feedback}
        busy={feedback.kind === "busy"}
        onCancel={() => {
          setMode("signIn");
          setFeedback({ kind: "idle" });
        }}
        onSubmit={(email) =>
          void runExclusive(async () => {
            try {
              await requestPasswordReset(email);
              setResetEmail(email);
              setMode("resetWithOtp");
              setFeedback({
                kind: "ok",
                text: t("settings.account.forgot.sent"),
              });
            } catch (error) {
              setFeedback({
                kind: "error",
                text: formatAuthError(error),
              });
            }
          })
        }
      />
    );
  }

  if (mode === "resetWithOtp") {
    return (
      <ResetWithOtpForm
        initialEmail={resetEmail}
        feedback={feedback}
        busy={feedback.kind === "busy"}
        onBackToForgot={() => {
          setMode("forgotPassword");
          setFeedback({ kind: "idle" });
        }}
        onCancel={() => {
          setMode("signIn");
          setFeedback({ kind: "idle" });
        }}
        onSubmit={(email, otp, password) =>
          void runExclusive(async () => {
            try {
              const next = await resetPasswordWithOtp(email, otp, password);
              setLoad({ kind: "ready", account: next });
              setMode("home");
              setResetEmail("");
              setFeedback({
                kind: "ok",
                text: t("settings.account.reset.success"),
              });
            } catch (error) {
              setFeedback({
                kind: "error",
                text: formatAuthError(error),
              });
            }
          })
        }
      />
    );
  }

  if (mode === "signIn") {
    return (
      <SignInForm
        feedback={feedback}
        busy={feedback.kind === "busy"}
        onCancel={() => {
          setMode("home");
          setFeedback({ kind: "idle" });
        }}
        onForgotPassword={(email) => {
          setResetEmail(email);
          setMode("forgotPassword");
          setFeedback({ kind: "idle" });
        }}
        onSubmit={(email, password) =>
          void runExclusive(async () => {
            try {
              const next = await signIn(email, password);
              setLoad({ kind: "ready", account: next });
              setMode("home");
              setPendingEmail(null);
              setFeedback({
                kind: "ok",
                text: t("settings.account.signIn.success"),
              });
            } catch (error) {
              setFeedback({
                kind: "error",
                text: formatAuthError(error),
              });
            }
          })
        }
      />
    );
  }

  if (mode === "signUp") {
    return (
      <SignUpForm
        feedback={feedback}
        busy={feedback.kind === "busy"}
        onCancel={() => {
          setMode("home");
          setFeedback({ kind: "idle" });
        }}
        onSubmit={(email, password) =>
          void runExclusive(async () => {
            try {
              const result = await signUp(email, password);
              setLoad({ kind: "ready", account: result.account });
              if (result.pending_email_verification) {
                setPendingEmail(result.email ?? email);
                setMode("pendingVerification");
                setFeedback({ kind: "idle" });
                return;
              }
              setMode("home");
              setPendingEmail(null);
              setFeedback({
                kind: "ok",
                text: t("settings.account.signUp.successSignedIn"),
              });
            } catch (error) {
              setFeedback({
                kind: "error",
                text: formatAuthError(error),
              });
            }
          })
        }
      />
    );
  }

  return (
    <SignedOutHome
      account={account}
      feedback={feedback}
      onSignIn={() => {
        setMode("signIn");
        setFeedback({ kind: "idle" });
      }}
      onSignUp={() => {
        setMode("signUp");
        setFeedback({ kind: "idle" });
      }}
    />
  );
}

function FeedbackView({ feedback }: { feedback: Feedback }) {
  const t = useT();
  if (feedback.kind === "idle") {
    return null;
  }
  if (feedback.kind === "busy") {
    return <p className="status">{t("settings.account.working")}</p>;
  }
  if (feedback.kind === "ok") {
    return <p className="status status--ok">{feedback.text}</p>;
  }
  if (feedback.kind === "warn") {
    return <p className="status status--warn">{feedback.text}</p>;
  }
  return <p className="status status--error">{feedback.text}</p>;
}

function SignedOutHome({
  account,
  feedback,
  onSignIn,
  onSignUp,
}: {
  account: AccountView;
  feedback: Feedback;
  onSignIn: () => void;
  onSignUp: () => void;
}) {
  const t = useT();
  return (
    <div className="settings-account">
      <div className="settings-stack">
        <div className="settings-row">
          <div className="settings-row__copy">
            <p className="settings-row__label">
              {t("settings.account.status.label")}
            </p>
            <p className="settings-row__hint">
              {t("settings.account.signedOut.note")}
            </p>
          </div>
          <div className="settings-row__control settings-account__status-control">
            <span className="status-chip" data-status="disabled">
              {t("settings.account.status.signedOut")}
            </span>
          </div>
        </div>
        <div className="settings-row">
          <div className="settings-row__copy">
            <p className="settings-row__label">
              {t("settings.account.actions.label")}
            </p>
          </div>
          <div className="settings-row__control settings-row__control--actions">
            <button
              type="button"
              className="button--primary button--sm"
              onClick={onSignIn}
              disabled={!account.keyring_available}
            >
              {t("settings.account.signIn.action")}
            </button>
            <button
              type="button"
              className="button--secondary button--sm"
              onClick={onSignUp}
              disabled={!account.keyring_available}
            >
              {t("settings.account.signUp.action")}
            </button>
          </div>
        </div>
      </div>
      {!account.keyring_available ? (
        <p className="status status--error">
          {t("settings.account.keyringUnavailableHint")}
        </p>
      ) : null}
      {account.session_status === "network_error" ? (
        <p className="status status--warn">
          {t("settings.account.session.networkError")}
        </p>
      ) : null}
      <FeedbackView feedback={feedback} />
    </div>
  );
}

function SignedInView({
  account,
  feedback,
  busy,
  onChangePassword,
  onRetryPersist,
  onSignOut,
}: {
  account: AccountView;
  feedback: Feedback;
  busy: boolean;
  onChangePassword: () => void;
  onRetryPersist: () => void;
  onSignOut: () => void;
}) {
  const t = useT();
  const sessionCaution = shouldShowSessionCaution(account);
  return (
    <div className="settings-account">
      <div className="settings-stack">
        <div className="settings-row">
          <div className="settings-row__copy">
            <p className="settings-row__label">{t("settings.account.email")}</p>
            <p className="settings-row__hint settings-account__email">
              {account.email ?? t("settings.account.emailUnknown")}
            </p>
          </div>
          <div className="settings-row__control settings-account__status-control">
            <span className="status-chip" data-status="enabled">
              {t("settings.account.status.signedIn")}
            </span>
          </div>
        </div>
        <div className="settings-row">
          <div className="settings-row__copy">
            <p className="settings-row__label">
              {t("settings.account.session.label")}
            </p>
            {sessionCaution ? (
              <p className="settings-row__hint">
                {sessionStatusLabel(account.session_status)}
              </p>
            ) : null}
          </div>
          <div className="settings-row__control settings-account__status-control">
            <span
              className="status-chip"
              data-status={sessionCaution ? "disabled" : "enabled"}
            >
              {sessionStatusLabel(account.session_status)}
            </span>
          </div>
        </div>
        <div className="settings-row">
          <div className="settings-row__copy">
            <p className="settings-row__label">
              {t("settings.account.actions.label")}
            </p>
          </div>
          <div className="settings-row__control settings-row__control--actions">
            {account.session_status === "persist_failed" ? (
              <button
                type="button"
                className="button--primary button--sm"
                disabled={busy}
                onClick={onRetryPersist}
              >
                {t("settings.account.persistRetry.action")}
              </button>
            ) : null}
            <button
              type="button"
              className="button--secondary button--sm"
              disabled={busy}
              onClick={onChangePassword}
            >
              {t("settings.account.changePassword.action")}
            </button>
            <button
              type="button"
              className="button--secondary button--sm"
              disabled={busy}
              onClick={onSignOut}
            >
              {t("settings.account.signOut.action")}
            </button>
          </div>
        </div>
      </div>
      <FeedbackView feedback={feedback} />
    </div>
  );
}

function PendingVerificationView({
  email,
  feedback,
  busy,
  onResend,
  onBackToSignIn,
}: {
  email: string;
  feedback: Feedback;
  busy: boolean;
  onResend: () => void;
  onBackToSignIn: () => void;
}) {
  const t = useT();
  return (
    <div className="settings-account">
      <div className="settings-stack">
        <div className="settings-row">
          <div className="settings-row__copy">
            <p className="settings-row__label">
              {t("settings.account.pending.title")}
            </p>
            <p className="settings-row__hint">
              {t("settings.account.pending.body", { email })}
            </p>
            <p className="settings-row__hint">
              {t("settings.account.pending.smtpNote")}
            </p>
          </div>
        </div>
        <div className="settings-row">
          <div className="settings-row__copy">
            <p className="settings-row__label">
              {t("settings.account.actions.label")}
            </p>
          </div>
          <div className="settings-row__control settings-row__control--actions">
            <button
              type="button"
              className="button--primary button--sm"
              disabled={busy}
              onClick={onResend}
            >
              {t("settings.account.pending.resend")}
            </button>
            <button
              type="button"
              className="button--ghost button--sm"
              disabled={busy}
              onClick={onBackToSignIn}
            >
              {t("settings.account.pending.backToSignIn")}
            </button>
          </div>
        </div>
      </div>
      <FeedbackView feedback={feedback} />
    </div>
  );
}

function SignInForm({
  feedback,
  busy,
  onCancel,
  onForgotPassword,
  onSubmit,
}: {
  feedback: Feedback;
  busy: boolean;
  onCancel: () => void;
  onForgotPassword: (email: string) => void;
  onSubmit: (email: string, password: string) => void;
}) {
  const t = useT();
  const emailId = useId();
  const passwordId = useId();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [localError, setLocalError] = useState<string | null>(null);

  function handleSubmit(event: FormEvent) {
    event.preventDefault();
    const validation = validateSignInForm(email, password);
    if (validation === "emailInvalid") {
      setLocalError(t("settings.account.validation.emailInvalid"));
      return;
    }
    if (validation === "passwordRequired") {
      setLocalError(t("settings.account.validation.passwordRequired"));
      return;
    }
    if (validation === "passwordTooShort") {
      setLocalError(t("settings.account.validation.passwordTooShort"));
      return;
    }
    setLocalError(null);
    onSubmit(email.trim(), password);
  }

  return (
    <form className="settings-account" onSubmit={handleSubmit}>
      <div className="settings-stack settings-stack--form">
        <h3 className="settings-subsection__title">
          {t("settings.account.signIn.title")}
        </h3>
        <label className="settings-field" htmlFor={emailId}>
          <span>{t("settings.account.email")}</span>
          <input
            id={emailId}
            type="email"
            autoComplete="username"
            value={email}
            disabled={busy}
            onChange={(e) => setEmail(e.target.value)}
          />
        </label>
        <label className="settings-field" htmlFor={passwordId}>
          <span>{t("settings.account.password")}</span>
          <input
            id={passwordId}
            type="password"
            autoComplete="current-password"
            value={password}
            disabled={busy}
            onChange={(e) => setPassword(e.target.value)}
          />
        </label>
        {localError ? (
          <p className="status status--error">{localError}</p>
        ) : null}
        <FeedbackView feedback={feedback} />
        <div className="settings-actions">
          <button
            type="submit"
            className="button--primary button--sm"
            disabled={busy}
          >
            {t("settings.account.signIn.submit")}
          </button>
          <button
            type="button"
            className="button--ghost button--sm"
            disabled={busy}
            onClick={onCancel}
          >
            {t("common.cancel")}
          </button>
          <button
            type="button"
            className="button--ghost button--sm"
            disabled={busy}
            onClick={() => onForgotPassword(email.trim())}
          >
            {t("settings.account.forgot.action")}
          </button>
        </div>
      </div>
    </form>
  );
}

function SignUpForm({
  feedback,
  busy,
  onCancel,
  onSubmit,
}: {
  feedback: Feedback;
  busy: boolean;
  onCancel: () => void;
  onSubmit: (email: string, password: string) => void;
}) {
  const t = useT();
  const emailId = useId();
  const passwordId = useId();
  const confirmId = useId();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [localError, setLocalError] = useState<string | null>(null);

  function handleSubmit(event: FormEvent) {
    event.preventDefault();
    const validation = validateSignUpForm(email, password, confirmPassword);
    if (validation === "emailInvalid") {
      setLocalError(t("settings.account.validation.emailInvalid"));
      return;
    }
    if (validation === "passwordRequired") {
      setLocalError(t("settings.account.validation.passwordRequired"));
      return;
    }
    if (validation === "passwordTooShort") {
      setLocalError(t("settings.account.validation.passwordTooShort"));
      return;
    }
    if (validation === "passwordNeedsLetterAndDigit") {
      setLocalError(
        t("settings.account.validation.passwordNeedsLetterAndDigit"),
      );
      return;
    }
    if (validation === "passwordMismatch") {
      setLocalError(t("settings.account.validation.passwordMismatch"));
      return;
    }
    setLocalError(null);
    onSubmit(email.trim(), password);
  }

  return (
    <form className="settings-account" onSubmit={handleSubmit}>
      <div className="settings-stack settings-stack--form">
        <h3 className="settings-subsection__title">
          {t("settings.account.signUp.title")}
        </h3>
        <label className="settings-field" htmlFor={emailId}>
          <span>{t("settings.account.email")}</span>
          <input
            id={emailId}
            type="email"
            autoComplete="username"
            value={email}
            disabled={busy}
            onChange={(e) => setEmail(e.target.value)}
          />
        </label>
        <label className="settings-field" htmlFor={passwordId}>
          <span>{t("settings.account.password")}</span>
          <input
            id={passwordId}
            type="password"
            autoComplete="new-password"
            value={password}
            disabled={busy}
            onChange={(e) => setPassword(e.target.value)}
          />
        </label>
        <label className="settings-field" htmlFor={confirmId}>
          <span>{t("settings.account.confirmPassword")}</span>
          <input
            id={confirmId}
            type="password"
            autoComplete="new-password"
            value={confirmPassword}
            disabled={busy}
            onChange={(e) => setConfirmPassword(e.target.value)}
          />
        </label>
        {localError ? (
          <p className="status status--error">{localError}</p>
        ) : null}
        <FeedbackView feedback={feedback} />
        <div className="settings-actions">
          <button
            type="submit"
            className="button--primary button--sm"
            disabled={busy}
          >
            {t("settings.account.signUp.submit")}
          </button>
          <button
            type="button"
            className="button--ghost button--sm"
            disabled={busy}
            onClick={onCancel}
          >
            {t("common.cancel")}
          </button>
        </div>
      </div>
    </form>
  );
}

function ForgotPasswordForm({
  initialEmail,
  feedback,
  busy,
  onCancel,
  onSubmit,
}: {
  initialEmail: string;
  feedback: Feedback;
  busy: boolean;
  onCancel: () => void;
  onSubmit: (email: string) => void;
}) {
  const t = useT();
  const emailId = useId();
  const [email, setEmail] = useState(initialEmail);
  const [localError, setLocalError] = useState<string | null>(null);

  function handleSubmit(event: FormEvent) {
    event.preventDefault();
    const validation = validateForgotPasswordForm(email);
    if (validation === "emailInvalid") {
      setLocalError(t("settings.account.validation.emailInvalid"));
      return;
    }
    setLocalError(null);
    onSubmit(email.trim());
  }

  return (
    <form className="settings-account" onSubmit={handleSubmit}>
      <div className="settings-stack settings-stack--form">
        <h3 className="settings-subsection__title">
          {t("settings.account.forgot.title")}
        </h3>
        <p className="settings-row__hint">{t("settings.account.forgot.body")}</p>
        <label className="settings-field" htmlFor={emailId}>
          <span>{t("settings.account.email")}</span>
          <input
            id={emailId}
            type="email"
            autoComplete="username"
            value={email}
            disabled={busy}
            onChange={(e) => setEmail(e.target.value)}
          />
        </label>
        {localError ? (
          <p className="status status--error">{localError}</p>
        ) : null}
        <FeedbackView feedback={feedback} />
        <div className="settings-actions">
          <button
            type="submit"
            className="button--primary button--sm"
            disabled={busy}
          >
            {t("settings.account.forgot.submit")}
          </button>
          <button
            type="button"
            className="button--ghost button--sm"
            disabled={busy}
            onClick={onCancel}
          >
            {t("common.cancel")}
          </button>
        </div>
      </div>
    </form>
  );
}

function ResetWithOtpForm({
  initialEmail,
  feedback,
  busy,
  onBackToForgot,
  onCancel,
  onSubmit,
}: {
  initialEmail: string;
  feedback: Feedback;
  busy: boolean;
  onBackToForgot: () => void;
  onCancel: () => void;
  onSubmit: (email: string, otp: string, password: string) => void;
}) {
  const t = useT();
  const emailId = useId();
  const otpId = useId();
  const passwordId = useId();
  const confirmId = useId();
  const [email, setEmail] = useState(initialEmail);
  const [otp, setOtp] = useState("");
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [localError, setLocalError] = useState<string | null>(null);

  function handleSubmit(event: FormEvent) {
    event.preventDefault();
    const validation = validateResetWithOtpForm(
      email,
      otp,
      password,
      confirmPassword,
    );
    if (validation === "emailInvalid") {
      setLocalError(t("settings.account.validation.emailInvalid"));
      return;
    }
    if (validation === "otpRequired") {
      setLocalError(t("settings.account.validation.otpRequired"));
      return;
    }
    if (validation === "passwordRequired") {
      setLocalError(t("settings.account.validation.passwordRequired"));
      return;
    }
    if (validation === "passwordTooShort") {
      setLocalError(t("settings.account.validation.passwordTooShort"));
      return;
    }
    if (validation === "passwordNeedsLetterAndDigit") {
      setLocalError(
        t("settings.account.validation.passwordNeedsLetterAndDigit"),
      );
      return;
    }
    if (validation === "passwordMismatch") {
      setLocalError(t("settings.account.validation.passwordMismatch"));
      return;
    }
    setLocalError(null);
    onSubmit(email.trim(), otp.trim(), password);
  }

  return (
    <form className="settings-account" onSubmit={handleSubmit}>
      <div className="settings-stack settings-stack--form">
        <h3 className="settings-subsection__title">
          {t("settings.account.reset.title")}
        </h3>
        <p className="settings-row__hint">{t("settings.account.forgot.otpHint")}</p>
        <label className="settings-field" htmlFor={emailId}>
          <span>{t("settings.account.email")}</span>
          <input
            id={emailId}
            type="email"
            autoComplete="username"
            value={email}
            disabled={busy}
            onChange={(e) => setEmail(e.target.value)}
          />
        </label>
        <label className="settings-field" htmlFor={otpId}>
          <span>{t("settings.account.reset.otp")}</span>
          <input
            id={otpId}
            type="text"
            inputMode="numeric"
            autoComplete="one-time-code"
            value={otp}
            disabled={busy}
            onChange={(e) => setOtp(e.target.value)}
          />
        </label>
        <label className="settings-field" htmlFor={passwordId}>
          <span>{t("settings.account.changePassword.next")}</span>
          <input
            id={passwordId}
            type="password"
            autoComplete="new-password"
            value={password}
            disabled={busy}
            onChange={(e) => setPassword(e.target.value)}
          />
        </label>
        <label className="settings-field" htmlFor={confirmId}>
          <span>{t("settings.account.confirmPassword")}</span>
          <input
            id={confirmId}
            type="password"
            autoComplete="new-password"
            value={confirmPassword}
            disabled={busy}
            onChange={(e) => setConfirmPassword(e.target.value)}
          />
        </label>
        {localError ? (
          <p className="status status--error">{localError}</p>
        ) : null}
        <FeedbackView feedback={feedback} />
        <div className="settings-actions">
          <button
            type="submit"
            className="button--primary button--sm"
            disabled={busy}
          >
            {t("settings.account.reset.submit")}
          </button>
          <button
            type="button"
            className="button--ghost button--sm"
            disabled={busy}
            onClick={onBackToForgot}
          >
            {t("settings.account.reset.backToForgot")}
          </button>
          <button
            type="button"
            className="button--ghost button--sm"
            disabled={busy}
            onClick={onCancel}
          >
            {t("common.cancel")}
          </button>
        </div>
      </div>
    </form>
  );
}

function ChangePasswordForm({
  feedback,
  busy,
  onCancel,
  onSubmit,
}: {
  feedback: Feedback;
  busy: boolean;
  onCancel: () => void;
  onSubmit: (currentPassword: string, newPassword: string) => void;
}) {
  const t = useT();
  const currentId = useId();
  const nextId = useId();
  const confirmId = useId();
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [localError, setLocalError] = useState<string | null>(null);

  function handleSubmit(event: FormEvent) {
    event.preventDefault();
    const validation = validateChangePasswordForm(
      currentPassword,
      newPassword,
      confirmPassword,
    );
    if (validation === "passwordRequired") {
      setLocalError(t("settings.account.validation.passwordRequired"));
      return;
    }
    if (validation === "passwordTooShort") {
      setLocalError(t("settings.account.validation.passwordTooShort"));
      return;
    }
    if (validation === "passwordNeedsLetterAndDigit") {
      setLocalError(
        t("settings.account.validation.passwordNeedsLetterAndDigit"),
      );
      return;
    }
    if (validation === "passwordMismatch") {
      setLocalError(t("settings.account.validation.passwordMismatch"));
      return;
    }
    if (validation === "passwordUnchanged") {
      setLocalError(t("settings.account.validation.passwordUnchanged"));
      return;
    }
    setLocalError(null);
    onSubmit(currentPassword, newPassword);
  }

  return (
    <form className="settings-account" onSubmit={handleSubmit}>
      <div className="settings-stack settings-stack--form">
        <h3 className="settings-subsection__title">
          {t("settings.account.changePassword.title")}
        </h3>
        <label className="settings-field" htmlFor={currentId}>
          <span>{t("settings.account.changePassword.current")}</span>
          <input
            id={currentId}
            type="password"
            autoComplete="current-password"
            value={currentPassword}
            disabled={busy}
            onChange={(e) => setCurrentPassword(e.target.value)}
          />
        </label>
        <label className="settings-field" htmlFor={nextId}>
          <span>{t("settings.account.changePassword.next")}</span>
          <input
            id={nextId}
            type="password"
            autoComplete="new-password"
            value={newPassword}
            disabled={busy}
            onChange={(e) => setNewPassword(e.target.value)}
          />
        </label>
        <label className="settings-field" htmlFor={confirmId}>
          <span>{t("settings.account.confirmPassword")}</span>
          <input
            id={confirmId}
            type="password"
            autoComplete="new-password"
            value={confirmPassword}
            disabled={busy}
            onChange={(e) => setConfirmPassword(e.target.value)}
          />
        </label>
        {localError ? (
          <p className="status status--error">{localError}</p>
        ) : null}
        <FeedbackView feedback={feedback} />
        <div className="settings-actions">
          <button
            type="submit"
            className="button--primary button--sm"
            disabled={busy}
          >
            {t("settings.account.changePassword.submit")}
          </button>
          <button
            type="button"
            className="button--ghost button--sm"
            disabled={busy}
            onClick={onCancel}
          >
            {t("common.cancel")}
          </button>
        </div>
      </div>
    </form>
  );
}
