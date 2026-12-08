import { Link, useNavigate } from 'react-router-dom';
import { FlaskConical, ShieldCheck } from 'lucide-react';
import { Alert } from '../ui/Alert';
import { useAuth } from '../../lib/auth';

interface DemoBannerProps {
  message: string;
  roleLabel: string;
  switchTo?: string;
}

export function DemoBanner({ message, roleLabel, switchTo = '/auth' }: DemoBannerProps) {
  const { user, isDemoMode, exitDemo, logout } = useAuth();
  const navigate = useNavigate();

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
