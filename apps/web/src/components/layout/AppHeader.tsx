import type { ReactNode } from 'react';
import { Radio, SunMoon, WifiOff } from 'lucide-react';
import { useTheme } from '../../lib/theme';
import { useRealtime } from '../../lib/realtime';
import { useAuth } from '../../lib/auth';
import { DEMO_TIMESTAMP_UTC } from '../../data/syntheticDemo';
import { Button } from '../ui/Button';

interface AppHeaderProps {
  title: string;
  subtitle: string;
  rightControls?: ReactNode;
  showTimestamp?: boolean;
}

export function AppHeader({ title, subtitle, rightControls, showTimestamp = true }: AppHeaderProps) {
  const { toggleTheme } = useTheme();
  const { status, isOnline } = useRealtime();
  const { isDemoMode, user } = useAuth();

  const liveUtc = user
    ? `${new Date().toISOString().slice(0, 16).replace('T', ' ')} UTC`
    : DEMO_TIMESTAMP_UTC;

  return (
    <header className="bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant px-gutter-lg py-3 flex flex-wrap items-center justify-between gap-gutter-md">
      <div>
        <h1 className="font-headline text-headline-md text-light-on-surface dark:text-dark-on-surface">
          {title}
        </h1>
        <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
          {subtitle}
        </p>
      </div>

      <div className="flex flex-wrap items-center gap-gutter-sm">
        {rightControls}
        {!isOnline || status === 'offline' ? (
          <span
            role="status"
            aria-live="polite"
            className="inline-flex items-center gap-1.5 font-mono text-label-md px-2.5 py-1 rounded bg-critical-container text-on-critical-container"
          >
            <WifiOff className="w-3.5 h-3.5" aria-hidden="true" />
            Offline
          </span>
        ) : user ? (
          <span
            role="status"
            aria-live="polite"
            className={`inline-flex items-center gap-1.5 font-mono text-label-md px-2.5 py-1 rounded ${
              status === 'connected'
                ? 'bg-safe-container text-on-safe-container'
                : 'bg-warning-container text-on-warning-container'
            }`}
          >
            <Radio className="w-3.5 h-3.5" aria-hidden="true" />
            {status === 'connected' ? 'Live SSE' : 'Reconnecting SSE...'}
          </span>
        ) : isDemoMode ? (
          <span className="font-mono text-label-md px-2.5 py-1 rounded bg-light-secondary-container dark:bg-dark-secondary-container text-light-on-secondary-container dark:text-dark-on-secondary-container">
            Demo Fixtures
          </span>
        ) : null}

        {showTimestamp ? (
          <span className="font-mono text-mono-md px-3 py-1.5 rounded bg-light-surface-container dark:bg-dark-surface-container text-light-on-surface dark:text-dark-on-surface tabular-nums">
            {liveUtc}
          </span>
        ) : null}
        <Button variant="icon" aria-label="Toggle color theme" onClick={toggleTheme}>
          <SunMoon className="w-4 h-4" aria-hidden="true" />
        </Button>
      </div>
    </header>
  );
}
