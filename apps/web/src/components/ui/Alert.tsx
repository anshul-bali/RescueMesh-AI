import type { ReactNode } from 'react';

export type AlertVariant = 'info' | 'critical';

interface AlertProps {
  variant?: AlertVariant;
  icon?: ReactNode;
  children: ReactNode;
  actions?: ReactNode;
  className?: string;
}

export function Alert({ variant = 'info', icon, children, actions, className = '' }: AlertProps) {
  const variantClasses =
    variant === 'critical'
      ? 'px-gutter-md py-3 rounded border border-critical-red bg-critical-container text-on-critical-container flex flex-wrap items-center justify-between gap-gutter-md'
      : 'px-gutter-md py-2 bg-deep-navy text-dark-on-surface border-b border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-sm';

  return (
    <div
      role="alert"
      data-component-type="alert"
      data-component-variant={variant}
      className={`${variantClasses} ${className}`.trim()}
    >
      <div className="flex items-center gap-gutter-sm">
        {icon}
        <div className="flex-1">{children}</div>
      </div>
      {actions ? <div className="flex items-center gap-gutter-md">{actions}</div> : null}
    </div>
  );
}
