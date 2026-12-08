import { useState, type FormEvent } from 'react';
import { Link, useNavigate, useSearchParams } from 'react-router-dom';
import { KeyRound, Radar, SunMoon } from 'lucide-react';
import { routeForRole, useAuth, type DemoRole } from '../lib/auth';
import { apiClient, ApiClientError } from '../lib/api';
import { useTheme } from '../lib/theme';
import { Button } from '../components/ui/Button';

type AuthTab = 'signin' | 'passkey' | 'recovery' | 'demo';

export function AuthPage() {
  const { toggleTheme } = useTheme();
  const { login, register, enterDemo } = useAuth();
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();
  const nextPath = searchParams.get('next');

  const [activeTab, setActiveTab] = useState<AuthTab>('signin');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [fullName, setFullName] = useState('');
  const [registerMode, setRegisterMode] = useState(false);
  const [verifyToken, setVerifyToken] = useState('');
  const [needsVerify, setNeedsVerify] = useState(false);
  const [mfaCode, setMfaCode] = useState('');
  const [recoveryCode, setRecoveryCode] = useState('');
  const [resetEmail, setResetEmail] = useState('');
  const [resetToken, setResetToken] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [feedback, setFeedback] = useState<{ tone: 'error' | 'info'; text: string } | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const webAuthnSupported =
    typeof window !== 'undefined' && typeof window.PublicKeyCredential !== 'undefined';

  const handleSignInSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!email.trim() || !password) {
      setFeedback({
        tone: 'error',
        text: 'Enter both email and password to authenticate with RescueMesh AI.',
      });
      return;
    }
    if (registerMode && password.length < 8) {
      setFeedback({
        tone: 'error',
        text: 'Password must be at least 8 characters.',
      });
      return;
    }

    setSubmitting(true);
    setFeedback(null);
    try {
      if (registerMode) {
        const reg = await register(email.trim(), password, fullName.trim() || 'RescueMesh Resident');
        setRegisterMode(false);
        setNeedsVerify(reg.verification_required);
        if (reg.dev_verification_token) {
          setVerifyToken(reg.dev_verification_token);
        }
        setFeedback({
          tone: 'info',
          text: reg.verification_required
            ? 'Account created in Oracle Database. Confirm the verification token below, then sign in.'
            : 'Account created cleanly. Sign in below to continue.',
        });
      } else {
        const authedUser = await login(
          email.trim(),
          password,
          mfaCode.trim() || undefined,
          recoveryCode.trim() || undefined,
        );
        const dest =
          nextPath && nextPath.startsWith('/') ? nextPath : routeForRole(authedUser.role);
        navigate(dest);
      }
    } catch (err) {
      if (err instanceof ApiClientError) {
        if (err.status === 401 && err.message.toLowerCase().includes('mfa')) {
          setActiveTab('passkey');
        }
        setFeedback({
          tone: 'error',
          text: `${err.message}${err.status === 429 ? ' — Account rate-limited.' : ''}`,
        });
      } else {
        setFeedback({
          tone: 'error',
          text: 'Authentication server unreachable. Check network connectivity or launch Demo Mode explicitly.',
        });
      }
    } finally {
      setSubmitting(false);
    }
  };

  const handleVerifyEmail = async () => {
    if (!verifyToken.trim()) {
      setFeedback({ tone: 'error', text: 'Enter the email verification token.' });
      return;
    }
    setSubmitting(true);
    setFeedback(null);
    try {
      await apiClient.verifyEmail(verifyToken.trim());
      setNeedsVerify(false);
      setVerifyToken('');
      setFeedback({ tone: 'info', text: 'Email verified in Oracle Database. You may sign in now.' });
    } catch (err) {
      setFeedback({
        tone: 'error',
        text: err instanceof Error ? err.message : 'Email verification failed',
      });
    } finally {
      setSubmitting(false);
    }
  };

  const handleResetRequest = async (e: FormEvent) => {
    e.preventDefault();
    if (!resetEmail.trim()) {
      setFeedback({ tone: 'error', text: 'Enter your account email to request a reset token.' });
      return;
    }
    setSubmitting(true);
    setFeedback(null);
    try {
      const res = await apiClient.requestPasswordReset(resetEmail.trim());
      if (res.dev_reset_token) {
        setResetToken(res.dev_reset_token);
      }
      setFeedback({
        tone: 'info',
        text: 'If the account exists, a short-lived password reset token has been issued.',
      });
    } catch (err) {
      setFeedback({
        tone: 'error',
        text: err instanceof Error ? err.message : 'Reset request failed',
      });
    } finally {
      setSubmitting(false);
    }
  };

  const handleResetConfirm = async (e: FormEvent) => {
    e.preventDefault();
    if (!resetToken.trim() || newPassword.length < 8) {
      setFeedback({
        tone: 'error',
        text: 'Provide the reset token and a new password of at least 8 characters.',
      });
      return;
    }
    setSubmitting(true);
    setFeedback(null);
    try {
      await apiClient.confirmPasswordReset(resetToken.trim(), newPassword);
      setResetToken('');
      setNewPassword('');
      setActiveTab('signin');
      setFeedback({ tone: 'info', text: 'Password updated cleanly. Sign in with your new password.' });
    } catch (err) {
      setFeedback({
        tone: 'error',
        text: err instanceof Error ? err.message : 'Password reset confirmation failed',
      });
    } finally {
      setSubmitting(false);
    }
  };

  const launchDemo = async (role: DemoRole, path: string) => {
    setSubmitting(true);
    setFeedback(null);
    try {
      await enterDemo(role);
      navigate(path);
    } catch (err) {
      setFeedback({
        tone: 'error',
        text: err instanceof Error ? err.message : 'Unable to start demonstration session.',
      });
    } finally {
      setSubmitting(false);
    }
  };

  const tabs: Array<{ id: AuthTab; label: string }> = [
    { id: 'signin', label: 'Sign In' },
    { id: 'passkey', label: 'MFA & Passkey' },
    { id: 'recovery', label: 'Register & Recovery' },
    { id: 'demo', label: 'Demo Accounts' },
  ];

  return (
    <div className="min-h-screen flex flex-col">
      <header className="bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant px-gutter-lg h-16 flex items-center justify-between">
        <Link to="/" className="flex items-center gap-gutter-sm">
          <span className="w-8 h-8 rounded bg-deep-navy dark:bg-teal flex items-center justify-center text-pure-white">
            <Radar className="w-4 h-4" aria-hidden="true" />
          </span>
          <span className="font-headline text-title-lg">RescueMesh AI</span>
        </Link>
        <div className="flex items-center gap-gutter-md">
          <Link
            to="/"
            className="text-label-lg text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary"
          >
            Back to Public Site
          </Link>
          <Button variant="icon" aria-label="Toggle color theme" onClick={toggleTheme}>
            <SunMoon className="w-4 h-4" aria-hidden="true" />
          </Button>
        </div>
      </header>

      <main className="flex-1 flex items-center justify-center p-gutter-md md:p-gutter-lg">
        <div className="w-full max-w-2xl bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg md:p-gutter-xl flex flex-col gap-gutter-lg">
          <div>
            <h1 className="font-headline text-headline-lg text-light-on-surface dark:text-dark-on-surface">
              Access RescueMesh AI
            </h1>
            <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
              Authenticate with Oracle-backed credentials and Argon2id + MFA, or open the isolated Demonstration Sandbox.
            </p>
          </div>

          <div
            role="tablist"
            aria-label="Authentication methods"
            className="flex flex-wrap items-center gap-gutter-md border-b border-light-outline-variant dark:border-dark-outline-variant"
          >
            {tabs.map((tab) => {
              const selected = activeTab === tab.id;
              return (
                <button
                  key={tab.id}
                  role="tab"
                  type="button"
                  aria-selected={selected}
                  onClick={() => {
                    setActiveTab(tab.id);
                    setRegisterMode(false);
                    setFeedback(null);
                  }}
                  className={
                    selected
                      ? 'py-2.5 border-b-2 border-light-primary dark:border-dark-primary text-light-primary dark:text-dark-primary text-label-lg'
                      : 'py-2.5 border-b-2 border-transparent text-light-on-surface-variant dark:text-dark-on-surface-variant text-label-lg'
                  }
                >
                  {tab.label}
                </button>
              );
            })}
          </div>

          {/* Panel 1: Standard Sign In & Registration */}
          {activeTab === 'signin' ? (
            <div role="tabpanel" className="flex flex-col gap-gutter-md">
              <form className="flex flex-col gap-gutter-md" onSubmit={handleSignInSubmit}>
                {registerMode ? (
                  <div>
                    <label
                      htmlFor="full-name"
                      className="block text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1"
                    >
                      Full Name
                    </label>
                    <input
                      id="full-name"
                      type="text"
                      value={fullName}
                      onChange={(e) => setFullName(e.target.value)}
                      placeholder="Maya Lin"
                      className="w-full rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface text-light-on-surface dark:text-dark-on-surface px-3 py-2 text-body-md"
                    />
                  </div>
                ) : null}

                <div>
                  <label
                    htmlFor="email"
                    className="block text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1"
                  >
                    Work or Resident Email
                  </label>
                  <input
                    id="email"
                    type="email"
                    autoComplete="email"
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                    placeholder="operator@agency.example"
                    className="w-full rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface text-light-on-surface dark:text-dark-on-surface px-3 py-2 text-body-md"
                  />
                </div>

                <div>
                  <div className="flex items-center justify-between mb-1">
                    <label
                      htmlFor="password"
                      className="block text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant"
                    >
                      Password
                    </label>
                    <button
                      type="button"
                      onClick={() => setActiveTab('recovery')}
                      className="text-label-md text-light-primary dark:text-dark-primary hover:underline"
                    >
                      Forgot password?
                    </button>
                  </div>
                  <input
                    id="password"
                    type="password"
                    autoComplete={registerMode ? 'new-password' : 'current-password'}
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    placeholder="Enter password"
                    className="w-full rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface text-light-on-surface dark:text-dark-on-surface px-3 py-2 text-body-md"
                  />
                </div>

                {!registerMode && mfaCode ? (
                  <p className="font-mono text-label-md text-light-primary dark:text-dark-primary">
                    MFA TOTP code attached cleanly for login verification.
                  </p>
                ) : null}

                {feedback ? (
                  <p
                    role="alert"
                    className={
                      feedback.tone === 'error'
                        ? 'text-label-md text-on-critical-container bg-critical-container px-3 py-2 rounded'
                        : 'text-label-md text-on-safe-container bg-safe-container px-3 py-2 rounded'
                    }
                  >
                    {feedback.text}
                  </p>
                ) : null}

                <div className="flex flex-wrap gap-gutter-sm">
                  <Button type="submit" disabled={submitting} className="flex-1 py-2.5">
                    {submitting
                      ? 'Authenticating...'
                      : registerMode
                        ? 'Create Resident Account'
                        : 'Sign In to Workspace'}
                  </Button>
                  <Button
                    type="button"
                    variant="secondary"
                    onClick={() => {
                      setRegisterMode((prev) => !prev);
                      setFeedback(null);
                    }}
                  >
                    {registerMode ? 'Use Existing Account' : 'Register Resident'}
                  </Button>
                </div>
              </form>

              {needsVerify ? (
                <div className="p-gutter-md rounded border border-teal bg-light-surface dark:bg-dark-surface flex flex-col gap-gutter-sm">
                  <label htmlFor="verify-token" className="text-label-lg">
                    Verify Email Token
                  </label>
                  <div className="flex gap-gutter-sm">
                    <input
                      id="verify-token"
                      type="text"
                      value={verifyToken}
                      onChange={(e) => setVerifyToken(e.target.value)}
                      placeholder="Paste rm_ver_... token"
                      className="flex-1 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container-low px-3 py-2 font-mono text-mono-md"
                    />
                    <Button type="button" disabled={submitting} onClick={handleVerifyEmail}>
                      Verify Email
                    </Button>
                  </div>
                </div>
              ) : null}
            </div>
          ) : null}

          {/* Panel 2: MFA & Passkey */}
          {activeTab === 'passkey' ? (
            <div role="tabpanel" className="flex flex-col gap-gutter-md">
              <div className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface flex items-center justify-between gap-gutter-md">
                <div>
                  <h2 className="text-title-md">WebAuthn Hardware Passkey</h2>
                  <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    {webAuthnSupported
                      ? 'WebAuthn API detected. Sign in with password first and enrol your passkey inside your Profile Security settings.'
                      : 'WebAuthn hardware passkeys require a secure HTTPS/localhost browser context.'}
                  </p>
                </div>
                <Button
                  type="button"
                  variant="secondary"
                  disabled={!webAuthnSupported}
                  title="Sign in with password and enrol WebAuthn inside Profile Security"
                  className="shrink-0"
                  onClick={() => setActiveTab('signin')}
                >
                  <KeyRound className="w-4 h-4" aria-hidden="true" />
                  Sign In First
                </Button>
              </div>
              <div>
                <label
                  htmlFor="mfa-code"
                  className="block text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1"
                >
                  6-Digit Authenticator Code (TOTP MFA)
                </label>
                <div className="flex gap-gutter-sm">
                  <input
                    id="mfa-code"
                    type="text"
                    inputMode="numeric"
                    value={mfaCode}
                    onChange={(e) => setMfaCode(e.target.value)}
                    placeholder="000000"
                    className="flex-1 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 font-mono text-mono-md"
                  />
                </div>
              </div>
              <div>
                <label
                  htmlFor="recovery-code"
                  className="block text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1"
                >
                  Or Single-Use Recovery Code
                </label>
                <input
                  id="recovery-code"
                  type="text"
                  value={recoveryCode}
                  onChange={(e) => setRecoveryCode(e.target.value)}
                  placeholder="Optional backup code"
                  className="w-full rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 font-mono text-mono-md"
                />
              </div>
              <Button type="button" onClick={() => setActiveTab('signin')}>
                Continue to Sign In with MFA
              </Button>
            </div>
          ) : null}

          {/* Panel 3: Register & Recovery */}
          {activeTab === 'recovery' ? (
            <div role="tabpanel" className="flex flex-col gap-gutter-md">
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-gutter-sm">
                <button
                  type="button"
                  onClick={() => {
                    setRegisterMode(true);
                    setActiveTab('signin');
                    setFeedback(null);
                  }}
                  className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant text-left hover:border-teal"
                >
                  <p className="text-label-lg">Create Resident Account</p>
                  <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Argon2id hashing &amp; verification token
                  </p>
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setNeedsVerify(true);
                    setActiveTab('signin');
                    setFeedback(null);
                  }}
                  className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant text-left hover:border-teal"
                >
                  <p className="text-label-lg">Enter Email Verification Token</p>
                  <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Complete unverified registration
                  </p>
                </button>
              </div>

              <form
                onSubmit={handleResetRequest}
                className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant flex flex-col gap-gutter-sm"
              >
                <h2 className="text-title-md">Password Reset Request</h2>
                <div className="flex gap-gutter-sm">
                  <input
                    type="email"
                    aria-label="Reset email"
                    value={resetEmail}
                    onChange={(e) => setResetEmail(e.target.value)}
                    placeholder="Account email"
                    className="flex-1 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 text-body-md"
                  />
                  <Button type="submit" variant="secondary" disabled={submitting}>
                    Request Reset
                  </Button>
                </div>
              </form>

              <form
                onSubmit={handleResetConfirm}
                className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant flex flex-col gap-gutter-sm"
              >
                <h2 className="text-title-md">Confirm Password Reset</h2>
                <input
                  type="text"
                  aria-label="Reset token"
                  value={resetToken}
                  onChange={(e) => setResetToken(e.target.value)}
                  placeholder="Reset token (rm_rst_...)"
                  className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 font-mono text-mono-md"
                />
                <div className="flex gap-gutter-sm">
                  <input
                    type="password"
                    aria-label="New password"
                    value={newPassword}
                    onChange={(e) => setNewPassword(e.target.value)}
                    placeholder="New password (min 8 chars)"
                    className="flex-1 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 text-body-md"
                  />
                  <Button type="submit" disabled={submitting}>
                    Update Password
                  </Button>
                </div>
              </form>

              {feedback ? (
                <p
                  role="alert"
                  className={
                    feedback.tone === 'error'
                      ? 'text-label-md text-on-critical-container bg-critical-container px-3 py-2 rounded'
                      : 'text-label-md text-on-safe-container bg-safe-container px-3 py-2 rounded'
                  }
                >
                  {feedback.text}
                </p>
              ) : null}
            </div>
          ) : null}

          {/* Panel 4: Demonstration Account Selection */}
          {activeTab === 'demo' ? (
            <div role="tabpanel" className="flex flex-col gap-gutter-sm">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Server-issued, short-lived, isolated sandboxes — never mixed with production Oracle records.
                </p>
                <Link to="/demo" className="text-label-md text-light-primary dark:text-dark-primary hover:underline">
                  Open 8-Step Explore Demo
                </Link>
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-gutter-sm">
                <button
                  type="button"
                  disabled={submitting}
                  onClick={() => void launchDemo('demo_resident', '/resident')}
                  className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant hover:border-teal flex flex-col gap-1 text-left"
                >
                  <span className="text-label-lg text-light-primary dark:text-dark-primary">
                    Resident Demo
                  </span>
                  <span className="font-mono text-label-md">resident@demo.rescuemesh.ai</span>
                  <span className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Alerts, shelters &amp; checklist
                  </span>
                </button>
                <button
                  type="button"
                  disabled={submitting}
                  onClick={() => void launchDemo('demo_coordinator', '/coordinator')}
                  className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant hover:border-teal flex flex-col gap-1 text-left"
                >
                  <span className="text-label-lg text-light-primary dark:text-dark-primary">
                    Coordinator Demo
                  </span>
                  <span className="font-mono text-label-md">coordinator@demo.rescuemesh.ai</span>
                  <span className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Dispatch &amp; AI approvals
                  </span>
                </button>
                <button
                  type="button"
                  disabled={submitting}
                  onClick={() => void launchDemo('demo_administrator', '/admin')}
                  className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant hover:border-teal flex flex-col gap-1 text-left"
                >
                  <span className="text-label-lg text-light-primary dark:text-dark-primary">
                    Admin Demo
                  </span>
                  <span className="font-mono text-label-md">admin@demo.rescuemesh.ai</span>
                  <span className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    RBAC, logs &amp; API health
                  </span>
                </button>
              </div>
            </div>
          ) : null}

          <div className="pt-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-sm">
            <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Or evaluate with isolated fixtures:
            </span>
            <div className="flex flex-wrap items-center gap-gutter-sm">
              <button
                type="button"
                onClick={() => launchDemo('demo_resident', '/resident')}
                className="text-label-md text-light-primary dark:text-dark-primary hover:underline"
              >
                Resident Demo
              </button>
              <button
                type="button"
                onClick={() => launchDemo('demo_coordinator', '/coordinator')}
                className="text-label-md text-light-primary dark:text-dark-primary hover:underline"
              >
                Coordinator Demo
              </button>
              <button
                type="button"
                onClick={() => launchDemo('demo_administrator', '/admin')}
                className="text-label-md text-light-primary dark:text-dark-primary hover:underline"
              >
                Admin Demo
              </button>
            </div>
          </div>
        </div>
      </main>
    </div>
  );
}
