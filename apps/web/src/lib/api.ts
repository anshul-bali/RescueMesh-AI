export interface ApiStatusResponse {
  status: string;
  service: string;
  runtime: string;
  oracle_db: {
    connected: boolean;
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
}

export interface RegisterPayload {
  email: string;
  password: string;
  full_name: string;
  role?: 'resident' | 'coordinator' | 'admin';
}

export interface AuthUser {
  id: string;
  email: string;
  full_name: string;
  role: 'resident' | 'coordinator' | 'admin';
  mode: 'authenticated' | 'synthetic_demo';
}

export interface AuthResponse {
  token: string;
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
const TOKEN_STORAGE_KEY = 'rescuemesh-auth-token';

export function getStoredToken(): string | null {
  return typeof window === 'undefined' ? null : window.localStorage.getItem(TOKEN_STORAGE_KEY);
}

export function setStoredToken(token: string | null) {
  if (typeof window === 'undefined') return;
  if (token) {
    window.localStorage.setItem(TOKEN_STORAGE_KEY, token);
  } else {
    window.localStorage.removeItem(TOKEN_STORAGE_KEY);
  }
}

async function apiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  const token = getStoredToken();
  const headers = new Headers(init.headers);
  if (!headers.has('Content-Type') && init.body) {
    headers.set('Content-Type', 'application/json');
  }
  if (token) {
    headers.set('Authorization', `Bearer ${token}`);
  }

  const response = await fetch(`${API_BASE}${path}`, {
    ...init,
    headers,
  });

  if (!response.ok) {
    let errorMessage = `HTTP ${response.status}`;
    try {
      const payload = (await response.json()) as { error?: string; message?: string };
      errorMessage = payload.error || payload.message || errorMessage;
    } catch {
      // Ignore JSON parse error for non-JSON error responses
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
    apiFetch<AuthResponse>('/api/v1/auth/register', {
      method: 'POST',
      body: JSON.stringify(payload),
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
