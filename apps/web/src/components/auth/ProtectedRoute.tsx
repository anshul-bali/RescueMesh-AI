import type { ReactNode } from 'react';
import { Link, Navigate, useLocation } from 'react-router-dom';
import { ShieldAlert } from 'lucide-react';
import { routeForRole, useAuth } from '../../lib/auth';
import type { UserRole } from '../../lib/api';
import { Card } from '../ui/Card';

interface ProtectedRouteProps {
  allowedRoles: UserRole[];
  children: ReactNode;
}

export function ProtectedRoute({ allowedRoles, children }: ProtectedRouteProps) {
  const { isHydrating, activeRole, user, isDemoMode } = useAuth();
  const location = useLocation();

  if (isHydrating) {
    return (
      <div
        role="status"
        aria-live="polite"
        className="min-h-screen flex items-center justify-center p-gutter-lg text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant"
      >
        Verifying authenticated session...
      </div>
    );
  }

  if (!activeRole) {
    return <Navigate to={`/auth?next=${encodeURIComponent(location.pathname)}`} replace />;
  }

  if (!allowedRoles.includes(activeRole)) {
    const home = routeForRole(activeRole);
    return (
      <main className="min-h-screen flex items-center justify-center p-gutter-lg">
        <Card className="max-w-lg w-full p-gutter-xl flex flex-col gap-gutter-md">
          <div className="flex items-center gap-gutter-sm text-critical-red">
            <ShieldAlert className="w-6 h-6" aria-hidden="true" />
            <h1 className="font-headline text-headline-md text-light-on-surface dark:text-dark-on-surface">
              Permission Required (403)
            </h1>
          </div>
          <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Your current role (<span className="font-mono">{activeRole}</span>
            {user ? ` • ${user.email}` : isDemoMode ? ' • Demo Sandbox' : ''}) is not authorised to access{' '}
            <span className="font-mono">{location.pathname}</span>.
          </p>
          <div className="flex flex-wrap gap-gutter-sm pt-2">
            <Link
              to={home}
              className="px-gutter-md py-2 rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg"
            >
              Go to My Workspace
            </Link>
            <Link
              to="/auth"
              className="px-gutter-md py-2 rounded border border-light-outline-variant dark:border-dark-outline-variant text-label-lg"
            >
              Switch Account
            </Link>
          </div>
        </Card>
      </main>
    );
  }

  return <>{children}</>;
}
