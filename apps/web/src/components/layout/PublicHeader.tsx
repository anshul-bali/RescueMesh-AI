import { Link } from 'react-router-dom';
import { ArrowRight, Radar, SunMoon } from 'lucide-react';
import { useTheme } from '../../lib/theme';
import { Button } from '../ui/Button';

export function PublicHeader() {
  const { toggleTheme } = useTheme();

  return (
    <header className="sticky top-0 z-30 bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant">
      <div className="max-w-7xl mx-auto px-gutter-md md:px-gutter-lg h-16 flex items-center justify-between gap-gutter-md">
        <Link
          to="/"
          className="flex items-center gap-gutter-sm shrink-0 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-teal rounded"
        >
          <span className="w-8 h-8 rounded bg-deep-navy dark:bg-teal flex items-center justify-center text-pure-white">
            <Radar className="w-4 h-4" aria-hidden="true" />
          </span>
          <span className="font-headline text-title-lg text-light-on-surface dark:text-dark-on-surface">
            RescueMesh AI
          </span>
        </Link>

        <nav aria-label="Primary navigation" className="hidden md:flex items-center gap-gutter-lg">
          <a
            href="#top"
            className="text-label-lg text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary transition-colors duration-state-change"
          >
            Platform
          </a>
          <a
            href="#ai-architecture"
            className="text-label-lg text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary transition-colors duration-state-change"
          >
            AI Architecture
          </a>
          <a
            href="#security"
            className="text-label-lg text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary transition-colors duration-state-change"
          >
            Security
          </a>
          <Link
            to="/status"
            className="text-label-lg text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary transition-colors duration-state-change"
          >
            Documentation
          </Link>
          <Link
            to="/status"
            className="text-label-lg text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary transition-colors duration-state-change"
          >
            System Status
          </Link>
        </nav>

        <div className="flex items-center gap-gutter-sm shrink-0">
          <Button variant="icon" aria-label="Toggle color theme" onClick={toggleTheme}>
            <SunMoon className="w-4 h-4" aria-hidden="true" />
          </Button>
          <Link
            to="/auth"
            className="hidden sm:inline-flex items-center justify-center px-gutter-md py-2 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container text-light-on-surface dark:text-dark-on-surface hover:bg-light-surface-container transition-colors duration-state-change"
          >
            <span className="text-label-lg">Sign In</span>
          </Link>
          <a
            href="#demo-roles"
            className="inline-flex items-center justify-center gap-gutter-xs px-gutter-md py-2 rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary hover:bg-deep-navy transition-colors duration-state-change"
          >
            <span className="text-label-lg">Explore Demo</span>
            <ArrowRight className="w-4 h-4" aria-hidden="true" />
          </a>
        </div>
      </div>
    </header>
  );
}
