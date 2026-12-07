export type UserRole =
  | 'resident'
  | 'coordinator'
  | 'administrator'
  | 'demo_resident'
  | 'demo_coordinator'
  | 'demo_administrator';

export interface ApiStatusResponse {
  status: string;
  app_env: string;
  service: string;
  runtime: string;
  oracle_db: {
    connected: boolean;
    driver: string;
    status: string;
    detail: string;
  };
  cloudflare_edge: {
    status: string;
    tls: string;
  };
  p95_latency_ms: number;
  timestamp_utc: string;
}

export interface LoginPayload {
  email: string;
  password: string;
  totp_code?: string;
  recovery_code?: string;
}

export interface RegisterPayload {
  email: string;
  password: string;
  full_name: string;
}

export interface AuthUser {
  id: string;
  email: string;
  full_name: string;
  role: UserRole;
  email_verified: boolean;
  mfa_enabled: boolean;
  organisation_id: string | null;
}

export interface RegisterResponse {
  user: AuthUser;
  verification_required: boolean;
  dev_verification_token?: string | null;
}

export interface AuthResponse {
  session_token: string;
  csrf_token: string;
  user: AuthUser;
}

export interface IncidentRecord {
  id: string;
  title: string;
  sector: string;
  severity: 'Critical' | 'High' | 'Advisory';
  assigned_team: string;
  verification_label: string;
  confidence_pct: number;
  water_level_m: number;
  rainfall_mm_hr: number;
  evidence_summary: string;
}

export interface ProposalRecord {
  id: string;
  title: string;
  agent: string;
  confidence_pct: number;
  urgency: 'Urgent' | 'High' | 'Advisory';
  description: string;
  action_label: string;
  status: 'pending' | 'approved' | 'rejected';
}

export interface AssistancePayload {
  assistance_type: string;
  household_notes: string;
}

export interface AssistanceResponse {
  request_id: string;
  status: string;
  message: string;
  persisted_to_oracle: boolean;
}

const API_BASE = (import.meta.env.VITE_API_BASE_URL as string | undefined)?.replace(/\/+$/, '') || '';
const CSRF_STORAGE_KEY = 'rescuemesh-csrf-token';

function readCsrfCookie(): string | null {
  if (typeof document === 'undefined') return null;
  for (const part of document.cookie.split(';')) {
    const [k, v] = part.trim().split('=');
    if (k === 'rm_csrf' && v) return v;
  }
  return window.localStorage.getItem(CSRF_STORAGE_KEY);
}

export function setCsrfToken(token: string | null) {
  if (typeof window === 'undefined') return;
  if (token) {
    window.localStorage.setItem(CSRF_STORAGE_KEY, token);
  } else {
    window.localStorage.removeItem(CSRF_STORAGE_KEY);
  }
}

async function apiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers);
  if (!headers.has('Content-Type') && init.body) {
    headers.set('Content-Type', 'application/json');
  }

  const method = (init.method ?? 'GET').toUpperCase();
  if (['POST', 'PUT', 'PATCH', 'DELETE'].includes(method)) {
    const csrf = readCsrfCookie();
    if (csrf) {
      headers.set('X-CSRF-Token', csrf);
    }
  }

  const response = await fetch(`${API_BASE}${path}`, {
    ...init,
    credentials: 'include',
    headers,
  });

  if (!response.ok) {
    let errorMessage = `HTTP ${response.status}`;
    try {
      const payload = (await response.json()) as { error?: string; message?: string };
      errorMessage = payload.error || payload.message || errorMessage;
    } catch {
      // Ignore JSON parse error
    }
    throw new Error(errorMessage);
  }

  return (await response.json()) as T;
}

export const apiClient = {
  getStatus: () => apiFetch<ApiStatusResponse>('/api/v1/status'),
  login: (payload: LoginPayload) =>
    apiFetch<AuthResponse>('/api/v1/auth/login', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  register: (payload: RegisterPayload) =>
    apiFetch<RegisterResponse>('/api/v1/auth/register', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  logout: () =>
    apiFetch<{ revoked: boolean }>('/api/v1/auth/logout', {
      method: 'POST',
    }),
  getMe: () => apiFetch<AuthUser>('/api/v1/auth/me'),
  getIncidents: () => apiFetch<IncidentRecord[]>('/api/v1/incidents'),
  getProposals: () => apiFetch<ProposalRecord[]>('/api/v1/agents/proposals'),
  approveProposal: (id: string) =>
    apiFetch<ProposalRecord>(`/api/v1/agents/proposals/${encodeURIComponent(id)}/approve`, {
      method: 'POST',
    }),
  rejectProposal: (id: string) =>
    apiFetch<ProposalRecord>(`/api/v1/agents/proposals/${encodeURIComponent(id)}/reject`, {
      method: 'POST',
    }),
  submitAssistanceRequest: (payload: AssistancePayload) =>
    apiFetch<AssistanceResponse>('/api/v1/residents/assistance', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
};
