import { useState, type FormEvent } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { KeyRound, Radar, SunMoon } from 'lucide-react';
import { useAuth, type UserRole } from '../lib/auth';
import { useTheme } from '../lib/theme';
import { Button } from '../components/ui/Button';

type AuthTab = 'signin' | 'passkey' | 'recovery' | 'demo';

export function AuthPage() {
  const { toggleTheme } = useTheme();
  const { login, register, setDemoRole } = useAuth();
  const navigate = useNavigate();

  const [activeTab, setActiveTab] = useState<AuthTab>('signin');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [fullName, setFullName] = useState('');
  const [registerMode, setRegisterMode] = useState(false);
  const [mfaCode, setMfaCode] = useState('');
  const [feedback, setFeedback] = useState<{ tone: 'error' | 'info'; text: string } | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSignInSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!email.trim() || !password) {
      setFeedback({ tone: 'error', text: 'Enter both email and password to authenticate with the Axum API.' });
      return;
    }

    setSubmitting(true);
    setFeedback(null);
    try {
      const authedUser = registerMode
        ? await register(email.trim(), password, fullName.trim() || 'RescueMesh Operator', 'resident')
        : await login(email.trim(), password);

      const destination =
        authedUser.role === 'admin'
          ? '/admin'
          : authedUser.role === 'coordinator'
            ? '/coordinator'
            : '/resident';
      navigate(destination);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Authentication service unreachable';
      setFeedback({
        tone: 'error',
        text: `Oracle Auth API unavailable (${msg}). You can still evaluate any role via the Demo Accounts below.`,
      });
    } finally {
      setSubmitting(false);
    }
  };

  const launchDemo = (role: UserRole, path: string) => {
    setDemoRole(role);
    navigate(path);
  };

  const tabs: Array<{ id: AuthTab; label: string }> = [
    { id: 'signin', label: 'Sign In' },
    { id: 'passkey', label: 'Passkey & MFA' },
    { id: 'recovery', label: 'Register & Recovery' },
    { id: 'demo', label: 'Demo Accounts' },
  ];

  return (
    <div className="min-h-screen flex flex-col">
      {/* Minimal Auth Header */}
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
              Sign in with enterprise credentials, passkey/MFA, or launch the Synthetic Demonstration Environment.
            </p>
          </div>

          {/* Auth Mode Tabs */}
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

          {/* Panel 1: Standard Sign In */}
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
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    placeholder="Enter password"
                    className="w-full rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface text-light-on-surface dark:text-dark-on-surface px-3 py-2 text-body-md"
                  />
                </div>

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

                <Button type="submit" disabled={submitting} className="w-full py-2.5">
                  {submitting
                    ? 'Connecting to Oracle Auth...'
                    : registerMode
                      ? 'Create Account & Sign In'
                      : 'Sign In to Workspace'}
                </Button>
              </form>
            </div>
          ) : null}

          {/* Panel 2: Passkey & MFA */}
          {activeTab === 'passkey' ? (
            <div role="tabpanel" className="flex flex-col gap-gutter-md">
              <div className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface flex items-center justify-between gap-gutter-md">
                <div>
                  <h2 className="text-title-md">WebAuthn Passkey Sign-In</h2>
                  <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Hardware key or biometric verification for zero-trust access.
                  </p>
                </div>
                <Button
                  type="button"
                  className="shrink-0"
                  onClick={() =>
                    setFeedback({
                      tone: 'info',
                      text: 'WebAuthn challenge endpoint awaits Oracle DB session store configuration.',
                    })
                  }
                >
                  <KeyRound className="w-4 h-4" aria-hidden="true" />
                  Use Passkey
                </Button>
              </div>
              <div>
                <label
                  htmlFor="mfa-code"
                  className="block text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1"
                >
                  6-Digit Authenticator Code (MFA)
                </label>
                <div className="flex gap-gutter-sm">
                  <input
                    id="mfa-code"
                    type="text"
                    value={mfaCode}
                    onChange={(e) => setMfaCode(e.target.value)}
                    placeholder="000 000"
                    className="flex-1 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 font-mono text-mono-md"
                  />
                  <Button
                    variant="secondary"
                    type="button"
                    onClick={() =>
                      setFeedback({
                        tone: 'info',
                        text: mfaCode.trim()
                          ? 'TOTP verification connects to Oracle user MFA secrets once enrolled.'
                          : 'Enter a 6-digit authenticator code first.',
                      })
                    }
                  >
                    Verify MFA
                  </Button>
                </div>
              </div>
              {feedback ? (
                <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  {feedback.text}
                </p>
              ) : null}
            </div>
          ) : null}

          {/* Panel 3: Register & Recovery */}
          {activeTab === 'recovery' ? (
            <div role="tabpanel" className="flex flex-col gap-gutter-sm">
              <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Select an account lifecycle workflow:
              </p>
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
                    Email verification required
                  </p>
                </button>
                <button
                  type="button"
                  onClick={() =>
                    setFeedback({
                      tone: 'info',
                      text: 'Session revocation is enforced via RM_SESSIONS in Oracle Database.',
                    })
                  }
                  className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant text-left hover:border-teal"
                >
                  <p className="text-label-lg">Account Recovery &amp; Sessions</p>
                  <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Revoke active devices
                  </p>
                </button>
              </div>
              {feedback ? (
                <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-2">
                  {feedback.text}
                </p>
              ) : null}
            </div>
          ) : null}

          {/* Panel 4: Demonstration Account Selection */}
          {activeTab === 'demo' ? (
            <div role="tabpanel" className="flex flex-col gap-gutter-sm">
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-gutter-sm">
                <button
                  type="button"
                  onClick={() => launchDemo('resident', '/resident')}
                  className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant hover:border-teal flex flex-col gap-1 text-left"
                >
                  <span className="text-label-lg text-light-primary dark:text-dark-primary">Resident Demo</span>
                  <span className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Alerts, shelters &amp; checklist
                  </span>
                </button>
                <button
                  type="button"
                  onClick={() => launchDemo('coordinator', '/coordinator')}
                  className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant hover:border-teal flex flex-col gap-1 text-left"
                >
                  <span className="text-label-lg text-light-primary dark:text-dark-primary">Coordinator Demo</span>
                  <span className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Dispatch &amp; AI approvals
                  </span>
                </button>
                <button
                  type="button"
                  onClick={() => launchDemo('admin', '/admin')}
                  className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant hover:border-teal flex flex-col gap-1 text-left"
                >
                  <span className="text-label-lg text-light-primary dark:text-dark-primary">Admin Demo</span>
                  <span className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    RBAC, logs &amp; API health
                  </span>
                </button>
              </div>
            </div>
          ) : null}

          {/* Quick Demo Bar always visible */}
          <div className="pt-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-sm">
            <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Evaluating the platform?
            </span>
            <div className="flex flex-wrap items-center gap-gutter-sm">
              <Link to="/resident" className="text-label-md text-light-primary dark:text-dark-primary hover:underline">
                Resident Demo
              </Link>
              <Link to="/coordinator" className="text-label-md text-light-primary dark:text-dark-primary hover:underline">
                Coordinator Demo
              </Link>
              <Link to="/admin" className="text-label-md text-light-primary dark:text-dark-primary hover:underline">
                Admin Demo
              </Link>
            </div>
          </div>
        </div>
      </main>
    </div>
  );
}
