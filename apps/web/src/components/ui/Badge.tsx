import type { ReactNode } from 'react';

export type BadgeTone = 'critical' | 'high' | 'warning' | 'safe' | 'neutral';

interface BadgeProps {
  tone?: BadgeTone;
  icon?: ReactNode;
  children: ReactNode;
  className?: string;
}

const TONE_CLASSES: Record<BadgeTone, string> = {
  critical: 'bg-critical-container text-on-critical-container',
  high: 'bg-high-severity-container text-on-high-severity-container',
  warning: 'bg-warning-container text-on-warning-container',
  safe: 'bg-safe-container text-on-safe-container',
  neutral:
    'bg-light-secondary-container dark:bg-dark-secondary-container text-light-on-secondary-container dark:text-dark-on-secondary-container',
};

export function Badge({ tone = 'neutral', icon, children, className = '' }: BadgeProps) {
  return (
    <span
      className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-sm text-label-md ${TONE_CLASSES[tone]} ${className}`.trim()}
    >
      {icon}
      {children}
    </span>
  );
}
