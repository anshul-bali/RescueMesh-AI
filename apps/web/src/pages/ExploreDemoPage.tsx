import { useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  CheckCircle2,
  Database,
  FlaskConical,
  Lock,
  Play,
  RotateCcw,
  ShieldAlert,
  Sparkles,
  UserCheck,
} from 'lucide-react';
import { PublicHeader } from '../components/layout/PublicHeader';
import { PublicFooter } from '../components/layout/PublicFooter';
import { DemoBanner } from '../components/layout/DemoBanner';
import { Badge } from '../components/ui/Badge';
import { Button } from '../components/ui/Button';
import { Card } from '../components/ui/Card';
import { apiClient, ApiClientError, type DemoRoleIdentity } from '../lib/api';
import { routeForRole, useAuth, type DemoRole } from '../lib/auth';

const FALLBACK_IDENTITIES: DemoRoleIdentity[] = [
  {
    role: 'demo_resident',
    email: 'resident@demo.rescuemesh.ai',
    display_name: 'Maya Lin (Demo Resident)',
    summary: 'Explore local hazard advisories, encrypted preparedness checklist, and assistance requests.',
  },
  {
    role: 'demo_coordinator',
    email: 'coordinator@demo.rescuemesh.ai',
    display_name: 'Elena Rostova (Demo Coordinator)',
    summary: 'Monitor incidents, inspect AI proposals, approve response tasks, and verify field outcomes.',
  },
  {
    role: 'demo_administrator',
    email: 'admin@demo.rescuemesh.ai',
    display_name: 'Marcus Vance (Demo Administrator)',
    summary: 'Inspect sandboxed audit logs, role bindings, data provider status, and AI circuit metrics.',
  },
];

export function ExploreDemoPage() {
  const { user, isServerDemoSession, demoMeta, enterDemo, logout } = useAuth();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [feedback, setFeedback] = useState<{ tone: 'error' | 'info'; text: string } | null>(null);

  const statusQuery = useQuery({
    queryKey: ['demo-status'],
    queryFn: () => apiClient.getDemoStatus(),
  });

  const scenarioQuery = useQuery({
    queryKey: ['demo-scenario', user?.organisation_id, user?.role],
    queryFn: () => apiClient.getDemoScenario(),
  });

  const sessionMutation = useMutation({
    mutationFn: ({
      role,
      resetVisitor,
      redirectPath,
    }: {
      role: DemoRole;
      resetVisitor?: boolean;
      redirectPath?: string;
    }) => enterDemo(role, resetVisitor).then((res) => ({ res, redirectPath })),
    onSuccess: ({ res, redirectPath }) => {
      setFeedback({
        tone: 'info',
        text: `Issued restricted ${res.user.role} session (${res.user.email}) inside isolated sandbox ${res.user.organisation_id}.`,
      });
      void queryClient.invalidateQueries({ queryKey: ['demo-scenario'] });
      void queryClient.invalidateQueries({ queryKey: ['demo-status'] });
      if (redirectPath) {
        navigate(redirectPath);
      }
    },
    onError: (err) => {
      setFeedback({
        tone: 'error',
        text: err instanceof Error ? err.message : 'Unable to start demo session',
      });
    },
  });

  const stepMutation = useMutation({
    mutationFn: (step?: number) => apiClient.runDemoScenarioStep(step),
    onSuccess: (next) => {
      setFeedback({
        tone: 'info',
        text: `Executed scenario step cleanly (${next.current_step} / 8 completed; quota ${next.actions_used}/${next.actions_quota}).`,
      });
      void queryClient.invalidateQueries({ queryKey: ['demo-scenario'] });
    },
    onError: (err) => {
      if (err instanceof ApiClientError && err.status === 403) {
        setFeedback({
          tone: 'error',
          text: `RBAC Enforced (403): ${err.message} — switch to the required demo role below.`,
        });
      } else {
        setFeedback({
          tone: 'error',
          text: err instanceof Error ? err.message : 'Scenario step failed',
        });
      }
    },
  });

  const resetMutation = useMutation({
    mutationFn: () => apiClient.resetDemoScenario(),
    onSuccess: () => {
      setFeedback({
        tone: 'info',
        text: 'Visitor sandbox reset to initial synthetic flood fixtures cleanly.',
      });
      void queryClient.invalidateQueries({ queryKey: ['demo-scenario'] });
    },
    onError: (err) => {
      setFeedback({
        tone: 'error',
        text: err instanceof Error ? err.message : 'Scenario reset failed',
      });
    },
  });

  const identities = statusQuery.data?.demo_identities ?? FALLBACK_IDENTITIES;
  const scenario = scenarioQuery.data;
  const steps = scenario?.steps ?? [];
  const nextPendingStep = steps.find((s) => s.status !== 'completed');

  const handleRunWithSwitch = async (role: DemoRole, stepNum: number) => {
    setFeedback(null);
    try {
      await enterDemo(role, false);
      const next = await apiClient.runDemoScenarioStep(stepNum);
      setFeedback({
        tone: 'info',
        text: `Switched to ${role} and completed Step ${stepNum} (${next.current_step} / 8).`,
      });
      void queryClient.invalidateQueries({ queryKey: ['demo-scenario'] });
    } catch (err) {
      setFeedback({
        tone: 'error',
        text: err instanceof Error ? err.message : 'Failed to switch role and execute step',
      });
    }
  };

  return (
    <div className="min-h-screen flex flex-col">
      {isServerDemoSession ? (
        <DemoBanner
          message="DEMO ENVIRONMENT — Isolated synthetic visitor sandbox."
          roleLabel={`ROLE: ${(user?.role ?? 'demo').toUpperCase()}`}
        />
      ) : (
        <div
          role="status"
          aria-label="Demonstration Environment Notice"
          className="px-gutter-md py-2 bg-deep-navy text-dark-on-surface border-b-2 border-warning-amber flex flex-wrap items-center justify-between gap-gutter-sm"
        >
          <div className="flex items-center gap-gutter-sm">
            <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded bg-warning-container text-on-warning-container font-mono text-label-md font-bold">
              <FlaskConical className="w-3.5 h-3.5" aria-hidden="true" />
              DEMO ENVIRONMENT
            </span>
            <span className="text-label-md">
              Public Demonstration Portal • Server-issued, short-lived, isolated sandboxes (zero production data access)
            </span>
          </div>
          {user && !isServerDemoSession ? (
            <span className="font-mono text-label-md text-warning-amber">
              Signed in as production user ({user.email}) — starting demo opens a separate sandbox
            </span>
          ) : null}
        </div>
      )}

      <PublicHeader />

      <main className="flex-1 max-w-7xl w-full mx-auto px-gutter-md md:px-gutter-lg py-section flex flex-col gap-gutter-xl">
        {/* Hero Header */}
        <section className="flex flex-col gap-gutter-md border-b border-light-outline-variant dark:border-dark-outline-variant pb-gutter-lg">
          <div className="flex flex-wrap items-center justify-between gap-gutter-md">
            <div>
              <h1 className="font-headline text-headline-lg text-light-on-surface dark:text-dark-on-surface">
                Explore RescueMesh AI Public Demo
              </h1>
              <p className="text-body-lg text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1 max-w-3xl">
                Evaluate all three RescueMesh AI workspaces and step through an executable eight-stage flood response
                workflow inside an isolated per-visitor sandbox with zero sign-up or external API impact.
              </p>
            </div>
            {isServerDemoSession ? (
              <div className="flex flex-wrap gap-gutter-sm">
                <Button
                  variant="secondary"
                  disabled={sessionMutation.isPending}
                  onClick={() =>
                    sessionMutation.mutate({
                      role: (user?.role as DemoRole) || 'demo_resident',
                      resetVisitor: true,
                    })
                  }
                >
                  New Visitor Sandbox
                </Button>
                <Button
                  variant="secondary"
                  onClick={() => {
                    void logout();
                  }}
                >
                  End Demo Session
                </Button>
              </div>
            ) : null}
          </div>

          {/* Environment Telemetry Strip */}
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-gutter-md">
            <Card className="p-gutter-md flex items-center gap-gutter-sm">
              <Database className="w-5 h-5 text-teal shrink-0" aria-hidden="true" />
              <div>
                <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Demo Persistence Isolation
                </p>
                <p className="font-mono text-label-lg">
                  {statusQuery.data?.backend_mode === 'oracle_demo_db'
                    ? 'Dedicated Demo Oracle DB'
                    : 'Isolated Demo Sandbox'}
                </p>
              </div>
            </Card>
            <Card className="p-gutter-md flex items-center gap-gutter-sm">
              <Sparkles className="w-5 h-5 text-teal shrink-0" aria-hidden="true" />
              <div>
                <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Demo AI Execution Mode
                </p>
                <p className="font-mono text-label-lg">
                  {statusQuery.data?.ai_mode ?? 'deterministic_demo'}
                </p>
              </div>
            </Card>
            <Card className="p-gutter-md flex items-center gap-gutter-sm">
              <Lock className="w-5 h-5 text-teal shrink-0" aria-hidden="true" />
              <div>
                <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Session TTL &amp; Quota
                </p>
                <p className="font-mono text-label-lg tabular-nums">
                  {statusQuery.data?.session_ttl_minutes ?? 45}m •{' '}
                  {scenario
                    ? `${scenario.actions_used}/${scenario.actions_quota}`
                    : `0/${statusQuery.data?.actions_quota_per_session ?? 120}`}{' '}
                  ops
                </p>
              </div>
            </Card>
            <Card className="p-gutter-md flex items-center gap-gutter-sm">
              <UserCheck className="w-5 h-5 text-teal shrink-0" aria-hidden="true" />
              <div>
                <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Active Demo Identity
                </p>
                <p className="font-mono text-label-lg truncate max-w-[200px]">
                  {isServerDemoSession ? user?.email : 'Not started yet'}
                </p>
              </div>
            </Card>
          </div>
        </section>

        {feedback ? (
          <p
            role="alert"
            className={`px-gutter-md py-2.5 rounded text-label-md ${
              feedback.tone === 'error'
                ? 'bg-critical-container text-on-critical-container'
                : 'bg-safe-container text-on-safe-container'
            }`}
          >
            {feedback.text}
          </p>
        ) : null}

        {/* Role Selection */}
        <section aria-label="One-click demonstration roles" className="flex flex-col gap-gutter-md">
          <div className="flex flex-wrap items-center justify-between gap-gutter-sm">
            <h2 className="font-headline text-headline-md">1. Choose a Restricted Demo Role</h2>
            <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Switching roles keeps your isolated visitor sandbox ({demoMeta?.visitorId ?? 'auto-created on click'}).
            </span>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-gutter-md">
            {identities.map((id) => {
              const role = id.role as DemoRole;
              const isCurrent = isServerDemoSession && user?.role === role;
              const dest = routeForRole(role);
              return (
                <Card key={id.email} highlighted={isCurrent} className="p-gutter-lg flex flex-col justify-between gap-gutter-md">
                  <div className="flex flex-col gap-gutter-xs">
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono text-label-md text-teal">{id.email}</span>
                      {isCurrent ? <Badge tone="safe">Active Role</Badge> : <Badge tone="neutral">Demo Role</Badge>}
                    </div>
                    <h3 className="font-title text-title-lg mt-1">{id.display_name}</h3>
                    <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      {id.summary}
                    </p>
                  </div>
                  <div className="flex flex-wrap gap-gutter-sm pt-2 border-t border-light-outline-variant dark:border-dark-outline-variant">
                    <Button
                      disabled={sessionMutation.isPending}
                      onClick={() => sessionMutation.mutate({ role, redirectPath: dest })}
                      className="flex-1"
                    >
                      Open Dashboard
                    </Button>
                    <Button
                      variant="secondary"
                      disabled={sessionMutation.isPending}
                      onClick={() => sessionMutation.mutate({ role })}
                    >
                      {isCurrent ? 'Refresh Role' : 'Use Here'}
                    </Button>
                  </div>
                </Card>
              );
            })}
          </div>
        </section>

        {/* Executable 8-Step Scenario Console */}
        <section aria-label="Resettable 8-step scenario walkthrough" className="flex flex-col gap-gutter-md">
          <div className="flex flex-wrap items-center justify-between gap-gutter-md">
            <div>
              <h2 className="font-headline text-headline-md">
                2. Interactive 8-Step Flood Response Scenario ({scenario?.current_step ?? 0} / 8 Completed)
              </h2>
              <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Every step writes real synthetic records to the backend API in your isolated visitor sandbox and enforces
                true role permissions.
              </p>
            </div>
            <div className="flex flex-wrap gap-gutter-sm">
              {!isServerDemoSession ? (
                <Button
                  disabled={sessionMutation.isPending}
                  onClick={() => sessionMutation.mutate({ role: 'demo_resident' })}
                >
                  <Play className="w-4 h-4" aria-hidden="true" />
                  Start Demo Session (Resident)
                </Button>
              ) : (
                <>
                  {nextPendingStep ? (
                    <Button
                      disabled={stepMutation.isPending}
                      onClick={() => stepMutation.mutate(nextPendingStep.step_number)}
                    >
                      <Play className="w-4 h-4" aria-hidden="true" />
                      {stepMutation.isPending
                        ? 'Executing...'
                        : `Run Step ${nextPendingStep.step_number}: ${nextPendingStep.title}`}
                    </Button>
                  ) : null}
                  <Button
                    variant="secondary"
                    disabled={resetMutation.isPending}
                    onClick={() => resetMutation.mutate()}
                  >
                    <RotateCcw className="w-4 h-4" aria-hidden="true" />
                    {resetMutation.isPending ? 'Resetting...' : 'Reset Scenario'}
                  </Button>
                </>
              )}
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-gutter-md">
            {steps.map((step, idx) => {
              const isDone = step.status === 'completed';
              const prevDone = idx === 0 || steps[idx - 1]?.status === 'completed';
              const missingRole =
                Boolean(step.required_role) &&
                isServerDemoSession &&
                user?.role !== step.required_role &&
                !(
                  user?.role === 'demo_administrator' &&
                  step.required_role === 'demo_coordinator'
                );

              return (
                <Card
                  key={step.step_number}
                  highlighted={isDone}
                  className="p-gutter-md flex flex-col justify-between gap-gutter-sm"
                >
                  <div className="flex flex-col gap-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono text-label-md text-light-primary dark:text-dark-primary">
                        STEP 0{step.step_number} • {step.actor_role}
                      </span>
                      <Badge tone={isDone ? 'safe' : 'warning'}>
                        {isDone ? 'Completed' : step.required_role ? `Requires ${step.required_role}` : 'Ready'}
                      </Badge>
                    </div>
                    <h3 className="font-title text-title-md flex items-center gap-2">
                      {isDone ? (
                        <CheckCircle2 className="w-4 h-4 text-safe-green shrink-0" aria-hidden="true" />
                      ) : null}
                      <span>{step.title}</span>
                    </h3>
                    <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      {step.summary}
                    </p>
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-light-outline-variant dark:border-dark-outline-variant">
                    <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant truncate max-w-[200px]">
                      {step.artifact_ids.length > 0
                        ? `ID: ${step.artifact_ids[0]}`
                        : prevDone
                          ? 'Prerequisites met'
                          : `Complete Step 0${step.step_number - 1} first`}
                    </span>
                    {isServerDemoSession ? (
                      <div className="flex flex-wrap gap-2">
                        {missingRole && step.required_role && !isDone ? (
                          <Button
                            variant="secondary"
                            disabled={!prevDone || stepMutation.isPending}
                            onClick={() =>
                              void handleRunWithSwitch(
                                step.required_role as DemoRole,
                                step.step_number,
                              )
                            }
                          >
                            Switch to {step.required_role === 'demo_resident' ? 'Resident' : 'Coordinator'} &amp; Run
                          </Button>
                        ) : null}
                        <Button
                          variant={isDone ? 'secondary' : 'primary'}
                          disabled={!prevDone || isDone || stepMutation.isPending}
                          onClick={() => stepMutation.mutate(step.step_number)}
                        >
                          {isDone ? 'Done' : `Run Step ${step.step_number}`}
                        </Button>
                      </div>
                    ) : null}
                  </div>
                </Card>
              );
            })}
          </div>

          {isServerDemoSession ? (
            <div className="p-gutter-md rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container-low flex flex-wrap items-center justify-between gap-gutter-sm">
              <span className="text-body-md font-semibold">
                Inspect live sandbox state across workspaces:
              </span>
              <div className="flex flex-wrap gap-gutter-md text-label-lg text-light-primary dark:text-dark-primary">
                <Link to="/resident" className="hover:underline">Resident Portal</Link>
                <Link to="/map" className="hover:underline">Disaster Map</Link>
                <Link to="/coordinator" className="hover:underline">Coordinator Command Centre</Link>
                <Link to="/ai-operations" className="hover:underline">AI Operations</Link>
                <Link to="/admin" className="hover:underline">Admin Console</Link>
              </div>
            </div>
          ) : null}
        </section>

        {/* Isolation Safeguards */}
        <section className="p-gutter-lg rounded-md bg-deep-navy text-dark-on-surface border border-dark-outline-variant flex flex-col gap-gutter-sm">
          <div className="flex items-center gap-gutter-sm">
            <ShieldAlert className="w-5 h-5 text-warning-amber shrink-0" aria-hidden="true" />
            <h2 className="font-title text-title-md">Public Demonstration Isolation Safeguards</h2>
          </div>
          <p className="text-body-md text-dark-on-surface-variant">
            Public demo accounts (`resident@demo.rescuemesh.ai`, `coordinator@demo.rescuemesh.ai`,
            `admin@demo.rescuemesh.ai`) run strictly inside per-visitor sandboxes (`demo-v-*`) against a dedicated demo
            store (`DEMO_ORACLE_*` or isolated sandbox memory fallback), deterministic AI orchestration (zero external LLM
            spend), IP/session quotas, automatic expiry cleanup, and zero access to production PII, real dispatch
            integrations, or production notifications.
          </p>
        </section>
      </main>

      <PublicFooter />
    </div>
  );
}
