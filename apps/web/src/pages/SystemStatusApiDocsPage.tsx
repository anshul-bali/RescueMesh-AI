import { useQuery } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import { AlertTriangle, CheckCircle2, Radar, RefreshCw, SunMoon } from 'lucide-react';
import { apiClient } from '../lib/api';
import { useTheme } from '../lib/theme';
import { Badge } from '../components/ui/Badge';
import { Button } from '../components/ui/Button';
import { Card } from '../components/ui/Card';

export function SystemStatusApiDocsPage() {
  const { toggleTheme } = useTheme();
  const {
    data: liveStatus,
    isLoading: statusLoading,
    error: statusError,
    refetch: refetchStatus,
  } = useQuery({
    queryKey: ['api-status'],
    queryFn: () => apiClient.getStatus(),
    retry: 1,
  });

  const {
    data: openapiSpec,
    isLoading: openapiLoading,
    error: openapiError,
    refetch: refetchOpenApi,
  } = useQuery({
    queryKey: ['openapi-spec'],
    queryFn: () => apiClient.getOpenApi(),
    retry: 1,
  });

  const oracleTone = liveStatus
    ? liveStatus.oracle_db.connected
      ? 'safe'
      : 'warning'
    : statusError
      ? 'critical'
      : 'neutral';
  const oracleLabel = liveStatus
    ? liveStatus.oracle_db.connected
      ? 'Operational'
      : liveStatus.oracle_db.status
    : statusError
      ? 'Unreachable'
      : 'Checking...';

  const endpointRows = openapiSpec
    ? Object.entries(openapiSpec.paths).flatMap(([path, ops]) =>
        Object.entries(ops).map(([method, op]) => ({
          method: method.toUpperCase(),
          path,
          description: op.summary || op.description || 'Versioned REST operation',
        })),
      )
    : [];

  return (
    <div className="min-h-screen flex flex-col">
      <header className="bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant px-gutter-lg h-16 flex items-center justify-between">
        <Link to="/" className="flex items-center gap-gutter-sm">
          <span className="w-8 h-8 rounded bg-deep-navy dark:bg-teal flex items-center justify-center text-pure-white">
            <Radar className="w-4 h-4" aria-hidden="true" />
          </span>
          <span className="font-headline text-title-lg">RescueMesh AI</span>
        </Link>
        <div className="flex items-center gap-gutter-md">
          <Link
            to="/"
            className="text-label-lg text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary"
          >
            Home
          </Link>
          <Link
            to="/auth"
            className="px-gutter-md py-2 rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg"
          >
            Sign In
          </Link>
          <Button variant="icon" aria-label="Toggle color theme" onClick={toggleTheme}>
            <SunMoon className="w-4 h-4" aria-hidden="true" />
          </Button>
        </div>
      </header>

      <main className="max-w-6xl w-full mx-auto px-gutter-md md:px-gutter-lg py-section flex flex-col gap-gutter-xl">
        <div className="flex flex-wrap items-center justify-between gap-gutter-md pb-gutter-md border-b border-light-outline-variant dark:border-dark-outline-variant">
          <div>
            <h1 className="font-headline text-headline-lg">
              System Status &amp; REST API Reference
            </h1>
            <p className="text-body-lg text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
              Live Axum operational telemetry and dynamically fetched OpenAPI 3.1 contract.
            </p>
          </div>
          <div className="flex items-center gap-gutter-sm">
            {statusError ? (
              <span className="inline-flex items-center gap-2 px-3 py-1.5 rounded bg-critical-container text-on-critical-container text-label-lg">
                <AlertTriangle className="w-4 h-4" aria-hidden="true" />
                Backend API Unreachable
              </span>
            ) : (
              <span className="inline-flex items-center gap-2 px-3 py-1.5 rounded bg-safe-container text-on-safe-container text-label-lg">
                <CheckCircle2 className="w-4 h-4" aria-hidden="true" />
                {statusLoading
                  ? 'Polling Backend...'
                  : liveStatus
                    ? `API ${liveStatus.status} (${liveStatus.app_env})`
                    : 'Connected'}
              </span>
            )}
            <Button
              variant="secondary"
              onClick={() => {
                void refetchStatus();
                void refetchOpenApi();
              }}
            >
              <RefreshCw className="w-4 h-4" aria-hidden="true" />
              Refresh
            </Button>
          </div>
        </div>

        {/* Service Status Grid */}
        <section className="grid grid-cols-1 md:grid-cols-3 gap-gutter-md items-stretch">
          <Card className="p-gutter-md flex flex-col justify-between gap-2">
            <div className="flex items-center justify-between">
              <h2 className="font-title text-title-md">Rust / Axum API Core</h2>
              <Badge tone={statusError ? 'critical' : 'safe'}>
                {statusError ? 'Offline' : liveStatus ? liveStatus.status : 'Loading'}
              </Badge>
            </div>
            <p className="font-mono text-mono-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
              {liveStatus
                ? `${liveStatus.runtime} • ${liveStatus.p95_latency_ms} ms p95`
                : 'Awaiting /api/v1/status'}
            </p>
          </Card>

          <Card className="p-gutter-md flex flex-col justify-between gap-2">
            <div className="flex items-center justify-between">
              <h2 className="font-title text-title-md">Oracle Autonomous AI DB</h2>
              <Badge tone={oracleTone}>{oracleLabel}</Badge>
            </div>
            <p className="font-mono text-mono-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
              {liveStatus
                ? `${liveStatus.oracle_db.driver} — ${liveStatus.oracle_db.detail}`
                : 'Checking Oracle readiness...'}
            </p>
          </Card>

          <Card className="p-gutter-md flex flex-col justify-between gap-2">
            <div className="flex items-center justify-between">
              <h2 className="font-title text-title-md">AI Gateway Providers</h2>
              <Badge tone={liveStatus?.ai_providers.length ? 'safe' : 'warning'}>
                {liveStatus ? `${liveStatus.ai_providers.length} Configured` : 'Checking'}
              </Badge>
            </div>
            <p className="font-mono text-mono-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              {liveStatus?.ai_providers.length
                ? liveStatus.ai_providers.join(' • ')
                : 'Rule engine fallback'}
            </p>
          </Card>
        </section>

        {/* Live OpenAPI Endpoints Table */}
        <Card className="overflow-hidden">
          <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
            <h2 className="font-title text-title-md">
              OpenAPI {openapiSpec?.openapi ?? '3.1'} Endpoint Directory ({endpointRows.length})
            </h2>
            <a
              href="/api/v1/openapi.json"
              target="_blank"
              rel="noreferrer"
              className="font-mono text-label-md text-teal hover:underline"
            >
              Raw /api/v1/openapi.json
            </a>
          </div>
          {openapiLoading ? (
            <p className="p-gutter-md text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Loading OpenAPI specification...
            </p>
          ) : openapiError ? (
            <div className="p-gutter-md text-label-md text-on-critical-container bg-critical-container">
              Unable to load OpenAPI spec from backend. Ensure the Axum API server is running.
            </div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse">
                <thead className="bg-light-surface-container dark:bg-dark-surface-container border-b border-light-outline-variant dark:border-dark-outline-variant">
                  <tr>
                    <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      Method
                    </th>
                    <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      Endpoint
                    </th>
                    <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      Summary
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
                  {endpointRows.map((ep) => (
                    <tr key={`${ep.method}-${ep.path}`}>
                      <td className="px-gutter-md py-2.5 font-mono text-mono-md">{ep.method}</td>
                      <td className="px-gutter-md py-2.5 font-mono text-mono-md">{ep.path}</td>
                      <td className="px-gutter-md py-2.5 text-body-md">{ep.description}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Card>
      </main>
    </div>
  );
}
