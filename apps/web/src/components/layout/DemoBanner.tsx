import { Link } from 'react-router-dom';
import { FlaskConical } from 'lucide-react';
import { Alert } from '../ui/Alert';

interface DemoBannerProps {
  message: string;
  roleLabel: string;
  switchTo?: string;
}

export function DemoBanner({ message, roleLabel, switchTo = '/auth' }: DemoBannerProps) {
  return (
    <Alert
      variant="info"
      icon={<FlaskConical className="w-4 h-4 text-teal shrink-0" aria-hidden="true" />}
      actions={
        <>
          <span className="font-mono text-label-md text-dark-on-surface-variant tabular-nums">{roleLabel}</span>
          <Link to={switchTo} className="text-label-md text-teal hover:underline">
            Switch Role
          </Link>
        </>
      }
    >
      <span className="text-label-md">{message}</span>
    </Alert>
  );
}
