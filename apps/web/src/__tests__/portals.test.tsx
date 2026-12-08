import { describe, expect, it, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router-dom';
import { ThemeProvider } from '../lib/theme';
import { AuthProvider } from '../lib/auth';
import { RealtimeProvider } from '../lib/realtime';
import { AppHeader } from '../components/layout/AppHeader';
import { ResidentDashboardPage } from '../pages/ResidentDashboardPage';
import { CoordinatorCommandCentrePage } from '../pages/CoordinatorCommandCentrePage';
import { AiOperationsCentrePage } from '../pages/AiOperationsCentrePage';
import { AdminDashboardPage } from '../pages/AdminDashboardPage';
import { SystemStatusApiDocsPage } from '../pages/SystemStatusApiDocsPage';
import { setCsrfToken } from '../lib/api';

function wrap(ui: React.ReactElement) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <AuthProvider>
          <RealtimeProvider>
            <MemoryRouter>{ui}</MemoryRouter>
          </RealtimeProvider>
        </AuthProvider>
      </ThemeProvider>
    </QueryClientProvider>,
  );
}

describe('Operational Portals & Realtime Resilience', () => {
  beforeEach(() => {
    window.sessionStorage.clear();
    setCsrfToken('csrf-test-token');
  });

  it('displays Offline badge in header when browser transitions offline', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        new Response(
          JSON.stringify({
            id: 'u1',
            email: 'res@example.org',
            full_name: 'Maya Lin',
            role: 'resident',
            organisation_id: 'org-lower-basin',
            email_verified: true,
            mfa_enabled: false,
          }),
          { status: 200, headers: { 'content-type': 'application/json' } },
        ),
      ),
    );

    wrap(<AppHeader title="Resident Portal" subtitle="Test Header" />);
    await waitFor(() => {
      expect(screen.getByText(/Reconnecting SSE|Live SSE/i)).toBeInTheDocument();
    });

    fireEvent(window, new Event('offline'));
    expect(await screen.findByText(/^Offline$/i)).toBeInTheDocument();
  });

  it('renders Resident warnings, shelters, submits assistance and shows request history', async () => {
    let submitted = false;
    vi.stubGlobal(
      'fetch',
      vi.fn().mockImplementation(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/api/v1/auth/me')) {
          return new Response(
            JSON.stringify({
              id: 'usr-res-1',
              email: 'maya@example.org',
              full_name: 'Maya Lin',
              role: 'resident',
              organisation_id: 'org-lower-basin',
              email_verified: true,
              mfa_enabled: false,
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/residents/warnings')) {
          return new Response(
            JSON.stringify({
              advisory: 'Check riverside sensors before evening tide.',
              shelters: [
                {
                  id: 'sh-1',
                  organisation_id: 'org-lower-basin',
                  name: 'North Ridge High School',
                  sector: 'Sector 7',
                  available_beds: 120,
                  total_beds: 200,
                  accessibility: 'Wheelchair Step-Free',
                  status: 'Open',
                  latitude: 17.41,
                  longitude: 78.48,
                },
              ],
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/residents/assistance') && init?.method === 'POST') {
          submitted = true;
          return new Response(
            JSON.stringify({
              request_id: 'req-901',
              status: 'queued',
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/residents/assistance')) {
          return new Response(
            JSON.stringify(
              submitted
                ? [
                    {
                      id: 'req-901',
                      assistance_type: 'Medical Supply Delivery',
                      status: 'queued',
                      created_at: '2026-12-07T16:00:00Z',
                    },
                  ]
                : [],
            ),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/preparedness/plan')) {
          return new Response(
            JSON.stringify({
              user_id: 'usr-res-1',
              household_size: 2,
              checklist: [],
              updated_at: '2026-12-07T16:00:00Z',
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/identity/profile')) {
          return new Response(
            JSON.stringify({
              user: {
                id: 'usr-res-1',
                email: 'maya@example.org',
                full_name: 'Maya Lin',
                role: 'resident',
                organisation_id: 'org-lower-basin',
                email_verified: true,
                mfa_enabled: false,
              },
              encryption_key_version: 'v1',
              sensitive: null,
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        return new Response('[]', { status: 200, headers: { 'content-type': 'application/json' } });
      }),
    );

    wrap(<ResidentDashboardPage />);

    expect(await screen.findByText(/North Ridge High School/i)).toBeInTheDocument();
    expect(screen.getByText(/Check riverside sensors before evening tide\./i)).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText(/Assistance Type/i), {
      target: { value: 'Medical Supply Delivery' },
    });
    fireEvent.change(screen.getByLabelText(/Household Notes/i), {
      target: { value: 'Need portable oxygen canister delivery' },
    });
    fireEvent.click(screen.getByRole('button', { name: /Submit Assistance Request/i }));

    await waitFor(() => {
      expect(screen.getAllByText(/^req-901$/i).length).toBeGreaterThanOrEqual(2);
    });
    expect(screen.getAllByText(/Medical Supply Delivery/i).length).toBeGreaterThanOrEqual(1);
  });

  it('CoordinatorCommandCentrePage approves AI-proposed task via API', async () => {
    let proposalStatus = 'proposed';
    vi.stubGlobal(
      'fetch',
      vi.fn().mockImplementation(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/api/v1/auth/me')) {
          return new Response(
            JSON.stringify({
              id: 'usr-coord-1',
              email: 'coord@agency.org',
              full_name: 'Elena Rostova',
              role: 'coordinator',
              organisation_id: 'org-lower-basin',
              email_verified: true,
              mfa_enabled: false,
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/agents/proposals/prop-10/approve') && init?.method === 'POST') {
          proposalStatus = 'approved';
          return new Response(
            JSON.stringify({ id: 'prop-10', status: 'approved' }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/agents/proposals')) {
          return new Response(
            JSON.stringify([
              {
                id: 'prop-10',
                title: 'Deploy Flood Pump Team Alpha',
                agent: 'coordination',
                urgency: 'High',
                status: proposalStatus,
                description: 'Mitigate drainage surge at Sector 7 underpass.',
                action_label: 'Approve Pump Dispatch',
              },
            ]),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/status')) {
          return new Response(
            JSON.stringify({
              service: 'rescuemesh-api',
              version: '0.1.0',
              environment: 'test',
              database_configured: true,
              p95_latency_ms: 19,
              oracle_db: { configured: true, connected: true, latency_ms: 8 },
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        return new Response('[]', { status: 200, headers: { 'content-type': 'application/json' } });
      }),
    );

    wrap(<CoordinatorCommandCentrePage />);

    expect(await screen.findByText(/Deploy Flood Pump Team Alpha/i)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /Approve Pump Dispatch/i }));

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /^Approved$/i })).toBeDisabled();
    });
  });

  it('AiOperationsCentrePage displays 4-agent structured summaries & triggers pipeline run', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockImplementation(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/api/v1/auth/me')) {
          return new Response(
            JSON.stringify({
              id: 'usr-coord-1',
              email: 'coord@agency.org',
              full_name: 'Elena Rostova',
              role: 'coordinator',
              organisation_id: 'org-lower-basin',
              email_verified: true,
              mfa_enabled: false,
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.includes('/api/v1/agent-runs?sync=true') && init?.method === 'POST') {
          return new Response(
            JSON.stringify({
              run: {
                id: 'run-live-1',
                trace_id: 'TR-55501',
                sector: 'Sector 7',
                status: 'awaiting_human_approval',
                total_latency_ms: 820,
                started_at: '2026-12-07T16:10:00Z',
              },
              events: [],
              provider_logs: [],
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/agent-runs/run-live-1')) {
          return new Response(
            JSON.stringify({
              run: {
                id: 'run-live-1',
                trace_id: 'TR-55501',
                sector: 'Sector 7',
                status: 'awaiting_human_approval',
                total_latency_ms: 820,
                started_at: '2026-12-07T16:10:00Z',
              },
              events: [
                {
                  id: 'ev-1',
                  step_order: 1,
                  agent_name: 'evidence',
                  status: 'completed',
                  confidence_pct: 94,
                  output_summary: {
                    decision_summary: 'Validated 3 rainfall observations from Open-Meteo.',
                    model_used: 'gemini-2.5-flash',
                  },
                },
              ],
              provider_logs: [],
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/agent-runs')) {
          return new Response(
            JSON.stringify([
              {
                id: 'run-live-1',
                trace_id: 'TR-55501',
                sector: 'Sector 7',
                status: 'awaiting_human_approval',
                total_latency_ms: 820,
                started_at: '2026-12-07T16:10:00Z',
              },
            ]),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        return new Response('[]', { status: 200, headers: { 'content-type': 'application/json' } });
      }),
    );

    wrap(<AiOperationsCentrePage />);

    expect(
      await screen.findByText(/Validated 3 rainfall observations from Open-Meteo\./i),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /Run Agent Pipeline/i }));
    await waitFor(() => {
      expect(screen.getByText(/Execution Trace TR-55501/i)).toBeInTheDocument();
    });
  });

  it('ResidentDashboardPage validates empty household notes before API submission', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockImplementation(async (input: RequestInfo | URL) => {
        const url = String(input);
        if (url.endsWith('/api/v1/auth/me')) {
          return new Response(
            JSON.stringify({
              id: 'usr-res-1',
              email: 'maya@example.org',
              full_name: 'Maya Lin',
              role: 'resident',
              organisation_id: 'org-lower-basin',
              email_verified: true,
              mfa_enabled: false,
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/residents/warnings')) {
          return new Response(JSON.stringify({ advisory: 'Normal watch', shelters: [] }), {
            status: 200,
            headers: { 'content-type': 'application/json' },
          });
        }
        if (url.endsWith('/api/v1/identity/profile')) {
          return new Response(
            JSON.stringify({
              user: {
                id: 'usr-res-1',
                email: 'maya@example.org',
                full_name: 'Maya Lin',
                role: 'resident',
                organisation_id: 'org-lower-basin',
                email_verified: true,
                mfa_enabled: false,
              },
              encryption_key_version: 'v1',
              sensitive: null,
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/preparedness/plan')) {
          return new Response('null', { status: 200, headers: { 'content-type': 'application/json' } });
        }
        return new Response('[]', { status: 200, headers: { 'content-type': 'application/json' } });
      }),
    );

    wrap(<ResidentDashboardPage />);
    expect(await screen.findByRole('button', { name: /Submit Assistance Request/i })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /Submit Assistance Request/i }));
    expect(
      await screen.findByText(/Please provide household location or support notes/i),
    ).toBeInTheDocument();
  });

  it('AdminDashboardPage displays security metrics and assigns org member role', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockImplementation(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/api/v1/auth/me')) {
          return new Response(
            JSON.stringify({
              id: 'usr-admin-1',
              email: 'admin@agency.org',
              full_name: 'Marcus Vance',
              role: 'administrator',
              organisation_id: 'org-lower-basin',
              email_verified: true,
              mfa_enabled: true,
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/status')) {
          return new Response(
            JSON.stringify({
              service: 'rescuemesh-api',
              app_env: 'test',
              status: 'ok',
              runtime: 'axum',
              oracle_db: { configured: true, connected: true, driver: 'oracle', status: 'ok', detail: 'db1_tp' },
              cloudflare_edge: { status: 'active', tls: 'full' },
              ai_providers: ['gemini', 'groq', 'openrouter'],
              p95_latency_ms: 18,
              timestamp_utc: '2026-12-07T16:15:00Z',
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/orgs/org-lower-basin/members')) {
          return new Response(
            JSON.stringify([
              {
                user_id: 'usr-res-99',
                email: 'promote-me@example.org',
                full_name: 'Sam Patel',
                org_role: 'resident',
              },
            ]),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/admin/users/usr-res-99') && init?.method === 'PATCH') {
          return new Response(
            JSON.stringify({
              user_id: 'usr-res-99',
              email: 'promote-me@example.org',
              full_name: 'Sam Patel',
              org_role: 'coordinator',
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/admin/auth-events')) {
          return new Response(
            JSON.stringify([
              {
                id: 'ae-1',
                user_id: 'usr-res-99',
                email: 'promote-me@example.org',
                event_type: 'login_failed',
                outcome: 'denied',
                ip_prefix: '198.51.100',
                detail: 'invalid password',
                created_at: '2026-12-07T16:12:00Z',
              },
            ]),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        return new Response('[]', { status: 200, headers: { 'content-type': 'application/json' } });
      }),
    );

    wrap(<AdminDashboardPage />);

    expect(await screen.findByText(/1 Flagged/i)).toBeInTheDocument();
    const selectMember = await screen.findByLabelText('Select member');
    fireEvent.change(selectMember, { target: { value: 'usr-res-99' } });
    fireEvent.click(screen.getByRole('button', { name: /^Assign Role$/i }));

    expect(
      await screen.findByText(/Updated promote-me@example\.org to role 'coordinator'/i),
    ).toBeInTheDocument();
  });

  it('SystemStatusApiDocsPage fetches live Oracle health and OpenAPI endpoints', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockImplementation(async (input: RequestInfo | URL) => {
        const url = String(input);
        if (url.endsWith('/api/v1/status')) {
          return new Response(
            JSON.stringify({
              service: 'rescuemesh-api',
              app_env: 'test',
              status: 'ok',
              runtime: 'axum',
              oracle_db: { configured: true, connected: true, driver: 'oracle', status: 'ok', detail: 'db1_tp' },
              cloudflare_edge: { status: 'active', tls: 'full' },
              ai_providers: ['gemini', 'groq', 'openrouter'],
              p95_latency_ms: 21,
              timestamp_utc: '2026-12-07T16:15:00Z',
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/openapi.json')) {
          return new Response(
            JSON.stringify({
              openapi: '3.1.0',
              info: { title: 'RescueMesh AI', version: '0.1.0' },
              paths: {
                '/api/v1/residents/assistance': {
                  get: { summary: 'Own assistance request history' },
                },
              },
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        return new Response('{}', { status: 200, headers: { 'content-type': 'application/json' } });
      }),
    );

    wrap(<SystemStatusApiDocsPage />);

    expect(await screen.findByText(/Operational/i)).toBeInTheDocument();
    expect(await screen.findByText('/api/v1/residents/assistance')).toBeInTheDocument();
  });
});
