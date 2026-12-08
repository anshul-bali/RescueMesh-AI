import { Link, useNavigate } from 'react-router-dom';
import { FlaskConical, ShieldCheck } from 'lucide-react';
import { Alert } from '../ui/Alert';
import { routeForRole, useAuth, type DemoRole } from '../../lib/auth';

interface DemoBannerProps {
  message: string;
  roleLabel: string;
  switchTo?: string;
}

export function DemoBanner({ message, roleLabel, switchTo = '/auth' }: DemoBannerProps) {
  const { user, isDemoMode, isServerDemoSession, demoMeta, enterDemo, exitDemo, logout } = useAuth();
  const navigate = useNavigate();

  const handleSwitchDemoRole = async (role: DemoRole) => {
    try {
      const res = await enterDemo(role, false);
      navigate(routeForRole(res.user.role));
    } catch {
      navigate('/demo');
    }
  };

  if (user && isServerDemoSession) {
    return (
      <div
        role="status"
        aria-label="Demonstration Environment Banner"
        className="px-gutter-md py-2.5 bg-deep-navy text-dark-on-surface border-b-2 border-warning-amber flex flex-wrap items-center justify-between gap-gutter-sm"
      >
        <div className="flex flex-wrap items-center gap-gutter-sm">
          <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded bg-warning-container text-on-warning-container font-mono text-label-md font-bold tracking-wide">
            <FlaskConical className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
            DEMO ENVIRONMENT
          </span>
          <span className="text-label-md">
            Synthetic Visitor Sandbox ({user.organisation_id}) • {user.email}
            {demoMeta?.expiresAt ? ` • Expires ${demoMeta.expiresAt.slice(11, 16)} UTC` : ''}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-gutter-sm">
          <div className="flex items-center gap-1 font-mono text-label-md">
            <button
              type="button"
              onClick={() => void handleSwitchDemoRole('demo_resident')}
              className={`px-2 py-0.5 rounded border ${
                user.role === 'demo_resident'
                  ? 'border-teal text-teal'
                  : 'border-dark-outline-variant text-dark-on-surface-variant hover:text-dark-on-surface'
              }`}
            >
              Resident
            </button>
            <button
              type="button"
              onClick={() => void handleSwitchDemoRole('demo_coordinator')}
              className={`px-2 py-0.5 rounded border ${
                user.role === 'demo_coordinator'
                  ? 'border-teal text-teal'
                  : 'border-dark-outline-variant text-dark-on-surface-variant hover:text-dark-on-surface'
              }`}
            >
              Coordinator
            </button>
            <button
              type="button"
              onClick={() => void handleSwitchDemoRole('demo_administrator')}
              className={`px-2 py-0.5 rounded border ${
                user.role === 'demo_administrator'
                  ? 'border-teal text-teal'
                  : 'border-dark-outline-variant text-dark-on-surface-variant hover:text-dark-on-surface'
              }`}
            >
              Admin
            </button>
          </div>
          <Link to="/demo" className="text-label-md text-teal hover:underline">
            Scenario Console
          </Link>
          <button
            type="button"
            onClick={() => {
              navigate('/demo', { replace: true });
              void logout();
            }}
            className="text-label-md text-dark-on-surface-variant hover:text-dark-on-surface hover:underline"
          >
            End Demo
          </button>
        </div>
      </div>
    );
  }

  if (user && !isDemoMode) {
    return (
      <div
        role="status"
        className="px-gutter-md py-2 bg-deep-navy text-dark-on-surface border-b border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-sm"
      >
        <div className="flex items-center gap-gutter-sm">
          <ShieldCheck className="w-4 h-4 text-safe-green shrink-0" aria-hidden="true" />
          <span className="text-label-md">
            Oracle-Backed Authenticated Session • {user.full_name} ({user.email})
          </span>
        </div>
        <div className="flex items-center gap-gutter-md">
          <span className="font-mono text-label-md text-dark-on-surface-variant uppercase">
            ROLE: {user.role}
          </span>
          <button
            type="button"
            onClick={() => {
              navigate('/auth', { replace: true });
              void logout();
            }}
            className="text-label-md text-teal hover:underline"
          >
            Sign Out
          </button>
        </div>
      </div>
    );
  }

  return (
    <Alert
      variant="info"
      icon={<FlaskConical className="w-4 h-4 text-teal shrink-0" aria-hidden="true" />}
      actions={
        <>
          <span className="font-mono text-label-md text-dark-on-surface-variant tabular-nums">
            {roleLabel}
          </span>
          <Link
            to={switchTo}
            onClick={() => exitDemo()}
            className="text-label-md text-teal hover:underline"
          >
            Sign In / Exit Demo
          </Link>
        </>
      }
    >
      <span className="text-label-md">{message}</span>
    </Alert>
  );
}
