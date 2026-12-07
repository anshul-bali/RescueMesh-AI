import { AppShell } from '../components/layout/AppShell';
import { Badge } from '../components/ui/Badge';
import { Card } from '../components/ui/Card';
import { DEMO_AGENT_EXECUTION_HISTORY, DEMO_AGENT_PIPELINE } from '../data/syntheticDemo';

export function AiOperationsCentrePage() {
  return (
    <AppShell
      bannerMessage="Synthetic Demonstration Environment — Agent telemetry, latencies, and execution traces are simulated."
      roleLabel="ROLE: COORDINATOR DEMO"
      switchTo="/auth"
      title="AI Operations Centre"
      subtitle="Four-Agent Collaborative Pipeline • Evidence, Preparedness, Coordination, Verification"
      sidebarFooter={
        <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant">
          <div className="flex items-center justify-between">
            <span className="text-label-md text-light-on-surface dark:text-dark-on-surface">Pipeline Run</span>
            <span className="font-mono text-label-md text-on-safe-container dark:text-dark-primary tabular-nums">
              ACTIVE
            </span>
          </div>
          <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1 tabular-nums">
            Trace #TR-90482
          </p>
        </div>
      }
    >
      {/* Pipeline Flow Connector Banner */}
      <section aria-label="Agent collaboration pipeline" className="bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-md">
        <div className="flex flex-wrap items-center justify-between gap-gutter-sm mb-gutter-md">
          <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
            Live Collaboration Chain — Incident INC-0841
          </h2>
          <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
            Total Pipeline Latency: 1,420 ms
          </span>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-gutter-md items-stretch">
          {DEMO_AGENT_PIPELINE.map((agent) => (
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
                <p className="text-body-md font-semibold text-light-on-surface dark:text-dark-on-surface">
                  {agent.headline}
                </p>
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  {agent.output}
                </p>
              </div>
              <div className="pt-gutter-sm border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-col gap-1 font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
                <div className="flex justify-between">
                  <span>Refs:</span>
                  <span>{agent.refs}</span>
                </div>
                <div className="flex justify-between">
                  <span>Confidence:</span>
                  <span className="text-on-safe-container dark:text-safe-green">{agent.confidence}</span>
                </div>
                <div className="flex justify-between">
                  <span>Provider:</span>
                  <span>{agent.provider}</span>
                </div>
                <div className="flex justify-between">
                  <span>Latency / Retry:</span>
                  <span>{agent.latencyRetry}</span>
                </div>
              </div>
            </article>
          ))}
        </div>
      </section>

      {/* Agent Execution History Table */}
      <Card className="overflow-hidden">
        <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
          <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
            Recent Agent Execution History
          </h2>
          <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Oracle Autonomous AI Database Audit Log
          </span>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse">
            <thead className="bg-light-surface-container dark:bg-dark-surface-container border-b border-light-outline-variant dark:border-dark-outline-variant">
              <tr>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Timestamp (UTC)
                </th>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Agent
                </th>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Operation
                </th>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Provider
                </th>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Latency
                </th>
                <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Status
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
              {DEMO_AGENT_EXECUTION_HISTORY.map((row) => (
                <tr key={`${row.timestamp}-${row.agent}`}>
                  <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">{row.timestamp}</td>
                  <td className="px-gutter-md py-3 text-body-md font-semibold">{row.agent}</td>
                  <td className="px-gutter-md py-3 text-body-md">{row.operation}</td>
                  <td className="px-gutter-md py-3 text-body-md">{row.provider}</td>
                  <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">{row.latency}</td>
                  <td className="px-gutter-md py-3">
                    <Badge tone={row.variant}>{row.status}</Badge>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Card>
    </AppShell>
  );
}
