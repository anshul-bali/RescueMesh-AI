import { describe, expect, it, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { ThemeProvider } from '../lib/theme';
import { AuthProvider } from '../lib/auth';
import { RealtimeProvider } from '../lib/realtime';
import { ProtectedRoute } from '../components/auth/ProtectedRoute';
import { AuthPage } from '../pages/AuthPage';
import { setCsrfToken } from '../lib/api';

function renderWithProviders(initialEntry: string) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <AuthProvider>
          <RealtimeProvider>
            <MemoryRouter initialEntries={[initialEntry]}>
              <Routes>
                <Route path="/auth" element={<AuthPage />} />
                <Route path="/resident" element={<div>Resident Workspace Rendered</div>} />
                <Route
                  path="/coordinator"
                  element={
                    <ProtectedRoute
                      allowedRoles={['coordinator', 'administrator', 'demo_coordinator', 'demo_administrator']}
                    >
                      <div>Coordinator Workspace Rendered</div>
                    </ProtectedRoute>
                  }
                />
                <Route
                  path="/admin"
                  element={
                    <ProtectedRoute allowedRoles={['administrator', 'demo_administrator']}>
                      <div>Admin Console Rendered</div>
                    </ProtectedRoute>
                  }
                />
              </Routes>
            </MemoryRouter>
          </RealtimeProvider>
        </AuthProvider>
      </ThemeProvider>
    </QueryClientProvider>,
  );
}

describe('Auth & RBAC ProtectedRoute', () => {
  beforeEach(() => {
    window.sessionStorage.clear();
    setCsrfToken(null);
  });

  it('redirects unauthenticated user to /auth?next=... when visiting /coordinator', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        new Response(JSON.stringify({ message: 'Unauthorized' }), {
          status: 401,
          headers: { 'content-type': 'application/json' },
        }),
      ),
    );

    renderWithProviders('/coordinator');

    await waitFor(() => {
      expect(screen.getByRole('heading', { name: /Access RescueMesh AI/i })).toBeInTheDocument();
    });
  });

  it('renders Permission Required (403) when a resident attempts to access /admin', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        new Response(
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
        ),
      ),
    );

    renderWithProviders('/admin');

    await waitFor(() => {
      expect(screen.getByRole('heading', { name: /Permission Required \(403\)/i })).toBeInTheDocument();
    });
    expect(screen.getByText(/maya@example\.org/i)).toBeInTheDocument();
  });

  it('allows coordinator into /coordinator workspace', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        new Response(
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
        ),
      ),
    );

    renderWithProviders('/coordinator');

    await waitFor(() => {
      expect(screen.getByText(/Coordinator Workspace Rendered/i)).toBeInTheDocument();
    });
  });

  it('validates sign-in inputs and executes real register -> verify -> login flow', async () => {
    const fetchMock = vi.fn().mockImplementation(async (input: RequestInfo | URL) => {
      const url = String(input);
      if (url.endsWith('/api/v1/auth/me')) {
        return new Response(JSON.stringify({ message: 'No session' }), {
          status: 401,
          headers: { 'content-type': 'application/json' },
        });
      }
      if (url.endsWith('/api/v1/auth/register')) {
        return new Response(
          JSON.stringify({
            user_id: 'usr-new-1',
            verification_required: true,
            dev_verification_token: 'tok-dev-123',
          }),
          { status: 200, headers: { 'content-type': 'application/json' } },
        );
      }
      if (url.endsWith('/api/v1/auth/verify-email')) {
        return new Response(JSON.stringify({ email_verified: true }), {
          status: 200,
          headers: { 'content-type': 'application/json' },
        });
      }
      if (url.endsWith('/api/v1/auth/login')) {
        return new Response(
          JSON.stringify({
            user: {
              id: 'usr-new-1',
              email: 'newres@example.org',
              full_name: 'New Resident',
              role: 'resident',
              organisation_id: 'org-lower-basin',
              email_verified: true,
              mfa_enabled: false,
            },
            csrf_token: 'csrf-tok-1',
          }),
          { status: 200, headers: { 'content-type': 'application/json' } },
        );
      }
      return new Response('{}', { status: 200, headers: { 'content-type': 'application/json' } });
    });
    vi.stubGlobal('fetch', fetchMock);

    renderWithProviders('/auth');

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /^Sign In to Workspace$/i })).toBeInTheDocument();
    });

    // Validation error on empty form
    fireEvent.click(screen.getByRole('button', { name: /^Sign In to Workspace$/i }));
    expect(await screen.findByText(/Enter both email and password/i)).toBeInTheDocument();

    // Switch to Register mode
    fireEvent.click(screen.getByRole('button', { name: /^Register Resident$/i }));
    fireEvent.change(screen.getByLabelText(/Full Name/i), { target: { value: 'New Resident' } });
    fireEvent.change(screen.getByLabelText(/Work or Resident Email/i), {
      target: { value: 'newres@example.org' },
    });
    fireEvent.change(screen.getByLabelText(/Password/i), { target: { value: 'StrongPass#99!' } });
    fireEvent.click(screen.getByRole('button', { name: /Create Resident Account/i }));

    await waitFor(() => {
      expect(screen.getByLabelText(/Verify Email Token/i)).toHaveValue('tok-dev-123');
    });

    fireEvent.click(screen.getByRole('button', { name: /^Verify Email$/i }));
    await waitFor(() => {
      expect(screen.getByText(/Email verified in Oracle Database/i)).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole('button', { name: /^Sign In to Workspace$/i }));
    await waitFor(() => {
      expect(screen.getByText(/Resident Workspace Rendered/i)).toBeInTheDocument();
    });
  });
});
