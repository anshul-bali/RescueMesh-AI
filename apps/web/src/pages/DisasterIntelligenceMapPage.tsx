import { useState } from 'react';
import { Link } from 'react-router-dom';
import { AlertOctagon, Building2 } from 'lucide-react';
import { AppShell } from '../components/layout/AppShell';
import { Badge } from '../components/ui/Badge';
import { MapLibreCanvas } from '../components/ui/MapLibreCanvas';
import { DEMO_INCIDENTS } from '../data/syntheticDemo';

export function DisasterIntelligenceMapPage() {
  const [severityFilter, setSeverityFilter] = useState('All Severities');
  const [regionFilter, setRegionFilter] = useState('Lower Basin (All Sectors)');
  const [timeWindow, setTimeWindow] = useState('Live (Last 15 min)');
  const [selectedIncidentId, setSelectedIncidentId] = useState(DEMO_INCIDENTS[0].id);
  const [layers, setLayers] = useState({
    riskZones: true,
    radar: true,
    sensors: true,
    shelters: true,
  });

  const selectedIncident =
    DEMO_INCIDENTS.find((inc) => inc.id === selectedIncidentId) ?? DEMO_INCIDENTS[0];

  const severityTone =
    selectedIncident.severity === 'Critical'
      ? 'critical'
      : selectedIncident.severity === 'High'
        ? 'high'
        : 'warning';

  return (
    <AppShell
      bannerMessage="Synthetic Demonstration Environment — Geospatial overlays, sensor stations, and shelters are simulated."
      roleLabel="ROLE: COORDINATOR DEMO"
      switchTo="/auth"
      title="Disaster Intelligence Map"
      subtitle="Risk Zones • Weather Overlays • Sensor Stations • Verified Shelters"
      showTimestamp={false}
      noPaddingMain
      headerControls={
        <>
          <select
            aria-label="Filter by severity"
            value={severityFilter}
            onChange={(e) => setSeverityFilter(e.target.value)}
            className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface text-label-md px-3 py-1.5"
          >
            <option>All Severities</option>
            <option>Critical Only</option>
            <option>High &amp; Critical</option>
          </select>
          <select
            aria-label="Filter by region"
            value={regionFilter}
            onChange={(e) => setRegionFilter(e.target.value)}
            className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface text-label-md px-3 py-1.5"
          >
            <option>Lower Basin (All Sectors)</option>
            <option>Sector 7 — Riverfront</option>
            <option>Sector 4 — East</option>
          </select>
          <select
            aria-label="Filter by time window"
            value={timeWindow}
            onChange={(e) => setTimeWindow(e.target.value)}
            className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface text-label-md px-3 py-1.5"
          >
            <option>Live (Last 15 min)</option>
            <option>Last 1 Hour</option>
            <option>+3 Hr Forecast</option>
          </select>
        </>
      }
      sidebarFooter={
        <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant">
          <span className="text-label-md text-light-on-surface dark:text-dark-on-surface">Telemetry Sources</span>
          <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
            Hydrology • Meteo • Field
          </p>
        </div>
      }
    >
      <div className="flex-1 grid grid-cols-1 xl:grid-cols-12">
        {/* Map Viewport (8 Cols) */}
        <div className="xl:col-span-8 relative bg-deep-navy flex flex-col">
          <div className="relative flex-1 min-h-[480px]">
            <MapLibreCanvas
              showRiskZones={layers.riskZones}
              fallbackLabel={`Geospatial Map • ${regionFilter} (${timeWindow})`}
            />

            {/* Map Overlay Legend (Top Left) */}
            <div className="absolute top-4 left-4 bg-deep-navy border border-dark-outline-variant rounded-md p-gutter-sm flex flex-col gap-1.5 text-dark-on-surface">
              <span className="font-mono text-label-md text-dark-on-surface-variant">ACTIVE LAYERS</span>
              <label className="flex items-center gap-2 text-label-md cursor-pointer">
                <input
                  type="checkbox"
                  checked={layers.riskZones}
                  onChange={(e) => setLayers((prev) => ({ ...prev, riskZones: e.target.checked }))}
                  className="rounded text-teal"
                />{' '}
                Flood Risk Zones
              </label>
              <label className="flex items-center gap-2 text-label-md cursor-pointer">
                <input
                  type="checkbox"
                  checked={layers.radar}
                  onChange={(e) => setLayers((prev) => ({ ...prev, radar: e.target.checked }))}
                  className="rounded text-teal"
                />{' '}
                Precipitation Radar
              </label>
              <label className="flex items-center gap-2 text-label-md cursor-pointer">
                <input
                  type="checkbox"
                  checked={layers.sensors}
                  onChange={(e) => setLayers((prev) => ({ ...prev, sensors: e.target.checked }))}
                  className="rounded text-teal"
                />{' '}
                Sensor Stations (18)
              </label>
              <label className="flex items-center gap-2 text-label-md cursor-pointer">
                <input
                  type="checkbox"
                  checked={layers.shelters}
                  onChange={(e) => setLayers((prev) => ({ ...prev, shelters: e.target.checked }))}
                  className="rounded text-teal"
                />{' '}
                Verified Shelters (4)
              </label>
            </div>

            {/* Map Marker Pins */}
            {layers.riskZones ? (
              <button
                type="button"
                onClick={() => setSelectedIncidentId('INC-0841')}
                className="absolute top-1/3 left-1/2 -translate-x-1/2 flex items-center gap-2 px-2.5 py-1 rounded bg-critical-red text-pure-white shadow-md"
              >
                <AlertOctagon className="w-3.5 h-3.5" aria-hidden="true" />
                <span className="font-mono text-label-md">INC-0841 • Sector 7</span>
              </button>
            ) : null}

            {layers.shelters ? (
              <div className="absolute bottom-1/3 right-1/4 flex items-center gap-2 px-2.5 py-1 rounded bg-on-safe-container text-pure-white border border-safe-green shadow-md">
                <Building2 className="w-3.5 h-3.5" aria-hidden="true" />
                <span className="font-mono text-label-md">Northside Shelter (142 beds)</span>
              </div>
            ) : null}
          </div>

          {/* Data Freshness & Attribution Bar */}
          <div className="px-gutter-md py-2.5 bg-dark-slate border-t border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-sm text-dark-on-surface-variant font-mono text-label-md tabular-nums">
            <span>Sources: Basin Hydrology Network, Meteo Radar Sweep, Field Units</span>
            <span>Last Sync: 2026-12-07 02:10:04 UTC (14s ago)</span>
          </div>
        </div>

        {/* Contextual Side Panel (4 Cols) */}
        <aside className="xl:col-span-4 bg-light-surface-container-low dark:bg-dark-surface-container-low border-t xl:border-t-0 xl:border-l border-light-outline-variant dark:border-dark-outline-variant p-gutter-lg flex flex-col gap-gutter-md">
          <div className="flex items-start justify-between gap-2 pb-gutter-sm border-b border-light-outline-variant dark:border-dark-outline-variant">
            <div>
              <Badge tone="critical" className="font-mono">
                SELECTED MARKER • {selectedIncident.id}
              </Badge>
              <h2 className="font-title text-title-lg text-light-on-surface dark:text-dark-on-surface mt-1">
                {selectedIncident.id === 'INC-0841' ? 'Sector 7 Levee & Bridge' : selectedIncident.title}
              </h2>
            </div>
            <Badge tone={severityTone}>{selectedIncident.severity}</Badge>
          </div>

          <div className="grid grid-cols-2 gap-gutter-sm">
            <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container">
              <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Water Level
              </span>
              <p className="font-headline text-title-lg text-light-on-surface dark:text-dark-on-surface tabular-nums">
                {selectedIncident.water_level_m.toFixed(2)} m
              </p>
            </div>
            <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container">
              <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Rainfall Rate
              </span>
              <p className="font-headline text-title-lg text-light-on-surface dark:text-dark-on-surface tabular-nums">
                {selectedIncident.rainfall_mm_hr} mm/hr
              </p>
            </div>
          </div>

          <div className="flex flex-col gap-1">
            <h3 className="text-label-lg text-light-on-surface dark:text-dark-on-surface">Evidence Attribution</h3>
            <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              {selectedIncident.evidence_summary}
            </p>
          </div>

          <div className="flex flex-col gap-2 pt-gutter-sm border-t border-light-outline-variant dark:border-dark-outline-variant">
            <h3 className="text-label-lg text-light-on-surface dark:text-dark-on-surface">Nearest Verified Shelter</h3>
            <div className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
              <div>
                <p className="text-body-md font-semibold">Northside Community Hall</p>
                <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  1.4 km • 142 / 220 beds open
                </p>
              </div>
              <Badge tone="safe">Open</Badge>
            </div>
          </div>

          <div className="mt-auto pt-gutter-md flex items-center gap-gutter-sm">
            <Link
              to="/coordinator"
              className="flex-1 inline-flex items-center justify-center px-gutter-md py-2.5 rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg hover:bg-deep-navy transition-colors duration-state-change"
            >
              Open in Command Centre
            </Link>
          </div>
        </aside>
      </div>
    </AppShell>
  );
}
