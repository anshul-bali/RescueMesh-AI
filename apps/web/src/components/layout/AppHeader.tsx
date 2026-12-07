import type { ReactNode } from 'react';
import { SunMoon } from 'lucide-react';
import { useTheme } from '../../lib/theme';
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

  return (
    <header className="bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant px-gutter-lg py-3 flex flex-wrap items-center justify-between gap-gutter-md">
      <div>
        <h1 className="font-headline text-headline-md text-light-on-surface dark:text-dark-on-surface">{title}</h1>
        <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">{subtitle}</p>
      </div>

      <div className="flex flex-wrap items-center gap-gutter-sm">
        {rightControls}
        {showTimestamp ? (
          <span className="font-mono text-mono-md px-3 py-1.5 rounded bg-light-surface-container dark:bg-dark-surface-container text-light-on-surface dark:text-dark-on-surface tabular-nums">
            {DEMO_TIMESTAMP_UTC}
          </span>
        ) : null}
        <Button variant="icon" aria-label="Toggle color theme" onClick={toggleTheme}>
          <SunMoon className="w-4 h-4" aria-hidden="true" />
        </Button>
      </div>
    </header>
  );
}
