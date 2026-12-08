import { useEffect, useRef, useState } from 'react';
import maplibregl from 'maplibre-gl';
import 'maplibre-gl/dist/maplibre-gl.css';
import { ResilientImage } from './ResilientImage';
import { STITCH_MAP_PREVIEW_URL } from '../../data/syntheticDemo';
import type { RiskZoneRecord } from '../../lib/api';

export interface MapMarkerPoint {
  id: string;
  label: string;
  lat: number;
  lon: number;
  kind: 'incident' | 'shelter';
  severity?: string;
}

interface MapLibreCanvasProps {
  fallbackLabel: string;
  showRiskZones: boolean;
  showShelters?: boolean;
  riskZones?: RiskZoneRecord[];
  markers?: MapMarkerPoint[];
  onSelectMarker?: (id: string) => void;
}

export function MapLibreCanvas({
  fallbackLabel,
  showRiskZones,
  showShelters = true,
  riskZones = [],
  markers = [],
  onSelectMarker,
}: MapLibreCanvasProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const mapRef = useRef<maplibregl.Map | null>(null);
  const [glUnavailable, setGlUnavailable] = useState(false);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    try {
      const map = new maplibregl.Map({
        container: el,
        center: [78.4867, 17.395],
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

      map.on('load', () => {
        map.addSource('risk-zones', {
          type: 'geojson',
          data: { type: 'FeatureCollection', features: [] },
        });
        map.addLayer({
          id: 'risk-zones-fill',
          type: 'fill',
          source: 'risk-zones',
          paint: {
            'fill-color': [
              'match',
              ['get', 'severity'],
              'Critical',
              '#DC2626',
              'High',
              '#EA580C',
              '#D97706',
            ],
            'fill-opacity': 0.28,
          },
        });
        map.addLayer({
          id: 'risk-zones-outline',
          type: 'line',
          source: 'risk-zones',
          paint: {
            'line-color': '#0D9488',
            'line-width': 2,
          },
        });

        map.addSource('ops-markers', {
          type: 'geojson',
          data: { type: 'FeatureCollection', features: [] },
        });
        map.addLayer({
          id: 'ops-markers-circle',
          type: 'circle',
          source: 'ops-markers',
          paint: {
            'circle-radius': 8,
            'circle-color': [
              'match',
              ['get', 'kind'],
              'shelter',
              '#16A34A',
              '#DC2626',
            ],
            'circle-stroke-width': 2,
            'circle-stroke-color': '#FFFFFF',
          },
        });

        map.on('click', 'ops-markers-circle', (e) => {
          const id = e.features?.[0]?.properties?.id;
          if (typeof id === 'string' && onSelectMarker) {
            onSelectMarker(id);
          }
        });
      });

      mapRef.current = map;

      return () => {
        mapRef.current = null;
        map.remove();
      };
    } catch {
      setGlUnavailable(true);
    }
  }, [onSelectMarker]);

  useEffect(() => {
    const map = mapRef.current;
    if (!map || !map.isStyleLoaded()) return;

    const rzSrc = map.getSource('risk-zones') as maplibregl.GeoJSONSource | undefined;
    if (rzSrc) {
      const features = showRiskZones
        ? riskZones.map((rz) => ({
            type: 'Feature' as const,
            properties: { id: rz.id, zone_code: rz.zone_code, severity: rz.severity },
            geometry: (rz.geojson_boundary as { type?: string })?.type
              ? (rz.geojson_boundary as unknown as GeoJSON.Geometry)
              : {
                  type: 'Polygon' as const,
                  coordinates: [
                    [
                      [78.46, 17.39],
                      [78.5, 17.39],
                      [78.5, 17.42],
                      [78.46, 17.42],
                      [78.46, 17.39],
                    ],
                  ],
                },
          }))
        : [];
      rzSrc.setData({ type: 'FeatureCollection', features });
    }

    const mkSrc = map.getSource('ops-markers') as maplibregl.GeoJSONSource | undefined;
    if (mkSrc) {
      const filteredMarkers = markers.filter((m) => showShelters || m.kind !== 'shelter');
      mkSrc.setData({
        type: 'FeatureCollection',
        features: filteredMarkers.map((m) => ({
          type: 'Feature' as const,
          properties: { id: m.id, label: m.label, kind: m.kind, severity: m.severity || 'Advisory' },
          geometry: { type: 'Point' as const, coordinates: [m.lon, m.lat] },
        })),
      });
    }
  }, [riskZones, markers, showRiskZones, showShelters]);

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
        className="w-full h-full object-cover min-h-[480px] opacity-80"
        fallbackLabel={fallbackLabel}
      />
      <div
        ref={containerRef}
        aria-label="MapLibre GL disaster intelligence overlay"
        className={`absolute inset-0 transition-opacity duration-state-change mix-blend-screen ${
          showRiskZones ? 'opacity-70' : 'opacity-35'
        }`}
      />
    </div>
  );
}
