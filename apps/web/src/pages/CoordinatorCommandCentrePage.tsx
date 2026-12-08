import { useState, type FormEvent } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import { Building2, Maximize2, RefreshCw, ShieldCheck, Siren, Users } from 'lucide-react';
import { AppShell } from '../components/layout/AppShell';
import { Badge, type BadgeTone } from '../components/ui/Badge';
import { Button } from '../components/ui/Button';
import { Card, MetricCard } from '../components/ui/Card';
import { ResilientImage } from '../components/ui/ResilientImage';
import { apiClient, type IncidentRecord, type ProposalRecord } from '../lib/api';
import { useAuth } from '../lib/auth';
import {
  DEMO_INCIDENTS,
  DEMO_PROPOSALS,
  STITCH_LOWER_BASIN_MAP_URL,
} from '../data/syntheticDemo';

const SEVERITY_TONE: Record<string, BadgeTone> = {
  Critical: 'critical',
  High: 'high',
  Advisory: 'warning',
};

const URGENCY_TONE: Record<string, BadgeTone> = {
  Urgent: 'critical',
  High: 'high',
  Advisory: 'warning',
};

export function CoordinatorCommandCentrePage() {
  const { user, isDemoMode, isServerDemoSession, activeRole } = useAuth();
  const queryClient = useQueryClient();

  const [demoProposals, setDemoProposals] = useState<ProposalRecord[]>(DEMO_PROPOSALS);
  const [actionError, setActionError] = useState<string | null>(null);
  const [actionMsg, setActionMsg] = useState<string | null>(null);

  // Create incident form state
  const [evtCode, setEvtCode] = useState('');
  const [evtTitle, setEvtTitle] = useState('');
  const [evtSector, setEvtSector] = useState('Sector 7');
  const [evtSeverity, setEvtSeverity] = useState('High');

  // Verification workflow form state
  const [verifyTaskId, setVerifyTaskId] = useState('');
  const [verifyNotes, setVerifyNotes] = useState('');
  const [verifyEvidenceId, setVerifyEvidenceId] = useState('');

  const incidentsQuery = useQuery({
    queryKey: ['incidents'],
    queryFn: () => apiClient.getIncidents(),
    enabled: !isDemoMode && Boolean(user),
  });
  const proposalsQuery = useQuery({
    queryKey: ['proposals'],
    queryFn: () => apiClient.getProposals(),
    enabled: !isDemoMode && Boolean(user),
  });
  const assistanceQuery = useQuery({
    queryKey: ['assistance-queue'],
    queryFn: () => apiClient.getAssistanceQueue(),
    enabled: !isDemoMode && Boolean(user),
  });
  const sheltersQuery = useQuery({
    queryKey: ['shelters'],
    queryFn: () => apiClient.getShelters(),
    enabled: !isDemoMode && Boolean(user),
  });
  const teamsQuery = useQuery({
    queryKey: ['teams'],
    queryFn: () => apiClient.getTeams(),
    enabled: !isDemoMode && Boolean(user),
  });
  const resourcesQuery = useQuery({
    queryKey: ['resources'],
    queryFn: () => apiClient.getResources(),
    enabled: !isDemoMode && Boolean(user),
  });
  const evidenceQuery = useQuery({
    queryKey: ['evidence'],
    queryFn: () => apiClient.getEvidence(),
    enabled: !isDemoMode && Boolean(user),
  });
  const verificationsQuery = useQuery({
    queryKey: ['verifications'],
    queryFn: () => apiClient.getVerifications(),
    enabled: !isDemoMode && Boolean(user),
  });
  const statusQuery = useQuery({
    queryKey: ['api-status'],
    queryFn: () => apiClient.getStatus(),
    enabled: !isDemoMode,
  });

  const decideMutation = useMutation({
    mutationFn: ({ id, decision }: { id: string; decision: 'approved' | 'rejected' }) =>
      decision === 'approved' ? apiClient.approveProposal(id) : apiClient.rejectProposal(id),
    onSuccess: (updated) => {
      setActionError(null);
      setActionMsg(`Task ${updated.id} marked '${updated.status}' in Oracle TASK_APPROVALS.`);
      void queryClient.invalidateQueries({ queryKey: ['proposals'] });
    },
    onError: (err) => {
      setActionError(err instanceof Error ? err.message : 'Approval failed');
    },
  });

  const createIncidentMutation = useMutation({
    mutationFn: () =>
      apiClient.createDisasterEvent({
        code: evtCode.trim(),
        title: evtTitle.trim(),
        hazard_type: 'flood',
        sector: evtSector.trim(),
        severity: evtSeverity,
      }),
    onSuccess: (created) => {
      setEvtCode('');
      setEvtTitle('');
      setActionError(null);
      setActionMsg(`Incident ${created.code} persisted in Oracle DISASTER_EVENTS.`);
      void queryClient.invalidateQueries({ queryKey: ['incidents'] });
    },
    onError: (err) => {
      setActionError(err instanceof Error ? err.message : 'Failed to create incident');
    },
  });

  const ingestMutation = useMutation({
    mutationFn: () =>
      apiClient.triggerIngest({
        sector: evtSector,
        latitude: 17.4065,
        longitude: 78.4772,
      }),
    onSuccess: (res) => {
      setActionError(null);
      setActionMsg(
        `Ingested ${res.ingested_count} normalized evidence records (${res.highest_severity}).`,
      );
      void queryClient.invalidateQueries({ queryKey: ['evidence'] });
    },
    onError: (err) => {
      setActionError(err instanceof Error ? err.message : 'Ingestion cycle failed');
    },
  });

  const verifyMutation = useMutation({
    mutationFn: () =>
      apiClient.submitVerification({
        task_id: verifyTaskId.trim(),
        completion_notes: verifyNotes.trim(),
        evidence_ids: verifyEvidenceId.trim() ? [verifyEvidenceId.trim()] : [],
      }),
    onSuccess: (res) => {
      setVerifyNotes('');
      setActionError(null);
      setActionMsg(
        `Verification recorded: ${res.record.outcome.toUpperCase()} (confidence ${res.record.confidence_pct.toFixed(0)}%).`,
      );
      void queryClient.invalidateQueries({ queryKey: ['verifications'] });
      void queryClient.invalidateQueries({ queryKey: ['proposals'] });
    },
    onError: (err) => {
      setActionError(err instanceof Error ? err.message : 'Verification failed');
    },
  });

  const handleDecision = (id: string, decision: 'approved' | 'rejected') => {
    if (isDemoMode) {
      setDemoProposals((prev) =>
        prev.map((p) => (p.id === id ? { ...p, status: decision } : p)),
      );
      return;
    }
    decideMutation.mutate({ id, decision });
  };

  const handleCreateIncident = (e: FormEvent) => {
    e.preventDefault();
    if (!evtCode.trim() || !evtTitle.trim()) {
      setActionError('Incident code and title are required.');
      return;
    }
    createIncidentMutation.mutate();
  };

  const handleVerifySubmit = (e: FormEvent) => {
    e.preventDefault();
    if (!verifyTaskId.trim() || !verifyNotes.trim()) {
      setActionError('Select a task ID and enter completion notes.');
      return;
    }
    verifyMutation.mutate();
  };

  const incidents: IncidentRecord[] = isDemoMode ? DEMO_INCIDENTS : (incidentsQuery.data ?? []);
  const proposals: ProposalRecord[] = isDemoMode ? demoProposals : (proposalsQuery.data ?? []);
  const assistance = assistanceQuery.data ?? [];
  const shelters = sheltersQuery.data ?? [];
  const teams = teamsQuery.data ?? [];
  const resources = resourcesQuery.data ?? [];
  const evidence = evidenceQuery.data ?? [];
  const verifications = verificationsQuery.data ?? [];

  const pendingProposals = proposals.filter(
    (p) => p.status === 'proposed' || p.status === 'pending',
  );
  const totalOpenBeds = shelters.reduce((acc, s) => acc + s.available_beds, 0);
  const latestEvidence = evidence[0];

  return (
    <AppShell
      bannerMessage="Synthetic Demonstration Environment — Sample incidents, shelters, and agent proposals are simulated."
      roleLabel={`ROLE: ${(activeRole ?? 'coordinator').toUpperCase()}`}
      switchTo="/auth"
      title="Emergency Operations Command Centre"
      subtitle="Live Disaster Intelligence • Assistance Triage • Human Approval & Verification"
      headerControls={
        !isDemoMode ? (
          isServerDemoSession ? (
            <Button
              variant="secondary"
              disabled
              title="External upstream feeds are disabled in public demo; use Explore Demo synthetic telemetry"
            >
              <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
              External Feeds Disabled (Demo)
            </Button>
          ) : (
            <Button
              variant="secondary"
              disabled={ingestMutation.isPending}
              onClick={() => ingestMutation.mutate()}
            >
              <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
              {ingestMutation.isPending ? 'Ingesting Feeds...' : 'Sync Weather & Hazard Feeds'}
            </Button>
          )
        ) : null
      }
      sidebarFooter={
        <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant">
          <div className="flex items-center justify-between">
            <span className="text-label-md text-light-on-surface dark:text-dark-on-surface">
              API Core
            </span>
            <span className="inline-flex items-center gap-1 text-label-md text-on-safe-container dark:text-dark-primary">
              <span className="w-2 h-2 rounded-full bg-safe-green" aria-hidden="true" />
              {statusQuery.data?.oracle_db.connected ? 'Oracle Ready' : 'Connected'}
            </span>
          </div>
          <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1 tabular-nums">
            Axum REST • {statusQuery.data?.p95_latency_ms ?? 42} ms
          </p>
        </div>
      }
    >
      {actionError ? (
        <p
          role="alert"
          className="px-gutter-md py-2 rounded bg-critical-container text-on-critical-container text-label-md"
        >
          {actionError}
        </p>
      ) : null}
      {actionMsg ? (
        <p
          role="status"
          className="px-gutter-md py-2 rounded bg-safe-container text-on-safe-container text-label-md"
        >
          {actionMsg}
        </p>
      ) : null}

      {/* Top Operational Metrics */}
      <section
        aria-label="Operational summary"
        className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-gutter-md items-stretch"
      >
        <MetricCard
          label="Active Incidents"
          value={String(incidents.length)}
          icon={<Siren className="w-4 h-4 text-critical-red" aria-hidden="true" />}
          footer={
            <Badge tone="critical" className="self-start">
              {incidents.filter((i) => i.severity === 'Critical').length} Critical
            </Badge>
          }
        />
        <MetricCard
          label="Assistance Queue"
          value={isDemoMode ? '28' : String(assistance.length)}
          icon={<Users className="w-4 h-4 text-high-severity-orange" aria-hidden="true" />}
          footer={
            <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              {assistance.filter((a) => a.status === 'queued').length} awaiting triage
            </span>
          }
        />
        <MetricCard
          label="Shelter Capacity"
          value={isDemoMode ? '642 beds' : `${totalOpenBeds} beds`}
          icon={<Building2 className="w-4 h-4 text-safe-green" aria-hidden="true" />}
          footer={
            <Badge tone="safe" className="self-start">
              {shelters.filter((s) => s.status === 'Open').length} Shelters Open
            </Badge>
          }
        />
        <MetricCard
          label="AI Pending Approvals"
          value={String(pendingProposals.length)}
          icon={<ShieldCheck className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={
            <span className="text-label-md text-light-primary dark:text-dark-primary">
              Human sign-off required
            </span>
          }
        />
      </section>

      {/* Main Split */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-gutter-lg items-start">
        {/* Left 8 Cols */}
        <div className="xl:col-span-8 flex flex-col gap-gutter-lg">
          <Card className="overflow-hidden">
            <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
              <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                Live Incident Overview &amp; Provenance
              </h2>
              <Link
                to="/map"
                className="text-label-lg text-light-primary dark:text-dark-primary hover:underline inline-flex items-center gap-1"
              >
                <span>Full Map View</span>
                <Maximize2 className="w-3.5 h-3.5" aria-hidden="true" />
              </Link>
            </div>
            <div className="relative">
              <ResilientImage
                src={STITCH_LOWER_BASIN_MAP_URL}
                alt="Lower Basin operational incident map"
                className="w-full h-56 object-cover"
                fallbackLabel="Live Incident Map"
              />
              <div className="p-gutter-sm bg-light-surface-container dark:bg-dark-surface-container border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-sm">
                <div className="flex flex-wrap items-center gap-gutter-md text-label-md">
                  <Badge tone="critical">{incidents.length} Tracked Incidents</Badge>
                  <Badge tone="high">{teams.length} Response Teams</Badge>
                  <Badge tone="safe">{resources.length} Resource Stockpiles</Badge>
                </div>
                <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
                  {latestEvidence
                    ? `${latestEvidence.source_code}: ${latestEvidence.freshness_seconds}s old`
                    : 'No live evidence ingested yet'}
                </span>
              </div>
            </div>
          </Card>

          <Card className="overflow-hidden">
            <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
              <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                Live Incident Queue
              </h2>
              <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Sorted by severity
              </span>
            </div>
            {incidentsQuery.isLoading ? (
              <p className="p-gutter-md text-body-md">Loading incidents from Oracle...</p>
            ) : incidents.length === 0 ? (
              <p className="p-gutter-md text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                No active incidents recorded in Oracle DISASTER_EVENTS.
              </p>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-left border-collapse">
                  <thead className="bg-light-surface-container dark:bg-dark-surface-container border-b border-light-outline-variant dark:border-dark-outline-variant">
                    <tr>
                      <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        ID
                      </th>
                      <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        Incident &amp; Sector
                      </th>
                      <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        Severity
                      </th>
                      <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        Status
                      </th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
                    {incidents.map((inc) => (
                      <tr key={inc.id}>
                        <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">
                          {inc.id}
                        </td>
                        <td className="px-gutter-md py-3 text-body-md">
                          {inc.title} ({inc.sector})
                        </td>
                        <td className="px-gutter-md py-3">
                          <Badge tone={SEVERITY_TONE[inc.severity] ?? 'neutral'}>
                            {inc.severity}
                          </Badge>
                        </td>
                        <td className="px-gutter-md py-3 text-label-md">
                          {inc.verification_label}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </Card>

          {/* Incident Creation + Resource Inventory + Verification Workflow */}
          {!isDemoMode ? (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-gutter-md">
              <Card className="p-gutter-md flex flex-col gap-gutter-sm">
                <h2 className="font-title text-title-md">Log New Incident</h2>
                <form className="flex flex-col gap-2" onSubmit={handleCreateIncident}>
                  <input
                    type="text"
                    aria-label="Incident code"
                    value={evtCode}
                    onChange={(e) => setEvtCode(e.target.value)}
                    placeholder="Code (e.g. INC-0901)"
                    className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 font-mono text-mono-md"
                  />
                  <input
                    type="text"
                    aria-label="Incident title"
                    value={evtTitle}
                    onChange={(e) => setEvtTitle(e.target.value)}
                    placeholder="Title"
                    className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 text-body-md"
                  />
                  <div className="flex gap-2">
                    <input
                      type="text"
                      aria-label="Sector"
                      value={evtSector}
                      onChange={(e) => setEvtSector(e.target.value)}
                      placeholder="Sector"
                      className="flex-1 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 text-body-md"
                    />
                    <select
                      aria-label="Severity"
                      value={evtSeverity}
                      onChange={(e) => setEvtSeverity(e.target.value)}
                      className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 text-body-md"
                    >
                      <option>Critical</option>
                      <option>High</option>
                      <option>Advisory</option>
                    </select>
                  </div>
                  <Button type="submit" disabled={createIncidentMutation.isPending}>
                    {createIncidentMutation.isPending ? 'Saving...' : 'Create Incident'}
                  </Button>
                </form>
              </Card>

              <Card className="p-gutter-md flex flex-col gap-gutter-sm">
                <h2 className="font-title text-title-md">Task Verification Agent</h2>
                <form className="flex flex-col gap-2" onSubmit={handleVerifySubmit}>
                  <input
                    type="text"
                    aria-label="Task ID to verify"
                    value={verifyTaskId}
                    onChange={(e) => setVerifyTaskId(e.target.value)}
                    placeholder="Approved Task ID (e.g. TASK-...)"
                    className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 font-mono text-mono-md"
                  />
                  <input
                    type="text"
                    aria-label="Evidence record ID"
                    value={verifyEvidenceId}
                    onChange={(e) => setVerifyEvidenceId(e.target.value)}
                    placeholder="Optional Evidence Record ID"
                    className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 font-mono text-mono-md"
                  />
                  <input
                    type="text"
                    aria-label="Field completion notes"
                    value={verifyNotes}
                    onChange={(e) => setVerifyNotes(e.target.value)}
                    placeholder="Field completion notes"
                    className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 text-body-md"
                  />
                  <Button type="submit" disabled={verifyMutation.isPending}>
                    {verifyMutation.isPending ? 'Verifying...' : 'Run Verification Agent'}
                  </Button>
                </form>
                <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  {verifications.length} verification record(s) logged
                </p>
              </Card>
            </div>
          ) : null}
        </div>

        {/* Right 4 Cols: AI-Proposed Tasks */}
        <aside className="xl:col-span-4 flex flex-col gap-gutter-md">
          <div className="flex items-center justify-between">
            <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
              AI-Proposed Tasks
            </h2>
            <span className="font-mono text-label-md text-light-primary dark:text-dark-primary">
              Human Approval
            </span>
          </div>

          {proposalsQuery.isLoading ? (
            <Card className="p-gutter-md text-body-md">Loading AI coordination proposals...</Card>
          ) : proposals.length === 0 ? (
            <Card className="p-gutter-md text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              No pending AI coordination tasks. Run a workflow in AI Operations to generate proposals.
            </Card>
          ) : (
            proposals.map((prop) => {
              const isPending = prop.status === 'proposed' || prop.status === 'pending';
              return (
                <Card key={prop.id} className="p-gutter-md flex flex-col gap-gutter-sm">
                  <header className="flex items-start justify-between gap-2">
                    <div>
                      <h3 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                        {prop.title}
                      </h3>
                      <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        {prop.id} • {prop.agent}
                      </p>
                    </div>
                    <Badge tone={URGENCY_TONE[prop.urgency] ?? 'warning'}>{prop.urgency}</Badge>
                  </header>
                  <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    {prop.description}
                  </p>
                  <footer className="flex items-center gap-gutter-sm pt-2 border-t border-light-outline-variant dark:border-dark-outline-variant">
                    <Button
                      className="flex-1 px-3 py-2"
                      disabled={!isPending || decideMutation.isPending}
                      onClick={() => handleDecision(prop.id, 'approved')}
                    >
                      {prop.status === 'approved' || prop.status === 'completed'
                        ? 'Approved'
                        : prop.action_label}
                    </Button>
                    <Button
                      variant="secondary"
                      className="px-3 py-2"
                      disabled={!isPending || decideMutation.isPending}
                      onClick={() => handleDecision(prop.id, 'rejected')}
                    >
                      {prop.status === 'rejected' ? 'Rejected' : 'Reject'}
                    </Button>
                  </footer>
                </Card>
              );
            })
          )}

          {!isDemoMode ? (
            <Card className="p-gutter-md flex flex-col gap-2">
              <h3 className="text-label-lg">Assistance Queue ({assistance.length})</h3>
              {assistance.slice(0, 4).map((req) => (
                <div key={req.id} className="flex justify-between text-label-md">
                  <span className="font-mono">
                    {req.id} • {req.assistance_type}
                  </span>
                  <Badge tone={req.status === 'queued' ? 'warning' : 'safe'}>{req.status}</Badge>
                </div>
              ))}
            </Card>
          ) : null}
        </aside>
      </div>
    </AppShell>
  );
}
