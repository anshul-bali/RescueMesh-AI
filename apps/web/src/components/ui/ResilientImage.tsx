import { useState } from 'react';
import { Map } from 'lucide-react';

interface ResilientImageProps {
  src: string;
  alt: string;
  className?: string;
  fallbackLabel?: string;
}

export function ResilientImage({
  src,
  alt,
  className = '',
  fallbackLabel = 'Geospatial Basin Telemetry Layer',
}: ResilientImageProps) {
  const [failed, setFailed] = useState(false);

  if (failed) {
    return (
      <div
        role="img"
        aria-label={alt}
        className={`bg-deep-navy text-dark-on-surface-variant flex flex-col items-center justify-center gap-2 p-gutter-lg border-b border-dark-outline-variant ${className}`.trim()}
      >
        <Map className="w-8 h-8 text-teal" aria-hidden="true" />
        <span className="font-mono text-label-md text-dark-on-surface">{fallbackLabel}</span>
        <span className="text-label-md text-dark-on-surface-variant text-center max-w-md">{alt}</span>
      </div>
    );
  }

  return <img src={src} alt={alt} className={className} onError={() => setFailed(true)} />;
}
