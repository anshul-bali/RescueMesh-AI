import { useEffect, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Play, Square } from 'lucide-react';
import { AppShell } from '../components/layout/AppShell';
import { Badge, type BadgeTone } from '../components/ui/Badge';
import { Button } from '../components/ui/Button';
import { Card } from '../components/ui/Card';
import { apiClient } from '../lib/api';
import { useAuth } from '../lib/auth';
import { DEMO_AGENT_EXECUTION_HISTORY, DEMO_AGENT_PIPELINE } from '../data/syntheticDemo';

export function AiOperationsCentrePage() {
  const { user, isDemoMode, activeRole } = useAuth();
  const queryClient = useQueryClient();

  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [sectorInput, setSectorInput] = useState('Sector 7');
  const [opFeedback, setOpFeedback] = useState<string | null>(null);

  const runsQuery = useQuery({
    queryKey: ['agent-runs'],
    queryFn: () => apiClient.getAgentRuns(),
    enabled: !isDemoMode && Boolean(user),
  });

  const activeRunId = selectedRunId ?? runsQuery.data?.[0]?.id ?? null;

  const detailQuery = useQuery({
    queryKey: ['agent-run-detail', activeRunId],
    queryFn: () => apiClient.getAgentRunDetail(activeRunId!),
    enabled: !isDemoMode && Boolean(user) && Boolean(activeRunId),
  });

  useEffect(() => {
    if (!selectedRunId && runsQuery.data && runsQuery.data.length > 0) {
      setSelectedRunId(runsQuery.data[0].id);
    }
  }, [runsQuery.data, selectedRunId]);

  const startRunMutation = useMutation({
    mutationFn: () =>
      apiClient.startAgentRun(
        {
          sector: sectorInput.trim() || 'Sector 7',
          disaster_event_id: 'evt-inc-0841',
          latitude: 17.4065,
          longitude: 78.4772,
          trigger_live_ingestion: false,
        },
        true,
      ),
    onSuccess: (res) => {
      setSelectedRunId(res.run.id);
      setOpFeedback(`Pipeline run ${res.run.trace_id} completed stage '${res.run.status}'.`);
      void queryClient.invalidateQueries({ queryKey: ['agent-runs'] });
      void queryClient.invalidateQueries({ queryKey: ['agent-run-detail', res.run.id] });
      void queryClient.invalidateQueries({ queryKey: ['proposals'] });
    },
    onError: (err) => {
      setOpFeedback(err instanceof Error ? err.message : 'Failed to start agent pipeline');
    },
  });

  const cancelMutation = useMutation({
    mutationFn: (id: string) => apiClient.cancelAgentRun(id),
    onSuccess: (res) => {
      setOpFeedback(`Run ${res.trace_id} cancelled.`);
      void queryClient.invalidateQueries({ queryKey: ['agent-runs'] });
      void queryClient.invalidateQueries({ queryKey: ['agent-run-detail', res.id] });
    },
  });

  const runs = runsQuery.data ?? [];
  const detail = detailQuery.data;

  return (
    <AppShell
      bannerMessage="Synthetic Demonstration Environment — Agent telemetry, latencies, and execution traces are simulated."
      roleLabel={`ROLE: ${(activeRole ?? 'coordinator').toUpperCase()}`}
      switchTo="/auth"
      title="AI Operations Centre"
      subtitle="Four-Agent Collaborative Pipeline • Evidence, Preparedness, Coordination, Verification"
      headerControls={
        !isDemoMode ? (
          <div className="flex items-center gap-2">
            <input
              type="text"
              aria-label="Target sector"
              value={sectorInput}
              onChange={(e) => setSectorInput(e.target.value)}
              className="w-32 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 text-label-md"
            />
            <Button
              disabled={startRunMutation.isPending}
              onClick={() => startRunMutation.mutate()}
            >
              <Play className="w-3.5 h-3.5" aria-hidden="true" />
              {startRunMutation.isPending ? 'Running Pipeline...' : 'Run Agent Pipeline'}
            </Button>
          </div>
        ) : null
      }
      sidebarFooter={
        <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant">
          <div className="flex items-center justify-between">
            <span className="text-label-md text-light-on-surface dark:text-dark-on-surface">
              Pipeline Run
            </span>
            <span className="font-mono text-label-md text-on-safe-container dark:text-dark-primary tabular-nums uppercase">
              {detail?.run.status ?? (isDemoMode ? 'DEMO' : 'IDLE')}
            </span>
          </div>
          <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1 tabular-nums">
            {detail ? detail.run.trace_id : isDemoMode ? 'Trace #TR-90482' : 'No run selected'}
          </p>
        </div>
      }
    >
      {opFeedback ? (
        <p role="status" className="px-gutter-md py-2 rounded bg-safe-container text-on-safe-container text-label-md">
          {opFeedback}
        </p>
      ) : null}

      {/* Collaboration Chain */}
      <section
        aria-label="Agent collaboration pipeline"
        className="bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-md"
      >
        <div className="flex flex-wrap items-center justify-between gap-gutter-sm mb-gutter-md">
          <div className="flex flex-wrap items-center gap-gutter-sm">
            <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
              {detail
                ? `Execution Trace ${detail.run.trace_id} (${detail.run.status})`
                : 'Four-Agent Orchestration Graph'}
            </h2>
            {!isDemoMode && runs.length > 0 ? (
              <select
                aria-label="Select pipeline run"
                value={activeRunId ?? ''}
                onChange={(e) => setSelectedRunId(e.target.value)}
                className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1 font-mono text-label-md"
              >
                {runs.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.trace_id} • {r.status} ({r.started_at})
                  </option>
                ))}
              </select>
            ) : null}
          </div>

          <div className="flex items-center gap-gutter-sm">
            <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
              {detail
                ? `Total Latency: ${detail.run.total_latency_ms} ms`
                : isDemoMode
                  ? 'Total Pipeline Latency: 1,420 ms'
                  : 'Select or run a workflow'}
            </span>
            {detail && detail.run.status !== 'cancelled' && detail.run.status !== 'completed' ? (
              <Button
                variant="secondary"
                disabled={cancelMutation.isPending}
                onClick={() => cancelMutation.mutate(detail.run.id)}
              >
                <Square className="w-3.5 h-3.5" aria-hidden="true" />
                Cancel Run
              </Button>
            ) : null}
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-gutter-md items-stretch">
          {isDemoMode ? (
            DEMO_AGENT_PIPELINE.map((agent) => (
              <article
                key={agent.step}
                className={`h-full bg-light-surface dark:bg-dark-surface border ${
                  agent.highlighted
                    ? 'border-teal'
                    : 'border-light-outline-variant dark:border-dark-outline-variant'
                } rounded-md p-gutter-md flex flex-col justify-between gap-gutter-sm`}
              >
                <div className="flex flex-col gap-gutter-sm">
                  <div className="flex items-center justify-between">
                    <span className="font-mono text-label-md text-light-primary dark:text-dark-primary">
                      {agent.step}
                    </span>
                    <Badge tone={agent.statusVariant}>{agent.status}</Badge>
                  </div>
                  <p className="text-body-md font-semibold">{agent.headline}</p>
                  <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    {agent.output}
                  </p>
                </div>
              </article>
            ))
          ) : detailQuery.isLoading ? (
            <p className="col-span-4 text-body-md">Loading persisted agent events from Oracle...</p>
          ) : (detail?.events.length ?? 0) === 0 ? (
            <p className="col-span-4 text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              No persisted agent runs yet. Click &ldquo;Run Agent Pipeline&rdquo; above to execute Evidence, Preparedness, and Coordination agents.
            </p>
          ) : (
            detail!.events.map((ev) => {
              const summaryText =
                (ev.output_summary.decision_summary as string) ||
                (ev.output_summary.headline as string) ||
                JSON.stringify(ev.output_summary);
              const modelUsed = (ev.output_summary.model_used as string) || 'rule_engine';
              const tone: BadgeTone = ev.status === 'completed' ? 'safe' : 'warning';
              return (
                <article
                  key={ev.id}
                  className="h-full bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-md flex flex-col justify-between gap-gutter-sm"
                >
                  <div className="flex flex-col gap-gutter-sm">
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-label-md text-light-primary dark:text-dark-primary">
                        0{ev.step_order} • {ev.agent_name.toUpperCase()}
                      </span>
                      <Badge tone={tone}>{ev.status}</Badge>
                    </div>
                    <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      {summaryText}
                    </p>
                  </div>
                  <div className="pt-gutter-sm border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-col gap-1 font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
                    <div className="flex justify-between">
                      <span>Confidence:</span>
                      <span className="text-on-safe-container dark:text-safe-green">
                        {ev.confidence_pct.toFixed(0)}%
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span>Model:</span>
                      <span className="truncate max-w-[140px]">{modelUsed}</span>
                    </div>
                  </div>
                </article>
              );
            })
          )}
        </div>
      </section>

      {/* AI Provider Execution & Latency Logs */}
      <Card className="overflow-hidden">
        <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
          <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
            AI Provider Execution &amp; Latency Logs
          </h2>
          <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Oracle AI_PROVIDER_LOGS
          </span>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse">
            <thead className="bg-light-surface-container dark:bg-dark-surface-container border-b border-light-outline-variant dark:border-dark-outline-variant">
              <tr>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md">Timestamp (UTC)</th>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md">Provider</th>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md">Model</th>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md">Latency / Retries</th>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md">Status</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
              {isDemoMode ? (
                DEMO_AGENT_EXECUTION_HISTORY.map((row) => (
                  <tr key={`${row.timestamp}-${row.agent}`}>
                    <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">
                      {row.timestamp}
                    </td>
                    <td className="px-gutter-md py-3 text-body-md font-semibold">{row.agent}</td>
                    <td className="px-gutter-md py-3 text-body-md">{row.provider}</td>
                    <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">
                      {row.latency}
                    </td>
                    <td className="px-gutter-md py-3">
                      <Badge tone={row.variant}>{row.status}</Badge>
                    </td>
                  </tr>
                ))
              ) : (detail?.provider_logs.length ?? 0) === 0 ? (
                <tr>
                  <td colSpan={5} className="px-gutter-md py-4 text-body-md">
                    No provider telemetry recorded for this run yet.
                  </td>
                </tr>
              ) : (
                detail!.provider_logs.map((log) => (
                  <tr key={log.id}>
                    <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">
                      {log.created_at}
                    </td>
                    <td className="px-gutter-md py-3 text-body-md font-semibold uppercase">
                      {log.provider}
                    </td>
                    <td className="px-gutter-md py-3 font-mono text-mono-md">{log.model_name}</td>
                    <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">
                      {log.latency_ms} ms / {log.retry_count} retry
                    </td>
                    <td className="px-gutter-md py-3">
                      <Badge tone={log.status === 'success' ? 'safe' : 'warning'}>
                        {log.status}
                      </Badge>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </Card>
    </AppShell>
  );
}
