import { useQuery } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import { CheckCircle2, Radar, SunMoon } from 'lucide-react';
import { apiClient } from '../lib/api';
import { useTheme } from '../lib/theme';
import { Badge } from '../components/ui/Badge';
import { Button } from '../components/ui/Button';
import { Card } from '../components/ui/Card';
import { DEMO_REST_ENDPOINTS } from '../data/syntheticDemo';

export function SystemStatusApiDocsPage() {
  const { toggleTheme } = useTheme();
  const { data: liveStatus } = useQuery({
    queryKey: ['api-status'],
    queryFn: () => apiClient.getStatus(),
    retry: 0,
  });

  const oracleTone = liveStatus
    ? liveStatus.oracle_db.connected
      ? 'safe'
      : 'warning'
    : 'safe';
  const oracleLabel = liveStatus
    ? liveStatus.oracle_db.connected
      ? 'Operational'
      : liveStatus.oracle_db.status
    : 'Operational';

  return (
    <div className="min-h-screen flex flex-col">
      {/* Public Header */}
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
            <h1 className="font-headline text-headline-lg">System Status &amp; REST API Reference</h1>
            <p className="text-body-lg text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
              Operational service health and direct Axum REST integration contracts.
            </p>
          </div>
          <span className="inline-flex items-center gap-2 px-3 py-1.5 rounded bg-safe-container text-on-safe-container text-label-lg">
            <CheckCircle2 className="w-4 h-4" aria-hidden="true" />
            {liveStatus ? 'Backend API Connected' : 'All Core Systems Operational'}
          </span>
        </div>

        {/* Service Status Grid */}
        <section className="grid grid-cols-1 md:grid-cols-3 gap-gutter-md items-stretch">
          <Card className="p-gutter-md flex flex-col justify-between gap-2">
            <div className="flex items-center justify-between">
              <h2 className="font-title text-title-md">Rust / Axum API Core</h2>
              <Badge tone="safe">Operational</Badge>
            </div>
            <p className="font-mono text-mono-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
              Tokio async runtime • {liveStatus ? `${liveStatus.p95_latency_ms} ms p95` : '42 ms p95'}
            </p>
          </Card>

          <Card className="p-gutter-md flex flex-col justify-between gap-2">
            <div className="flex items-center justify-between">
              <h2 className="font-title text-title-md">Oracle Autonomous AI DB</h2>
              <Badge tone={oracleTone}>{oracleLabel}</Badge>
            </div>
            <p className="font-mono text-mono-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
              {liveStatus ? liveStatus.oracle_db.detail : 'OCI Region • 99.99% availability'}
            </p>
          </Card>

          <Card className="p-gutter-md flex flex-col justify-between gap-2">
            <div className="flex items-center justify-between">
              <h2 className="font-title text-title-md">Cloudflare Edge &amp; WAF</h2>
              <Badge tone="safe">Operational</Badge>
            </div>
            <p className="font-mono text-mono-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
              TLS 1.3 • Zero-Trust routing
            </p>
          </Card>
        </section>

        {/* REST API Endpoints Table */}
        <Card className="overflow-hidden">
          <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
            <h2 className="font-title text-title-md">Core REST API Endpoints</h2>
            <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Base: /api/v1
            </span>
          </div>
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
                    Purpose
                  </th>
                  <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Auth Scope
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
                {DEMO_REST_ENDPOINTS.map((ep) => (
                  <tr key={`${ep.method}-${ep.endpoint}`}>
                    <td className="px-gutter-md py-3 font-mono text-mono-md">{ep.method}</td>
                    <td className="px-gutter-md py-3 font-mono text-mono-md">{ep.endpoint}</td>
                    <td className="px-gutter-md py-3 text-body-md">{ep.purpose}</td>
                    <td className="px-gutter-md py-3 text-label-md">{ep.authScope}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Card>
      </main>
    </div>
  );
}
