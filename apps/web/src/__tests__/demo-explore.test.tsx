import { describe, expect, it, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { ThemeProvider } from '../lib/theme';
import { AuthProvider } from '../lib/auth';
import { RealtimeProvider } from '../lib/realtime';
import { ExploreDemoPage } from '../pages/ExploreDemoPage';
import { setCsrfToken } from '../lib/api';

function renderDemo() {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <AuthProvider>
          <RealtimeProvider>
            <MemoryRouter initialEntries={['/demo']}>
              <Routes>
                <Route path="/demo" element={<ExploreDemoPage />} />
                <Route path="/resident" element={<div>Demo Resident Workspace</div>} />
              </Routes>
            </MemoryRouter>
          </RealtimeProvider>
        </AuthProvider>
      </ThemeProvider>
    </QueryClientProvider>,
  );
}

describe('ExploreDemoPage & Persistent Demo Environment', () => {
  beforeEach(() => {
    window.sessionStorage.clear();
    setCsrfToken(null);
  });

  it('launches one-click server demo session, executes step, and handles reset', async () => {
    let activeStep = 0;
    let activeRole: 'demo_resident' | 'demo_coordinator' = 'demo_resident';

    const makeSteps = (doneCount: number) =>
      Array.from({ length: 8 }, (_, idx) => ({
        step_number: idx + 1,
        title:
          idx === 0
            ? 'Synthetic Rainfall Escalates'
            : idx === 5
              ? 'Demo Coordinator Approves Task'
              : `Scenario Step ${idx + 1}`,
        actor_role: 'Test Actor',
        required_role: idx === 5 ? 'demo_coordinator' : null,
        status: idx < doneCount ? 'completed' : 'pending',
        summary: idx < doneCount ? `Completed step ${idx + 1}` : `Pending step ${idx + 1}`,
        artifact_ids: idx < doneCount ? [`art-${idx + 1}`] : [],
        completed_at: idx < doneCount ? '2026-12-08T02:55:00Z' : null,
      }));

    vi.stubGlobal(
      'fetch',
      vi.fn().mockImplementation(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/api/v1/auth/me')) {
          return new Response(JSON.stringify({ message: 'No session' }), {
            status: 401,
            headers: { 'content-type': 'application/json' },
          });
        }
        if (url.endsWith('/api/v1/demo/status')) {
          return new Response(
            JSON.stringify({
              enabled: true,
              backend_mode: 'isolated_memory_sandbox',
              dedicated_demo_oracle_configured: false,
              ai_mode: 'deterministic_demo',
              live_ai_allowed: false,
              session_ttl_minutes: 45,
              actions_quota_per_session: 120,
              active_visitors: 1,
              demo_identities: [
                {
                  role: 'demo_resident',
                  email: 'resident@demo.rescuemesh.ai',
                  display_name: 'Maya Lin (Demo Resident)',
                  summary: 'Resident sandbox',
                },
                {
                  role: 'demo_coordinator',
                  email: 'coordinator@demo.rescuemesh.ai',
                  display_name: 'Elena Rostova (Demo Coordinator)',
                  summary: 'Coordinator sandbox',
                },
                {
                  role: 'demo_administrator',
                  email: 'admin@demo.rescuemesh.ai',
                  display_name: 'Marcus Vance (Demo Administrator)',
                  summary: 'Admin sandbox',
                },
              ],
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/demo/session') && init?.method === 'POST') {
          const parsed = JSON.parse(String(init.body));
          activeRole = parsed.role;
          return new Response(
            JSON.stringify({
              session_token: 'rm_demo_tok123',
              csrf_token: 'csrf-demo-1',
              visitor_id: 'abc123',
              expires_at: '2026-12-08T03:40:00Z',
              ttl_minutes: 45,
              backend_mode: 'isolated_memory_sandbox',
              ai_mode: 'deterministic_demo',
              actions_used: 0,
              actions_quota: 120,
              user: {
                id: 'demo-abc123-res',
                email:
                  activeRole === 'demo_coordinator'
                    ? 'coordinator@demo.rescuemesh.ai'
                    : 'resident@demo.rescuemesh.ai',
                full_name: 'Maya Lin (Demo Resident)',
                role: activeRole,
                organisation_id: 'demo-v-abc123',
                email_verified: true,
                mfa_enabled: false,
              },
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/demo/scenario/step') && init?.method === 'POST') {
          activeStep += 1;
          return new Response(
            JSON.stringify({
              visitor_id: 'abc123',
              organisation_id: 'demo-v-abc123',
              active_role: activeRole,
              active_email: 'resident@demo.rescuemesh.ai',
              expires_at: '2026-12-08T03:40:00Z',
              actions_used: activeStep,
              actions_quota: 120,
              backend_mode: 'isolated_memory_sandbox',
              ai_mode: 'deterministic_demo',
              current_step: activeStep,
              steps: makeSteps(activeStep),
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/demo/scenario/reset') && init?.method === 'POST') {
          activeStep = 0;
          return new Response(
            JSON.stringify({
              visitor_id: 'abc123',
              organisation_id: 'demo-v-abc123',
              active_role: activeRole,
              active_email: 'resident@demo.rescuemesh.ai',
              expires_at: '2026-12-08T03:40:00Z',
              actions_used: 2,
              actions_quota: 120,
              backend_mode: 'isolated_memory_sandbox',
              ai_mode: 'deterministic_demo',
              current_step: 0,
              steps: makeSteps(0),
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        if (url.endsWith('/api/v1/demo/scenario')) {
          return new Response(
            JSON.stringify({
              actions_used: activeStep,
              actions_quota: 120,
              backend_mode: 'isolated_memory_sandbox',
              ai_mode: 'deterministic_demo',
              current_step: activeStep,
              steps: makeSteps(activeStep),
            }),
            { status: 200, headers: { 'content-type': 'application/json' } },
          );
        }
        return new Response('{}', { status: 200, headers: { 'content-type': 'application/json' } });
      }),
    );

    renderDemo();

    expect(
      await screen.findByRole('heading', { name: /Explore RescueMesh AI Public Demo/i }),
    ).toBeInTheDocument();
    expect(screen.getByText('resident@demo.rescuemesh.ai')).toBeInTheDocument();
    expect(screen.getByText('coordinator@demo.rescuemesh.ai')).toBeInTheDocument();
    expect(screen.getByText('admin@demo.rescuemesh.ai')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /Start Demo Session \(Resident\)/i }));
    expect(
      await screen.findByText(/Synthetic Visitor Sandbox \(demo-v-abc123\)/i),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /^Run Step 1$/i }));
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: /1 \/ 8 Completed/i })).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole('button', { name: /^Reset Scenario$/i }));
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: /0 \/ 8 Completed/i })).toBeInTheDocument();
    });
  });
});
