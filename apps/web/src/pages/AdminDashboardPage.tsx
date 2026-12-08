import { useState, type FormEvent } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Cpu, RefreshCw, Server, ShieldAlert, Users } from 'lucide-react';
import { AppShell } from '../components/layout/AppShell';
import { Badge } from '../components/ui/Badge';
import { Button } from '../components/ui/Button';
import { Card, MetricCard } from '../components/ui/Card';
import { apiClient, type UserRole } from '../lib/api';
import { useAuth } from '../lib/auth';
import { DEMO_AUDIT_LOGS } from '../data/syntheticDemo';

export function AdminDashboardPage() {
  const { user, isDemoMode, isServerDemoSession, activeRole } = useAuth();
  const queryClient = useQueryClient();
  const orgId = user?.organisation_id || 'org-lower-basin';

  const [targetUserId, setTargetUserId] = useState('');
  const [targetRole, setTargetRole] = useState<UserRole>('coordinator');
  const [adminMsg, setAdminMsg] = useState<string | null>(null);

  const statusQuery = useQuery({
    queryKey: ['api-status'],
    queryFn: () => apiClient.getStatus(),
    enabled: !isDemoMode,
  });
  const membersQuery = useQuery({
    queryKey: ['org-members', orgId],
    queryFn: () => apiClient.getOrgMembers(orgId),
    enabled: !isDemoMode && Boolean(user),
  });
  const sourcesQuery = useQuery({
    queryKey: ['intelligence-sources'],
    queryFn: () => apiClient.getIntelligenceSources(),
    enabled: !isDemoMode && Boolean(user),
  });
  const aiMetricsQuery = useQuery({
    queryKey: ['ai-gateway-metrics'],
    queryFn: () => apiClient.getAiGatewayMetrics(),
    enabled: !isDemoMode && Boolean(user),
  });
  const auditLogsQuery = useQuery({
    queryKey: ['audit-logs'],
    queryFn: () => apiClient.getAuditLogs(),
    enabled: !isDemoMode && Boolean(user),
  });
  const authEventsQuery = useQuery({
    queryKey: ['auth-events'],
    queryFn: () => apiClient.getAuthEvents(),
    enabled: !isDemoMode && Boolean(user),
  });

  const updateRoleMutation = useMutation({
    mutationFn: () =>
      apiClient.adminUpdateUser(targetUserId.trim(), { role: targetRole }),
    onSuccess: (updated) => {
      setAdminMsg(`Updated ${updated.email} to role '${updated.org_role}'.`);
      setTargetUserId('');
      void queryClient.invalidateQueries({ queryKey: ['org-members', orgId] });
      void queryClient.invalidateQueries({ queryKey: ['audit-logs'] });
    },
    onError: (err) => {
      setAdminMsg(err instanceof Error ? err.message : 'Role update failed');
    },
  });

  const ingestMutation = useMutation({
    mutationFn: () =>
      apiClient.triggerIngest({
        sector: 'Sector 7',
        latitude: 17.4065,
        longitude: 78.4772,
      }),
    onSuccess: (res) => {
      setAdminMsg(`Synced ${res.ingested_count} telemetry records from public sources.`);
      void queryClient.invalidateQueries({ queryKey: ['intelligence-sources'] });
    },
    onError: (err) => {
      setAdminMsg(err instanceof Error ? err.message : 'Feed sync failed');
    },
  });

  const handleRoleUpdate = (e: FormEvent) => {
    e.preventDefault();
    if (!targetUserId.trim()) return;
    updateRoleMutation.mutate();
  };

  const members = membersQuery.data ?? [];
  const sources = sourcesQuery.data ?? [];
  const aiMetrics = aiMetricsQuery.data ?? [];
  const auditLogs = auditLogsQuery.data ?? [];
  const authEvents = authEventsQuery.data ?? [];

  const healthyProviders = aiMetrics.filter((m) => !m.circuit_open).length;
  const securityFlags = authEvents.filter((e) => e.outcome !== 'success').length;

  return (
    <AppShell
      bannerMessage="Synthetic Demonstration Environment — Infrastructure metrics, user roles, and audit logs are simulated."
      roleLabel={`ROLE: ${(activeRole ?? 'administrator').toUpperCase()}`}
      title="System Administration & Governance"
      subtitle="Users, Organisations, RBAC, Data Sources, AI Providers & Security Monitoring"
      headerControls={
        !isDemoMode ? (
          isServerDemoSession ? (
            <Button
              variant="secondary"
              disabled
              title="External upstream ingestion is disabled in public demo sandboxes"
            >
              <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
              External Sources Disabled (Demo)
            </Button>
          ) : (
            <Button
              variant="secondary"
              disabled={ingestMutation.isPending}
              onClick={() => ingestMutation.mutate()}
            >
              <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
              {ingestMutation.isPending ? 'Refreshing...' : 'Refresh Sources'}
            </Button>
          )
        ) : null
      }
      sidebarFooter={
        <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant">
          <div className="flex items-center justify-between">
            <span className="text-label-md text-light-on-surface dark:text-dark-on-surface">
              Oracle DB
            </span>
            <span className="text-label-md text-on-safe-container dark:text-dark-primary">
              {statusQuery.data?.oracle_db.connected ? 'Operational' : 'Ready'}
            </span>
          </div>
          <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
            {orgId}
          </p>
        </div>
      }
    >
      {adminMsg ? (
        <p role="status" className="px-gutter-md py-2 rounded bg-safe-container text-on-safe-container text-label-md">
          {adminMsg}
        </p>
      ) : null}

      {/* Infrastructure & AI Health Cards */}
      <section className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-gutter-md items-stretch">
        <MetricCard
          label="Axum / Tokio API"
          value={statusQuery.data ? statusQuery.data.status : 'operational'}
          icon={<Server className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={
            <Badge tone="safe" className="self-start">
              p95: {statusQuery.data?.p95_latency_ms ?? 42} ms
            </Badge>
          }
        />
        <MetricCard
          label="Organisation Members"
          value={isDemoMode ? '1,482' : String(members.length)}
          icon={<Users className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={
            <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              6-role RBAC enforced
            </span>
          }
        />
        <MetricCard
          label="AI Provider Circuits"
          value={isDemoMode ? '3 / 3 Online' : `${healthyProviders} / ${aiMetrics.length || 3} Healthy`}
          icon={<Cpu className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={<Badge tone="safe" className="self-start">Failover Active</Badge>}
        />
        <MetricCard
          label="Auth Security Alerts"
          value={isDemoMode ? '2 Flagged' : `${securityFlags} Flagged`}
          icon={<ShieldAlert className="w-4 h-4 text-warning-amber" aria-hidden="true" />}
          footer={
            <Badge tone={securityFlags > 0 ? 'warning' : 'safe'} className="self-start">
              {authEvents.length} Recent Auth Events
            </Badge>
          }
        />
      </section>

      <div className="grid grid-cols-1 xl:grid-cols-12 gap-gutter-lg items-start">
        {/* Audit Logs + Security Monitoring */}
        <Card className="xl:col-span-7 overflow-hidden">
          <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
            <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
              Audit Logs &amp; Security Events
            </h2>
            <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Oracle Immutable Trail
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
                {isDemoMode ? (
                  DEMO_AUDIT_LOGS.map((entry) => (
                    <tr key={`${entry.timestamp}-${entry.actor}`}>
                      <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">
                        {entry.timestamp}
                      </td>
                      <td className="px-gutter-md py-3 text-body-md">{entry.actor}</td>
                      <td className="px-gutter-md py-3 text-body-md">{entry.action}</td>
                      <td className="px-gutter-md py-3">
                        <Badge tone={entry.variant}>{entry.outcome}</Badge>
                      </td>
                    </tr>
                  ))
                ) : auditLogs.length === 0 ? (
                  <tr>
                    <td colSpan={4} className="px-gutter-md py-4 text-body-md">
                      No audit records recorded yet.
                    </td>
                  </tr>
                ) : (
                  auditLogs.slice(0, 15).map((entry) => (
                    <tr key={entry.id}>
                      <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">
                        {entry.created_at}
                      </td>
                      <td className="px-gutter-md py-3 text-body-md">
                        {entry.actor_id.slice(0, 8)} ({entry.actor_role})
                      </td>
                      <td className="px-gutter-md py-3 text-body-md">{entry.action_text}</td>
                      <td className="px-gutter-md py-3">
                        <Badge tone={entry.outcome === 'success' ? 'safe' : 'warning'}>
                          {entry.outcome}
                        </Badge>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </Card>

        {/* Organisation Members, Role Assignment, Data Sources & AI Health */}
        <div className="xl:col-span-5 flex flex-col gap-gutter-lg">
          {!isDemoMode ? (
            <Card className="p-gutter-lg flex flex-col gap-gutter-sm">
              <h2 className="font-title text-title-md">
                Organisation Users &amp; Role Assignment ({members.length})
              </h2>
              <form className="flex flex-wrap gap-2" onSubmit={handleRoleUpdate}>
                <select
                  aria-label="Select member"
                  value={targetUserId}
                  onChange={(e) => setTargetUserId(e.target.value)}
                  className="flex-1 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 text-body-md"
                >
                  <option value="">Select user...</option>
                  {members.map((m) => (
                    <option key={m.user_id} value={m.user_id}>
                      {m.email} ({m.org_role})
                    </option>
                  ))}
                </select>
                <select
                  aria-label="Target role"
                  value={targetRole}
                  onChange={(e) => setTargetRole(e.target.value as UserRole)}
                  className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 text-body-md"
                >
                  <option value="resident">resident</option>
                  <option value="coordinator">coordinator</option>
                  <option value="administrator">administrator</option>
                </select>
                <Button type="submit" disabled={!targetUserId || updateRoleMutation.isPending}>
                  Assign Role
                </Button>
              </form>
            </Card>
          ) : null}

          <Card className="p-gutter-lg flex flex-col gap-gutter-sm">
            <h2 className="font-title text-title-md">
              Data Sources &amp; AI Gateway Health
            </h2>
            {sources.map((src) => (
              <div
                key={src.source_code}
                className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between"
              >
                <div>
                  <p className="text-body-md font-semibold">{src.source_code}</p>
                  <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    {src.license_type} •{' '}
                    {src.freshness_seconds != null ? `${src.freshness_seconds}s ago` : 'Not synced'}
                  </p>
                </div>
                <Badge tone={src.status === 'active' ? 'safe' : 'warning'}>{src.status}</Badge>
              </div>
            ))}
            {aiMetrics.map((m) => (
              <div
                key={m.provider}
                className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between"
              >
                <div>
                  <p className="text-body-md font-semibold uppercase">{m.provider}</p>
                  <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Calls: {m.total_calls} • Failures: {m.total_failures} • 429s: {m.total_rate_limits}
                  </p>
                </div>
                <Badge tone={m.circuit_open ? 'critical' : 'safe'}>
                  {m.circuit_open ? 'Circuit Open' : 'Healthy'}
                </Badge>
              </div>
            ))}
          </Card>
        </div>
      </div>
    </AppShell>
  );
}
