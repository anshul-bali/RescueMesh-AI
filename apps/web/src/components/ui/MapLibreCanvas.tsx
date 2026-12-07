import { useEffect, useRef, useState } from 'react';
import maplibregl from 'maplibre-gl';
import 'maplibre-gl/dist/maplibre-gl.css';
import { ResilientImage } from './ResilientImage';
import { STITCH_MAP_PREVIEW_URL } from '../../data/syntheticDemo';

interface MapLibreCanvasProps {
  fallbackLabel: string;
  showRiskZones: boolean;
}

export function MapLibreCanvas({ fallbackLabel, showRiskZones }: MapLibreCanvasProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [glUnavailable, setGlUnavailable] = useState(false);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    try {
      const map = new maplibregl.Map({
        container: el,
        center: [78.4867, 17.385],
        zoom: 11,
        style: {
          version: 8,
          sources: {},
          layers: [
            {
              id: 'background',
              type: 'background',
              paint: {
                'background-color': '#0B172A',
              },
            },
          ],
        },
        attributionControl: false,
      });

      map.on('error', () => {
        setGlUnavailable(true);
      });

      return () => {
        map.remove();
      };
    } catch {
      setGlUnavailable(true);
    }
  }, []);

  if (glUnavailable) {
    return (
      <ResilientImage
        src={STITCH_MAP_PREVIEW_URL}
        alt="Interactive geospatial disaster map with risk zones and sensor markers"
        className="w-full h-full object-cover min-h-[480px]"
        fallbackLabel={fallbackLabel}
      />
    );
  }

  return (
    <div className="relative w-full h-full min-h-[480px]">
      <ResilientImage
        src={STITCH_MAP_PREVIEW_URL}
        alt="Interactive geospatial disaster map with risk zones and sensor markers"
        className="w-full h-full object-cover min-h-[480px] opacity-85"
        fallbackLabel={fallbackLabel}
      />
      <div
        ref={containerRef}
        aria-hidden="true"
        className={`absolute inset-0 pointer-events-none mix-blend-screen transition-opacity duration-state-change ${
          showRiskZones ? 'opacity-25' : 'opacity-0'
        }`}
      />
    </div>
  );
}
