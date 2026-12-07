import { Cpu, Server, ShieldAlert, Users } from 'lucide-react';
import { AppShell } from '../components/layout/AppShell';
import { Badge } from '../components/ui/Badge';
import { Card, MetricCard } from '../components/ui/Card';
import { DEMO_AUDIT_LOGS } from '../data/syntheticDemo';

export function AdminDashboardPage() {
  return (
    <AppShell
      bannerMessage="Synthetic Demonstration Environment — Infrastructure metrics, user roles, and audit logs are simulated."
      roleLabel="ROLE: ADMINISTRATOR DEMO"
      title="System Administration & Governance"
      subtitle="Users, Organisations, Security Events, AI Providers & Infrastructure Health"
      sidebarFooter={
        <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant">
          <div className="flex items-center justify-between">
            <span className="text-label-md text-light-on-surface dark:text-dark-on-surface">Oracle DB</span>
            <span className="text-label-md text-on-safe-container dark:text-dark-primary">Nominal</span>
          </div>
          <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
            OCI + Cloudflare Edge
          </p>
        </div>
      }
    >
      {/* Infrastructure & API Health Cards */}
      <section className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-gutter-md items-stretch">
        <MetricCard
          label="Axum / Tokio API"
          value="99.98%"
          icon={<Server className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={<Badge tone="safe" className="self-start">p95: 42 ms</Badge>}
        />
        <MetricCard
          label="Active Users & Orgs"
          value="1,482 / 19"
          icon={<Users className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={
            <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              RBAC enforced
            </span>
          }
        />
        <MetricCard
          label="AI Provider Status"
          value="2 / 2 Online"
          icon={<Cpu className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={<Badge tone="safe" className="self-start">Failover Ready</Badge>}
        />
        <MetricCard
          label="Security Events (24h)"
          value="2 Flagged"
          icon={<ShieldAlert className="w-4 h-4 text-warning-amber" aria-hidden="true" />}
          footer={<Badge tone="warning" className="self-start">Rate-Limit Triggered</Badge>}
        />
      </section>

      {/* Audit Logs + Data Source Config */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-gutter-lg items-start">
        <Card className="xl:col-span-7 overflow-hidden">
          <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
            <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
              Audit Logs &amp; Security Events
            </h2>
            <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Immutable Stream
            </span>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse">
              <thead className="bg-light-surface-container dark:bg-dark-surface-container border-b border-light-outline-variant dark:border-dark-outline-variant">
                <tr>
                  <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Timestamp
                  </th>
                  <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Actor / Role
                  </th>
                  <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Action
                  </th>
                  <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Outcome
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
                {DEMO_AUDIT_LOGS.map((entry) => (
                  <tr key={`${entry.timestamp}-${entry.actor}`}>
                    <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">{entry.timestamp}</td>
                    <td className="px-gutter-md py-3 text-body-md">{entry.actor}</td>
                    <td className="px-gutter-md py-3 text-body-md">{entry.action}</td>
                    <td className="px-gutter-md py-3">
                      <Badge tone={entry.variant}>{entry.outcome}</Badge>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Card>

        <Card className="xl:col-span-5 p-gutter-lg flex flex-col gap-gutter-md">
          <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
            Data Source &amp; AI Provider Config
          </h2>
          <div className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
            <div>
              <p className="text-body-md font-semibold">Basin Hydrology Gauge Feed</p>
              <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Poll: 15s • Last sync: 14s ago
              </p>
            </div>
            <Badge tone="safe">Active</Badge>
          </div>
          <div className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
            <div>
              <p className="text-body-md font-semibold">OCI GenAI + Anthropic Failover</p>
              <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Avg latency: 360 ms • 0.4% retry
              </p>
            </div>
            <Badge tone="safe">Healthy</Badge>
          </div>
          <div className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
            <div>
              <p className="text-body-md font-semibold">Oracle Autonomous AI Database</p>
              <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                OCI Ashburn • 18% CPU • Encrypted
              </p>
            </div>
            <Badge tone="safe">Optimal</Badge>
          </div>
        </Card>
      </div>
    </AppShell>
  );
}
