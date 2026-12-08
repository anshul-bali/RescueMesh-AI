import { Link, useNavigate } from 'react-router-dom';
import {
  Activity,
  AlertTriangle,
  ArrowUpRight,
  CheckSquare,
  Cpu,
  Database,
  FlaskConical,
  GitBranch,
  Lock,
  Map,
  Play,
  Radar,
  Radio,
  ShieldAlert,
} from 'lucide-react';
import { useAuth, type DemoRole } from '../lib/auth';
import { PublicHeader } from '../components/layout/PublicHeader';
import { PublicFooter } from '../components/layout/PublicFooter';
import { Card } from '../components/ui/Card';
import { Badge } from '../components/ui/Badge';
import { ResilientImage } from '../components/ui/ResilientImage';
import { STITCH_MAP_PREVIEW_URL } from '../data/syntheticDemo';

export function PublicHomepage() {
  const { enterDemo } = useAuth();
  const navigate = useNavigate();

  const openDemo = async (role: DemoRole, path: string) => {
    try {
      await enterDemo(role);
      navigate(path);
    } catch {
      navigate('/demo');
    }
  };
  return (
    <div className="min-h-screen flex flex-col">
      <PublicHeader />

      <main id="top" className="flex-1">
        {/* Hero Section */}
        <section className="max-w-7xl mx-auto px-gutter-md md:px-gutter-lg py-section">
          <div className="grid grid-cols-1 lg:grid-cols-12 gap-gutter-xl items-center">
            <div className="lg:col-span-6 flex flex-col gap-gutter-md">
              <div className="inline-flex items-center gap-gutter-sm self-start px-3 py-1 rounded-sm bg-light-secondary-container dark:bg-dark-secondary-container text-light-on-secondary-container dark:text-dark-on-secondary-container">
                <Activity className="w-3.5 h-3.5 text-teal" aria-hidden="true" />
                <span className="text-label-md">Multi-Agent Geospatial Intelligence</span>
              </div>

              <h1 className="font-headline text-display-lg-mobile md:text-display-lg text-light-on-surface dark:text-dark-on-surface text-balance">
                Intelligence Before Impact. Coordination When It Matters.
              </h1>

              <p className="text-body-lg text-light-on-surface-variant dark:text-dark-on-surface-variant max-w-prose text-pretty">
                RescueMesh AI unifies multi-sensor hazard telemetry, four collaborating AI agents, and human-approved
                dispatch workflows for residents, emergency coordinators, and humanitarian operations.
              </p>

              <div className="flex flex-wrap items-center gap-gutter-sm pt-2">
                <Link
                  to="/demo"
                  className="inline-flex items-center justify-center gap-gutter-sm px-gutter-lg py-3 rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary hover:bg-deep-navy transition-colors duration-state-change"
                >
                  <Play className="w-4 h-4" aria-hidden="true" />
                  <span className="text-label-lg">Explore Interactive Demo</span>
                </Link>
                <Link
                  to="/auth"
                  className="inline-flex items-center justify-center px-gutter-lg py-3 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container text-light-on-surface dark:text-dark-on-surface hover:bg-light-surface-container transition-colors duration-state-change"
                >
                  <span className="text-label-lg">Sign In to Operations</span>
                </Link>
              </div>

              <div className="grid grid-cols-3 gap-gutter-md pt-gutter-md border-t border-light-outline-variant dark:border-dark-outline-variant">
                <div>
                  <p className="font-headline text-headline-md text-light-on-surface dark:text-dark-on-surface tabular-nums">
                    4 Agents
                  </p>
                  <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Audited pipeline
                  </p>
                </div>
                <div>
                  <p className="font-headline text-headline-md text-light-on-surface dark:text-dark-on-surface tabular-nums">
                    100%
                  </p>
                  <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Human-approved dispatch
                  </p>
                </div>
                <div>
                  <p className="font-headline text-headline-md text-light-on-surface dark:text-dark-on-surface tabular-nums">
                    &lt; 180 ms
                  </p>
                  <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Rust / Axum API core
                  </p>
                </div>
              </div>
            </div>

            {/* Live Intelligence Product Preview */}
            <div className="lg:col-span-6">
              <div className="bg-deep-navy border border-dark-outline-variant rounded-md overflow-hidden">
                <div className="px-gutter-md py-3 bg-dark-slate border-b border-dark-outline-variant flex items-center justify-between gap-gutter-sm">
                  <div className="flex items-center gap-gutter-sm">
                    <span className="w-2.5 h-2.5 rounded-full bg-teal" aria-hidden="true" />
                    <span className="font-mono text-label-md text-dark-on-surface tabular-nums">
                      SYNTHETIC DEMO PREVIEW • SECTOR 7 BASIN
                    </span>
                  </div>
                  <Badge
                    tone="high"
                    icon={<AlertTriangle className="w-3 h-3" aria-hidden="true" />}
                  >
                    High Severity
                  </Badge>
                </div>

                <div className="relative">
                  <ResilientImage
                    src={STITCH_MAP_PREVIEW_URL}
                    alt="Geospatial river basin hazard map preview showing synthetic flood risk sector"
                    className="w-full h-72 object-cover"
                    fallbackLabel="SYNTHETIC DEMO PREVIEW • SECTOR 7 BASIN"
                  />
                  <div className="p-gutter-md grid grid-cols-1 sm:grid-cols-2 gap-gutter-sm bg-dark-slate border-t border-dark-outline-variant">
                    <div className="p-gutter-sm rounded bg-deep-navy border border-dark-outline-variant">
                      <p className="font-mono text-label-md text-dark-on-surface-variant">EVIDENCE AGENT</p>
                      <p className="text-body-md text-dark-on-surface mt-1">
                        Gauge #RG-402 at 4.82 m (+0.18 m/hr). 94% source consensus.
                      </p>
                    </div>
                    <div className="p-gutter-sm rounded bg-deep-navy border border-dark-outline-variant">
                      <p className="font-mono text-label-md text-dark-on-surface-variant">COORDINATION PROPOSAL</p>
                      <p className="text-body-md text-dark-on-surface mt-1">
                        Pre-stage Swift-Water Unit B4. Awaiting coordinator sign-off.
                      </p>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </section>

        {/* Four-Agent AI System */}
        <section
          id="ai-architecture"
          className="bg-light-surface-container dark:bg-dark-surface border-y border-light-outline-variant dark:border-dark-outline-variant py-section"
        >
          <div className="max-w-7xl mx-auto px-gutter-md md:px-gutter-lg">
            <div className="max-w-2xl mb-gutter-xl">
              <h2 className="font-headline text-headline-lg text-light-on-surface dark:text-dark-on-surface">
                Four Specialised AI Agents. One Auditable Chain.
              </h2>
              <p className="text-body-lg text-light-on-surface-variant dark:text-dark-on-surface-variant mt-2">
                Every recommendation carries explicit evidence references, uncertainty bounds, provider telemetry, and
                mandatory human approval before action.
              </p>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-gutter-md items-stretch">
              <Card className="h-full p-gutter-lg flex flex-col gap-gutter-sm">
                <div className="flex items-center justify-between">
                  <Radar className="w-5 h-5 text-teal" aria-hidden="true" />
                  <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    01 / INGEST
                  </span>
                </div>
                <h3 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                  Evidence Agent
                </h3>
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Correlates hydrological gauges, meteorological feeds, and field reports with source attribution and
                  freshness checks.
                </p>
              </Card>

              <Card className="h-full p-gutter-lg flex flex-col gap-gutter-sm">
                <div className="flex items-center justify-between">
                  <ShieldAlert className="w-5 h-5 text-teal" aria-hidden="true" />
                  <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    02 / ASSESS
                  </span>
                </div>
                <h3 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                  Preparedness Agent
                </h3>
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Generates localized household readiness checklists, shelter capacity forecasts, and accessible
                  early-warning briefs.
                </p>
              </Card>

              <Card className="h-full p-gutter-lg flex flex-col gap-gutter-sm">
                <div className="flex items-center justify-between">
                  <GitBranch className="w-5 h-5 text-teal" aria-hidden="true" />
                  <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    03 / PROPOSE
                  </span>
                </div>
                <h3 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                  Coordination Agent
                </h3>
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Drafts response team task assignments and resource staging proposals for human coordinator approval.
                </p>
              </Card>

              <Card className="h-full p-gutter-lg flex flex-col gap-gutter-sm">
                <div className="flex items-center justify-between">
                  <CheckSquare className="w-5 h-5 text-teal" aria-hidden="true" />
                  <span className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    04 / AUDIT
                  </span>
                </div>
                <h3 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                  Verification Agent
                </h3>
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Cross-checks claims against raw sensor logs, flags low-confidence outputs, and records immutable audit
                  trails.
                </p>
              </Card>
            </div>
          </div>
        </section>

        {/* Explore Demo Role Selection */}
        <section id="demo-roles" className="max-w-7xl mx-auto px-gutter-md md:px-gutter-lg py-section">
          <div className="flex flex-col md:flex-row md:items-end justify-between gap-gutter-md mb-gutter-lg">
            <div>
              <h2 className="font-headline text-headline-lg text-light-on-surface dark:text-dark-on-surface">
                Explore Synthetic Demonstration Environment
              </h2>
              <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
                Evaluate core workflows using explicitly labelled synthetic demonstration data. No production credentials
                required.
              </p>
            </div>
            <Badge tone="neutral" icon={<FlaskConical className="w-3.5 h-3.5" aria-hidden="true" />}>
              Synthetic Demo Mode
            </Badge>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-gutter-md items-stretch">
            <button
              type="button"
              onClick={() => openDemo('demo_coordinator', '/coordinator')}
              className="h-full text-left bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-md hover:border-teal transition-colors duration-state-change"
            >
              <div>
                <div className="flex items-center justify-between mb-gutter-sm">
                  <span className="w-9 h-9 rounded bg-teal-tint dark:bg-dark-primary-container flex items-center justify-center text-light-primary dark:text-dark-primary">
                    <Radio className="w-5 h-5" aria-hidden="true" />
                  </span>
                  <ArrowUpRight
                    className="w-4 h-4 text-light-on-surface-variant dark:text-dark-on-surface-variant"
                    aria-hidden="true"
                  />
                </div>
                <h3 className="font-title text-title-lg text-light-on-surface dark:text-dark-on-surface">
                  Coordinator Demo
                </h3>
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
                  Command centre, live incident queue, resource inventory, and human approval of AI-proposed tasks.
                </p>
              </div>
              <span className="text-label-lg text-light-primary dark:text-dark-primary">Launch Command Centre</span>
            </button>

            <button
              type="button"
              onClick={() => openDemo('demo_coordinator', '/ai-operations')}
              className="h-full text-left bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-md hover:border-teal transition-colors duration-state-change"
            >
              <div>
                <div className="flex items-center justify-between mb-gutter-sm">
                  <span className="w-9 h-9 rounded bg-teal-tint dark:bg-dark-primary-container flex items-center justify-center text-light-primary dark:text-dark-primary">
                    <Cpu className="w-5 h-5" aria-hidden="true" />
                  </span>
                  <ArrowUpRight
                    className="w-4 h-4 text-light-on-surface-variant dark:text-dark-on-surface-variant"
                    aria-hidden="true"
                  />
                </div>
                <h3 className="font-title text-title-lg text-light-on-surface dark:text-dark-on-surface">
                  AI Operations Centre
                </h3>
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
                  Inspect all four agents, provider latency, confidence metrics, evidence links, and retry logs.
                </p>
              </div>
              <span className="text-label-lg text-light-primary dark:text-dark-primary">Inspect Agent Pipeline</span>
            </button>

            <button
              type="button"
              onClick={() => openDemo('demo_coordinator', '/map')}
              className="h-full text-left bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col justify-between gap-gutter-md hover:border-teal transition-colors duration-state-change"
            >
              <div>
                <div className="flex items-center justify-between mb-gutter-sm">
                  <span className="w-9 h-9 rounded bg-teal-tint dark:bg-dark-primary-container flex items-center justify-center text-light-primary dark:text-dark-primary">
                    <Map className="w-5 h-5" aria-hidden="true" />
                  </span>
                  <ArrowUpRight
                    className="w-4 h-4 text-light-on-surface-variant dark:text-dark-on-surface-variant"
                    aria-hidden="true"
                  />
                </div>
                <h3 className="font-title text-title-lg text-light-on-surface dark:text-dark-on-surface">
                  Disaster Intelligence Map
                </h3>
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
                  Geospatial risk zones, sensor stations, shelter capacity, weather overlays, and source attribution.
                </p>
              </div>
              <span className="text-label-lg text-light-primary dark:text-dark-primary">Open Geospatial Map</span>
            </button>
          </div>
        </section>

        {/* Security & Architecture Summary */}
        <section
          id="security"
          className="bg-deep-navy text-dark-on-surface py-section border-t border-dark-outline-variant"
        >
          <div className="max-w-7xl mx-auto px-gutter-md md:px-gutter-lg grid grid-cols-1 lg:grid-cols-12 gap-gutter-xl items-center">
            <div className="lg:col-span-6 flex flex-col gap-gutter-sm">
              <h2 className="font-headline text-headline-lg text-dark-on-surface">
                Security, Privacy &amp; Operational Resilience
              </h2>
              <p className="text-body-lg text-dark-on-surface-variant">
                Built for continuous real-world operation with strict role-based access control, passkey &amp; MFA
                authentication, and immutable audit logging.
              </p>
            </div>
            <div className="lg:col-span-6 grid grid-cols-1 sm:grid-cols-2 gap-gutter-md">
              <div className="p-gutter-md rounded-md bg-dark-slate border border-dark-outline-variant">
                <Lock className="w-5 h-5 text-teal mb-2" aria-hidden="true" />
                <h3 className="font-title text-title-md text-dark-on-surface">Zero-Trust Edge &amp; API</h3>
                <p className="text-body-md text-dark-on-surface-variant mt-1">
                  Rust (Axum + Tokio) backend services behind Cloudflare edge protection on Oracle Cloud Infrastructure.
                </p>
              </div>
              <div className="p-gutter-md rounded-md bg-dark-slate border border-dark-outline-variant">
                <Database className="w-5 h-5 text-teal mb-2" aria-hidden="true" />
                <h3 className="font-title text-title-md text-dark-on-surface">Audited Persistence</h3>
                <p className="text-body-md text-dark-on-surface-variant mt-1">
                  Oracle Autonomous AI Database with encrypted resident records and verifiable agent decision logs.
                </p>
              </div>
            </div>
          </div>
        </section>
      </main>

      <PublicFooter />
    </div>
  );
}
