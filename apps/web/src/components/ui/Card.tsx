import type { ReactNode } from 'react';

interface CardProps {
  children: ReactNode;
  className?: string;
  highlighted?: boolean;
}

export function Card({ children, className = '', highlighted = false }: CardProps) {
  const borderClass = highlighted
    ? 'border-teal'
    : 'border-light-outline-variant dark:border-dark-outline-variant';

  return (
    <article
      data-component-type="card"
      data-component-variant="elevated"
      className={`bg-light-surface-container-low dark:bg-dark-surface-container-low border ${borderClass} rounded-md ${className}`.trim()}
    >
      {children}
    </article>
  );
}

interface MetricCardProps {
  label: string;
  value: string;
  icon: ReactNode;
  footer: ReactNode;
}

export function MetricCard({ label, value, icon, footer }: MetricCardProps) {
  return (
    <Card className="p-gutter-md flex flex-col justify-between gap-2">
      <div className="flex items-center justify-between">
        <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">{label}</span>
        {icon}
      </div>
      <p className="font-headline text-headline-lg text-light-on-surface dark:text-dark-on-surface tabular-nums">
        {value}
      </p>
      {footer}
    </Card>
  );
}
