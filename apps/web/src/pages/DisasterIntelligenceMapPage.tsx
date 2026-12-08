import { useMemo, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import { AlertOctagon, Building2, RefreshCw } from 'lucide-react';
import { AppShell } from '../components/layout/AppShell';
import { Badge, type BadgeTone } from '../components/ui/Badge';
import { Button } from '../components/ui/Button';
import { MapLibreCanvas, type MapMarkerPoint } from '../components/ui/MapLibreCanvas';
import { apiClient, type IncidentRecord } from '../lib/api';
import { isCoordinatorRole, useAuth } from '../lib/auth';
import { DEMO_INCIDENTS, DEMO_SHELTERS } from '../data/syntheticDemo';

export function DisasterIntelligenceMapPage() {
  const { isDemoMode, activeRole } = useAuth();
  const [severityFilter, setSeverityFilter] = useState('All Severities');
  const [regionFilter, setRegionFilter] = useState('All Sectors');
  const [selectedIncidentId, setSelectedIncidentId] = useState<string | null>(null);
  const [layers, setLayers] = useState({
    riskZones: true,
    weather: true,
    evidence: true,
    shelters: true,
  });

  const canQueryCoordinator = isCoordinatorRole(activeRole) && !isDemoMode;

  const incidentsQuery = useQuery({
    queryKey: ['incidents'],
    queryFn: () => apiClient.getIncidents(),
    enabled: canQueryCoordinator,
  });
  const riskZonesQuery = useQuery({
    queryKey: ['risk-zones'],
    queryFn: () => apiClient.getRiskZones(),
    enabled: !isDemoMode,
  });
  const sheltersQuery = useQuery({
    queryKey: ['shelters'],
    queryFn: () => apiClient.getShelters(),
    enabled: !isDemoMode,
  });
  const weatherQuery = useQuery({
    queryKey: ['weather-observations'],
    queryFn: () => apiClient.getWeatherObservations(),
    enabled: !isDemoMode,
  });
  const evidenceQuery = useQuery({
    queryKey: ['evidence'],
    queryFn: () => apiClient.getEvidence(),
    enabled: canQueryCoordinator,
  });
  const alertsQuery = useQuery({
    queryKey: ['alerts'],
    queryFn: () => apiClient.getAlerts(),
    enabled: !isDemoMode,
  });

  const incidents: IncidentRecord[] = useMemo(() => {
    if (isDemoMode) return DEMO_INCIDENTS;
    if (canQueryCoordinator) return incidentsQuery.data ?? [];
    // Resident view maps public alerts cleanly when coordinator incident queue is restricted
    return (alertsQuery.data ?? []).map((a) => ({
      id: a.id,
      title: a.title,
      sector: 'Lower Basin',
      severity: (a.severity === 'Critical' || a.severity === 'High' ? a.severity : 'Advisory') as
        | 'Critical'
        | 'High'
        | 'Advisory',
      assigned_team: 'Public Advisory',
      verification_label: a.is_authoritative ? 'Authoritative' : 'Informational',
      confidence_pct: 85,
      water_level_m: 0,
      rainfall_mm_hr: 0,
      evidence_summary: a.body,
    }));
  }, [isDemoMode, canQueryCoordinator, incidentsQuery.data, alertsQuery.data]);

  const filteredIncidents = useMemo(() => {
    return incidents.filter((inc) => {
      if (severityFilter === 'Critical Only' && inc.severity !== 'Critical') return false;
      if (
        severityFilter === 'High & Critical' &&
        inc.severity !== 'Critical' &&
        inc.severity !== 'High'
      ) {
        return false;
      }
      if (regionFilter !== 'All Sectors' && !inc.sector.includes(regionFilter)) return false;
      return true;
    });
  }, [incidents, severityFilter, regionFilter]);

  const shelters = isDemoMode
    ? DEMO_SHELTERS.map((s) => ({
        id: s.id,
        name: s.name,
        sector: 'Sector 7',
        distance_km: 1.4,
        available_beds: 142,
        total_beds: 220,
        accessibility: s.feature,
        status: s.status,
      }))
    : (sheltersQuery.data ?? []);

  const selectedIncident =
    filteredIncidents.find((inc) => inc.id === selectedIncidentId) ?? filteredIncidents[0] ?? null;

  const markers: MapMarkerPoint[] = useMemo(() => {
    const incMarkers: MapMarkerPoint[] = filteredIncidents.map((inc, idx) => ({
      id: inc.id,
      label: inc.title,
      lat: 17.4 + idx * 0.012,
      lon: 78.477 + idx * 0.015,
      kind: 'incident',
      severity: inc.severity,
    }));
    const shMarkers: MapMarkerPoint[] = shelters.map((sh, idx) => ({
      id: sh.id,
      label: sh.name,
      lat: 17.392 + idx * 0.014,
      lon: 78.49 + idx * 0.018,
      kind: 'shelter',
    }));
    return [...incMarkers, ...shMarkers];
  }, [filteredIncidents, shelters]);

  const evidenceList = evidenceQuery.data ?? [];
  const latestEvidence = evidenceList[0];
  const latestWeather = (weatherQuery.data ?? [])[0];
  const severityTone: BadgeTone =
    selectedIncident?.severity === 'Critical'
      ? 'critical'
      : selectedIncident?.severity === 'High'
        ? 'high'
        : 'warning';

  const sectors = Array.from(new Set(incidents.map((i) => i.sector)));

  return (
    <AppShell
      bannerMessage="Synthetic Demonstration Environment — Geospatial overlays, sensor stations, and shelters are simulated."
      roleLabel={`ROLE: ${(activeRole ?? 'guest').toUpperCase()}`}
      switchTo="/auth"
      title="Disaster Intelligence Map"
      subtitle="Risk Zones • Weather Overlays • Sensor Evidence • Verified Shelters"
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
            <option>All Sectors</option>
            {sectors.map((sec) => (
              <option key={sec} value={sec}>
                {sec}
              </option>
            ))}
          </select>
          {!isDemoMode ? (
            <Button
              variant="secondary"
              onClick={() => {
                void incidentsQuery.refetch();
                void riskZonesQuery.refetch();
                void sheltersQuery.refetch();
                void evidenceQuery.refetch();
              }}
            >
              <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
              Sync
            </Button>
          ) : null}
        </>
      }
      sidebarFooter={
        <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant">
          <span className="text-label-md text-light-on-surface dark:text-dark-on-surface">
            Telemetry Sources
          </span>
          <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
            Open-Meteo • GDACS • NWS • OSM
          </p>
        </div>
      }
    >
      <div className="flex-1 grid grid-cols-1 xl:grid-cols-12">
        {/* Map Viewport */}
        <div className="xl:col-span-8 relative bg-deep-navy flex flex-col">
          <div className="relative flex-1 min-h-[480px]">
            <MapLibreCanvas
              showRiskZones={layers.riskZones}
              showShelters={layers.shelters}
              riskZones={riskZonesQuery.data ?? []}
              markers={markers}
              onSelectMarker={(id) => setSelectedIncidentId(id)}
              fallbackLabel={`Geospatial Map • ${regionFilter}`}
            />

            {/* Layer Selector */}
            <div className="absolute top-4 left-4 bg-deep-navy border border-dark-outline-variant rounded-md p-gutter-sm flex flex-col gap-1.5 text-dark-on-surface z-10">
              <span className="font-mono text-label-md text-dark-on-surface-variant">
                ACTIVE LAYERS
              </span>
              <label className="flex items-center gap-2 text-label-md cursor-pointer">
                <input
                  type="checkbox"
                  checked={layers.riskZones}
                  onChange={(e) => setLayers((prev) => ({ ...prev, riskZones: e.target.checked }))}
                  className="rounded text-teal"
                />
                Risk Zones ({(riskZonesQuery.data ?? []).length})
              </label>
              <label className="flex items-center gap-2 text-label-md cursor-pointer">
                <input
                  type="checkbox"
                  checked={layers.weather}
                  onChange={(e) => setLayers((prev) => ({ ...prev, weather: e.target.checked }))}
                  className="rounded text-teal"
                />
                Weather Telemetry ({(weatherQuery.data ?? []).length})
              </label>
              <label className="flex items-center gap-2 text-label-md cursor-pointer">
                <input
                  type="checkbox"
                  checked={layers.evidence}
                  onChange={(e) => setLayers((prev) => ({ ...prev, evidence: e.target.checked }))}
                  className="rounded text-teal"
                />
                Evidence Records ({evidenceList.length})
              </label>
              <label className="flex items-center gap-2 text-label-md cursor-pointer">
                <input
                  type="checkbox"
                  checked={layers.shelters}
                  onChange={(e) => setLayers((prev) => ({ ...prev, shelters: e.target.checked }))}
                  className="rounded text-teal"
                />
                Shelters ({shelters.length})
              </label>
            </div>

            {/* Interactive Marker Chips for Filtered Incidents & Shelters */}
            <div className="absolute bottom-4 left-4 right-4 flex flex-wrap gap-2 z-10">
              {filteredIncidents.slice(0, 4).map((inc) => (
                <button
                  key={inc.id}
                  type="button"
                  onClick={() => setSelectedIncidentId(inc.id)}
                  className={`flex items-center gap-2 px-2.5 py-1 rounded shadow-md text-pure-white ${
                    inc.id === selectedIncident?.id ? 'bg-critical-red ring-2 ring-pure-white' : 'bg-high-severity-orange'
                  }`}
                >
                  <AlertOctagon className="w-3.5 h-3.5" aria-hidden="true" />
                  <span className="font-mono text-label-md">
                    {inc.id} • {inc.severity}
                  </span>
                </button>
              ))}
              {layers.shelters
                ? shelters.slice(0, 3).map((sh) => (
                    <span
                      key={sh.id}
                      className="flex items-center gap-2 px-2.5 py-1 rounded bg-on-safe-container text-pure-white border border-safe-green shadow-md"
                    >
                      <Building2 className="w-3.5 h-3.5" aria-hidden="true" />
                      <span className="font-mono text-label-md">
                        {sh.name} ({sh.available_beds} beds)
                      </span>
                    </span>
                  ))
                : null}
            </div>
          </div>

          <div className="px-gutter-md py-2.5 bg-dark-slate border-t border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-sm text-dark-on-surface-variant font-mono text-label-md tabular-nums">
            <span>
              {latestEvidence
                ? `Latest Source: ${latestEvidence.source_code} (${latestEvidence.quality_state})`
                : 'Sources: Open-Meteo, GDACS, NOAA/NWS, USGS, OSM Overpass'}
            </span>
            <span>
              {latestEvidence
                ? `Observed: ${latestEvidence.observed_at} (${latestEvidence.freshness_seconds}s age)`
                : latestWeather
                  ? `Weather Observed: ${latestWeather.observed_at}`
                  : 'Awaiting live ingestion sync'}
            </span>
          </div>
        </div>

        {/* Side Detail Panel */}
        <aside className="xl:col-span-4 bg-light-surface-container-low dark:bg-dark-surface-container-low border-t xl:border-t-0 xl:border-l border-light-outline-variant dark:border-dark-outline-variant p-gutter-lg flex flex-col gap-gutter-md">
          {selectedIncident ? (
            <>
              <div className="flex items-start justify-between gap-2 pb-gutter-sm border-b border-light-outline-variant dark:border-dark-outline-variant">
                <div>
                  <Badge tone={severityTone} className="font-mono">
                    SELECTED • {selectedIncident.id}
                  </Badge>
                  <h2 className="font-title text-title-lg text-light-on-surface dark:text-dark-on-surface mt-1">
                    {selectedIncident.title}
                  </h2>
                </div>
                <Badge tone={severityTone}>{selectedIncident.severity}</Badge>
              </div>

              <div className="grid grid-cols-2 gap-gutter-sm">
                <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container">
                  <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Sector Scope
                  </span>
                  <p className="font-headline text-title-md text-light-on-surface dark:text-dark-on-surface">
                    {selectedIncident.sector}
                  </p>
                </div>
                <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container">
                  <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Verification Status
                  </span>
                  <p className="font-headline text-title-md text-light-on-surface dark:text-dark-on-surface">
                    {selectedIncident.verification_label}
                  </p>
                </div>
              </div>

              <div className="flex flex-col gap-1">
                <h3 className="text-label-lg text-light-on-surface dark:text-dark-on-surface">
                  Evidence Summary
                </h3>
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  {selectedIncident.evidence_summary}
                </p>
              </div>
            </>
          ) : (
            <div className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant">
              <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                No active incidents or alerts match the selected filter ({severityFilter} / {regionFilter}).
              </p>
            </div>
          )}

          {layers.evidence && evidenceList.length > 0 ? (
            <div className="flex flex-col gap-2 pt-gutter-sm border-t border-light-outline-variant dark:border-dark-outline-variant">
              <h3 className="text-label-lg text-light-on-surface dark:text-dark-on-surface">
                Recent Source Provenance
              </h3>
              {evidenceList.slice(0, 3).map((ev) => (
                <div
                  key={ev.id}
                  className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant text-label-md"
                >
                  <div className="flex items-center justify-between font-mono">
                    <span>{ev.source_code}</span>
                    <Badge tone={ev.quality_state === 'valid' ? 'safe' : 'warning'}>
                      {ev.quality_state}
                    </Badge>
                  </div>
                  <p className="text-body-md mt-1">{ev.summary}</p>
                </div>
              ))}
            </div>
          ) : null}

          <div className="flex flex-col gap-2 pt-gutter-sm border-t border-light-outline-variant dark:border-dark-outline-variant">
            <h3 className="text-label-lg text-light-on-surface dark:text-dark-on-surface">
              Verified Shelters ({shelters.length})
            </h3>
            {shelters.length === 0 ? (
              <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                No shelters loaded for this organisation.
              </p>
            ) : (
              shelters.slice(0, 3).map((sh) => (
                <div
                  key={sh.id}
                  className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between"
                >
                  <div>
                    <p className="text-body-md font-semibold">{sh.name}</p>
                    <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      {sh.sector} • {sh.available_beds} / {sh.total_beds} beds
                    </p>
                  </div>
                  <Badge tone={sh.status === 'Open' ? 'safe' : 'warning'}>{sh.status}</Badge>
                </div>
              ))
            )}
          </div>

          <div className="mt-auto pt-gutter-md flex items-center gap-gutter-sm">
            {isCoordinatorRole(activeRole) ? (
              <Link
                to="/coordinator"
                className="flex-1 inline-flex items-center justify-center px-gutter-md py-2.5 rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg hover:bg-deep-navy transition-colors duration-state-change"
              >
                Open in Command Centre
              </Link>
            ) : (
              <Link
                to="/resident"
                className="flex-1 inline-flex items-center justify-center px-gutter-md py-2.5 rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg hover:bg-deep-navy transition-colors duration-state-change"
              >
                Return to Resident Portal
              </Link>
            )}
          </div>
        </aside>
      </div>
    </AppShell>
  );
}
