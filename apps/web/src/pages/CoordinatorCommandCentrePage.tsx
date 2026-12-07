import { useState } from 'react';
import { Link } from 'react-router-dom';
import { Building2, Maximize2, ShieldCheck, Siren, Users } from 'lucide-react';
import { AppShell } from '../components/layout/AppShell';
import { Badge, type BadgeTone } from '../components/ui/Badge';
import { Button } from '../components/ui/Button';
import { Card, MetricCard } from '../components/ui/Card';
import { ResilientImage } from '../components/ui/ResilientImage';
import { apiClient, type ProposalRecord } from '../lib/api';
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
  const [proposals, setProposals] = useState<ProposalRecord[]>(DEMO_PROPOSALS);

  const handleDecision = async (id: string, decision: 'approved' | 'rejected') => {
    setProposals((prev) => prev.map((p) => (p.id === id ? { ...p, status: decision } : p)));
    try {
      if (decision === 'approved') {
        await apiClient.approveProposal(id);
      } else {
        await apiClient.rejectProposal(id);
      }
    } catch {
      // Keep local demo state if backend / Oracle DB is not yet connected
    }
  };

  const pendingCount = proposals.filter((p) => p.status === 'pending').length + 1;

  return (
    <AppShell
      bannerMessage="Synthetic Demonstration Environment — Sample incidents, shelters, and agent proposals are simulated."
      roleLabel="ROLE: COORDINATOR DEMO"
      switchTo="/auth"
      title="Emergency Operations Command Centre"
      subtitle="Lower Basin Region • Sectors 1–9 • Active Flood Response"
      sidebarFooter={
        <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant">
          <div className="flex items-center justify-between">
            <span className="text-label-md text-light-on-surface dark:text-dark-on-surface">API Core</span>
            <span className="inline-flex items-center gap-1 text-label-md text-on-safe-container dark:text-dark-primary">
              <span className="w-2 h-2 rounded-full bg-safe-green" aria-hidden="true" />
              Healthy
            </span>
          </div>
          <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1 tabular-nums">
            Axum REST • 42 ms
          </p>
        </div>
      }
    >
      {/* Top Operational Metrics */}
      <section aria-label="Operational summary" className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-gutter-md items-stretch">
        <MetricCard
          label="Active Incidents"
          value="14"
          icon={<Siren className="w-4 h-4 text-critical-red" aria-hidden="true" />}
          footer={<Badge tone="critical" className="self-start">3 Critical</Badge>}
        />
        <MetricCard
          label="Assistance Requests"
          value="28"
          icon={<Users className="w-4 h-4 text-high-severity-orange" aria-hidden="true" />}
          footer={
            <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              9 awaiting triage
            </span>
          }
        />
        <MetricCard
          label="Shelter Capacity"
          value="642 beds"
          icon={<Building2 className="w-4 h-4 text-safe-green" aria-hidden="true" />}
          footer={<Badge tone="safe" className="self-start">4 Shelters Open</Badge>}
        />
        <MetricCard
          label="AI Pending Approvals"
          value={String(pendingCount)}
          icon={<ShieldCheck className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={<span className="text-label-md text-light-primary dark:text-dark-primary">Human sign-off required</span>}
        />
      </section>

      {/* Main Split */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-gutter-lg items-start">
        {/* Left 8 Cols */}
        <div className="xl:col-span-8 flex flex-col gap-gutter-lg">
          <Card className="overflow-hidden">
            <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
              <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                Live Incident Map — Lower Basin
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
                className="w-full h-64 object-cover"
                fallbackLabel="Live Incident Map — Lower Basin"
              />
              <div className="p-gutter-sm bg-light-surface-container dark:bg-dark-surface-container border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-gutter-sm">
                <div className="flex flex-wrap items-center gap-gutter-md text-label-md">
                  <Badge tone="critical">3 Critical Zones</Badge>
                  <Badge tone="high">5 Road Closures</Badge>
                  <Badge tone="safe">4 Verified Shelters</Badge>
                </div>
                <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
                  Freshness: 18s ago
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
                      Assigned Team
                    </th>
                    <th scope="col" className="px-gutter-md py-2.5 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      Verification
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant">
                  {DEMO_INCIDENTS.map((inc) => (
                    <tr
                      key={inc.id}
                      className="hover:bg-light-surface-container dark:hover:bg-dark-surface-container transition-colors duration-state-change"
                    >
                      <td className="px-gutter-md py-3 font-mono text-mono-md tabular-nums">{inc.id}</td>
                      <td className="px-gutter-md py-3 text-body-md">{inc.title}</td>
                      <td className="px-gutter-md py-3">
                        <Badge tone={SEVERITY_TONE[inc.severity]}>{inc.severity}</Badge>
                      </td>
                      <td className="px-gutter-md py-3 text-body-md">{inc.assigned_team}</td>
                      <td
                        className={
                          inc.verification_label.startsWith('Verified')
                            ? 'px-gutter-md py-3 text-label-md text-on-safe-container dark:text-safe-green'
                            : 'px-gutter-md py-3 text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant'
                        }
                      >
                        {inc.verification_label}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Card>
        </div>

        {/* Right 4 Cols: AI-Proposed Tasks */}
        <aside className="xl:col-span-4 flex flex-col gap-gutter-md">
          <div className="flex items-center justify-between">
            <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
              AI-Proposed Tasks
            </h2>
            <span className="font-mono text-label-md text-light-primary dark:text-dark-primary">Human Approval</span>
          </div>

          {proposals.map((prop) => (
            <Card key={prop.id} className="p-gutter-md flex flex-col gap-gutter-sm">
              <header className="flex items-start justify-between gap-2">
                <div>
                  <h3 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                    {prop.title}
                  </h3>
                  <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    {prop.agent}
                  </p>
                </div>
                <Badge tone={URGENCY_TONE[prop.urgency]}>{prop.urgency}</Badge>
              </header>
              <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                {prop.description}
              </p>
              <footer className="flex items-center gap-gutter-sm pt-2 border-t border-light-outline-variant dark:border-dark-outline-variant">
                <Button
                  className="flex-1 px-3 py-2"
                  disabled={prop.status !== 'pending'}
                  onClick={() => handleDecision(prop.id, 'approved')}
                >
                  {prop.status === 'approved' ? 'Approved' : prop.action_label}
                </Button>
                <Button
                  variant="secondary"
                  className="px-3 py-2"
                  disabled={prop.status !== 'pending'}
                  onClick={() => handleDecision(prop.id, 'rejected')}
                >
                  {prop.status === 'rejected' ? 'Rejected' : 'Reject'}
                </Button>
              </footer>
            </Card>
          ))}
        </aside>
      </div>
    </AppShell>
  );
}
