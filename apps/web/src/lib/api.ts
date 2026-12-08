export type UserRole =
  | 'resident'
  | 'coordinator'
  | 'administrator'
  | 'demo_resident'
  | 'demo_coordinator'
  | 'demo_administrator';

export interface ApiErrorBody {
  code?: string;
  error?: string;
  message?: string;
  status?: number;
  request_id?: string | null;
}

export class ApiClientError extends Error {
  readonly status: number;
  readonly code: string;
  readonly requestId?: string | null;

  constructor(status: number, code: string, message: string, requestId?: string | null) {
    super(message);
    this.name = 'ApiClientError';
    this.status = status;
    this.code = code;
    this.requestId = requestId;
  }
}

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
  ai_providers: string[];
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
  organisation_id?: string;
  sensitive?: ResidentSensitiveData;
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

export interface ResidentSensitiveData {
  phone_number?: string | null;
  medical_notes?: string | null;
  household_address?: string | null;
  precise_lat?: number | null;
  precise_lon?: number | null;
}

export interface UserProfileResponse {
  user: AuthUser;
  sensitive: ResidentSensitiveData | null;
  encryption_key_version: string;
}

export interface SessionSummary {
  id: string;
  organisation_id: string | null;
  ip_prefix: string | null;
  user_agent: string | null;
  created_at: string;
  expires_at: string;
  current: boolean;
}

export interface MfaEnrollResponse {
  secret_base32: string;
  otpauth_uri: string;
}

export interface MfaActivateResponse {
  enabled: boolean;
  recovery_codes: string[];
}

export interface OrganisationMemberView {
  user_id: string;
  email: string;
  full_name: string;
  org_role: UserRole;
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

export interface DisasterEventDetail {
  id: string;
  organisation_id: string;
  code: string;
  title: string;
  hazard_type: string;
  sector: string;
  severity: 'Critical' | 'High' | 'Advisory' | string;
  status: string;
  is_synthetic: boolean;
  started_at: string;
  updated_at: string;
}

export interface CreateDisasterEventPayload {
  code: string;
  title: string;
  hazard_type: string;
  sector: string;
  severity: string;
  status?: string;
}

export interface RiskZoneRecord {
  id: string;
  organisation_id: string;
  disaster_event_id: string | null;
  zone_code: string;
  sector: string;
  severity: string;
  geojson_boundary: Record<string, unknown>;
  updated_at: string;
}

export interface CreateRiskZonePayload {
  disaster_event_id?: string | null;
  zone_code: string;
  sector: string;
  severity: string;
  geojson_boundary: Record<string, unknown>;
}

export interface NormalizedEvidenceRecord {
  id: string;
  organisation_id: string;
  disaster_event_id: string | null;
  source_id: string;
  source_code: string;
  source_url: string;
  observed_at: string;
  ingested_at: string;
  geographic_scope: string;
  measurement_units: string;
  quality_state: 'valid' | 'stale' | 'contradictory' | 'missing_data' | 'unavailable_upstream' | 'synthetic';
  verification_status: 'verified' | 'unverified' | 'conflicting' | 'rejected';
  content_checksum: string;
  confidence_pct: number;
  summary: string;
  normalized_payload_json: Record<string, unknown>;
  freshness_seconds: number;
}

export interface IngestionProviderStatus {
  source_code: string;
  source_url: string;
  license_type: string;
  status: string;
  last_synced_at: string | null;
  freshness_seconds: number | null;
  last_error: string | null;
}

export interface IngestRequestPayload {
  sector: string;
  latitude: number;
  longitude: number;
  disaster_event_id?: string | null;
  usgs_site_id?: string | null;
}

export interface IngestResponsePayload {
  ingested_count: number;
  highest_severity: string;
  freshness_ok: boolean;
  conflicting_sources: string[];
  stale_sources: string[];
  unavailable_sources: string[];
  records: NormalizedEvidenceRecord[];
}

export interface WeatherObservationRecord {
  id: string;
  organisation_id: string;
  station_code: string;
  sector: string;
  rainfall_mm_hr: number;
  temperature_c: number;
  wind_kmh: number;
  wind_direction: string;
  observed_at: string;
}

export interface EmergencyAlertRecord {
  id: string;
  organisation_id: string;
  disaster_event_id: string;
  title: string;
  body: string;
  severity: string;
  issued_by: string | null;
  issued_at: string;
  expires_at: string | null;
  is_authoritative: boolean;
}

export interface CreateAlertPayload {
  disaster_event_id: string;
  title: string;
  body: string;
  severity: string;
}

export interface ShelterRecord {
  id: string;
  name: string;
  sector: string;
  distance_km: number;
  available_beds: number;
  total_beds: number;
  accessibility: string;
  status: string;
}

export interface CreateShelterPayload {
  code: string;
  name: string;
  sector: string;
  latitude: number;
  longitude: number;
  available_beds: number;
  total_beds: number;
  accessibility_notes?: string;
  status: string;
}

export interface UpdateShelterPayload {
  available_beds?: number;
  status?: string;
  accessibility_notes?: string;
}

export interface ResidentWarningsPayload {
  advisory: string;
  shelters: ShelterRecord[];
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

export interface AssistanceRequestSummary {
  id: string;
  organisation_id: string;
  user_id: string;
  assistance_type: string;
  status: string;
  assigned_unit: string | null;
  created_at: string;
  updated_at: string;
}

export interface PreparednessChecklistItem {
  id: string;
  label: string;
  completed: boolean;
  category: string;
}

export interface PreparednessPlanRecord {
  id: string;
  organisation_id: string;
  user_id: string;
  household_size: number;
  checklist: PreparednessChecklistItem[];
  updated_at: string;
}

export interface ProposalRecord {
  id: string;
  title: string;
  agent: string;
  confidence_pct: number;
  urgency: 'Urgent' | 'High' | 'Advisory' | string;
  description: string;
  action_label: string;
  status: string;
}

export interface EmergencyResourceRecord {
  id: string;
  organisation_id: string;
  resource_code: string;
  resource_type: string;
  quantity_available: number;
  location_sector: string;
  status: string;
}

export interface ResponseTeamRecord {
  id: string;
  organisation_id: string;
  team_code: string;
  team_name: string;
  capability: string;
  readiness_status: string;
}

export interface VerificationRecordView {
  id: string;
  organisation_id: string;
  task_id: string | null;
  verifier_type: string;
  outcome: 'verified' | 'unresolved' | 'failed';
  passed: boolean;
  confidence_pct: number;
  notes: string;
  follow_up_recommendations: string[];
  verified_at: string;
}

export interface VerifyTaskResponse {
  agent_output: {
    task_id: string;
    outcome: 'verified' | 'unresolved' | 'failed';
    passed: boolean;
    confidence_pct: number;
    criteria_results: string[];
    follow_up_recommendations: string[];
    decision_summary: string;
  };
  record: VerificationRecordView;
}

export interface NotificationRecord {
  id: string;
  organisation_id: string;
  user_id: string | null;
  channel: string;
  severity: string;
  summary: string;
  delivery_status: string;
  created_at: string;
}

export interface AgentRunSummary {
  id: string;
  organisation_id: string;
  disaster_event_id: string | null;
  trace_id: string;
  idempotency_key: string | null;
  status: string;
  current_stage: string;
  total_latency_ms: number;
  error_summary: string | null;
  started_at: string;
  completed_at: string | null;
}

export interface AgentEventRecord {
  id: string;
  agent_run_id: string;
  agent_name: string;
  step_order: number;
  status: string;
  output_summary: Record<string, unknown>;
  confidence_pct: number;
  created_at: string;
}

export interface AiProviderLogRecord {
  id: string;
  agent_run_id: string;
  provider: string;
  model_name: string;
  latency_ms: number;
  retry_count: number;
  prompt_tokens: number;
  completion_tokens: number;
  status: string;
  error_message: string | null;
  created_at: string;
}

export interface AgentRunDetailResponse {
  run: AgentRunSummary;
  events: AgentEventRecord[];
  provider_logs: AiProviderLogRecord[];
}

export interface ProviderHealthMetric {
  provider: string;
  circuit_open: boolean;
  consecutive_failures: number;
  total_calls: number;
  total_failures: number;
  total_rate_limits: number;
}

export interface AuditLogRecord {
  id: string;
  actor_id: string;
  actor_role: string;
  action_text: string;
  outcome: string;
  created_at: string;
}

export interface AuthEventRecord {
  id: string;
  user_id: string | null;
  event_type: string;
  outcome: string;
  ip_prefix: string | null;
  detail: string | null;
  created_at: string;
}

export interface OpenApiSpec {
  openapi: string;
  info: { title: string; version: string; description?: string };
  paths: Record<string, Record<string, { summary?: string; description?: string }>>;
}

export interface DemoRoleIdentity {
  role: UserRole;
  email: string;
  display_name: string;
  summary: string;
}

export interface DemoEnvironmentStatus {
  enabled: boolean;
  backend_mode: string;
  dedicated_demo_oracle_configured: boolean;
  ai_mode: string;
  live_ai_allowed: boolean;
  session_ttl_minutes: number;
  actions_quota_per_session: number;
  active_visitors: number;
  demo_identities: DemoRoleIdentity[];
}

export interface DemoSessionRequest {
  role: string;
  reset_visitor?: boolean;
}

export interface DemoSessionResponse {
  session_token: string;
  csrf_token: string;
  user: AuthUser;
  visitor_id: string;
  expires_at: string;
  ttl_minutes: number;
  backend_mode: string;
  ai_mode: string;
  actions_used: number;
  actions_quota: number;
}

export interface DemoScenarioStepView {
  step_number: number;
  title: string;
  actor_role: string;
  required_role?: UserRole | null;
  status: string;
  summary: string;
  artifact_ids: string[];
  completed_at?: string | null;
}

export interface DemoScenarioState {
  visitor_id?: string | null;
  organisation_id?: string | null;
  active_role?: UserRole | null;
  active_email?: string | null;
  expires_at?: string | null;
  actions_used: number;
  actions_quota: number;
  backend_mode: string;
  ai_mode: string;
  current_step: number;
  latest_run_id?: string | null;
  latest_task_id?: string | null;
  latest_request_id?: string | null;
  steps: DemoScenarioStepView[];
}

export const API_BASE =
  (import.meta.env.VITE_API_BASE_URL as string | undefined)?.replace(/\/+$/, '') || '';

// Keep CSRF token solely in memory (and rm_csrf cookie), never in persistent localStorage.
let memoryCsrfToken: string | null = null;

function readCsrfCookie(): string | null {
  if (typeof document !== 'undefined') {
    for (const part of document.cookie.split(';')) {
      const idx = part.indexOf('=');
      if (idx > 0) {
        const k = part.slice(0, idx).trim();
        const v = part.slice(idx + 1).trim();
        if (k === 'rm_csrf' && v) return v;
      }
    }
  }
  return memoryCsrfToken;
}

export function setCsrfToken(token: string | null) {
  memoryCsrfToken = token;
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

  let response: Response;
  try {
    response = await fetch(`${API_BASE}${path}`, {
      ...init,
      credentials: 'include',
      headers,
    });
  } catch (err) {
    const msg = err instanceof Error ? err.message : 'Network connection failed';
    throw new ApiClientError(0, 'NETWORK_ERROR', `Unable to reach RescueMesh API (${msg})`);
  }

  if (!response.ok) {
    let body: ApiErrorBody = {};
    try {
      body = (await response.json()) as ApiErrorBody;
    } catch {
      // Ignore parse failure
    }
    throw new ApiClientError(
      response.status,
      body.code || `HTTP_${response.status}`,
      body.error || body.message || `Request failed with HTTP ${response.status}`,
      body.request_id,
    );
  }

  return (await response.json()) as T;
}

export const apiClient = {
  // Public & OpenAPI
  getStatus: () => apiFetch<ApiStatusResponse>('/api/v1/status'),
  getOpenApi: () => apiFetch<OpenApiSpec>('/api/v1/openapi.json'),

  // Auth & Identity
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
  verifyEmail: (token: string) =>
    apiFetch<{ email_verified: boolean }>('/api/v1/auth/verify-email', {
      method: 'POST',
      body: JSON.stringify({ token }),
    }),
  requestPasswordReset: (email: string) =>
    apiFetch<{ dev_reset_token?: string | null }>('/api/v1/auth/password-reset/request', {
      method: 'POST',
      body: JSON.stringify({ email }),
    }),
  confirmPasswordReset: (token: string, new_password: string) =>
    apiFetch<{ password_reset: boolean }>('/api/v1/auth/password-reset/confirm', {
      method: 'POST',
      body: JSON.stringify({ token, new_password }),
    }),
  logout: () =>
    apiFetch<{ revoked: boolean }>('/api/v1/auth/logout', { method: 'POST' }),
  getMe: () => apiFetch<AuthUser>('/api/v1/auth/me'),
  getSessions: () => apiFetch<SessionSummary[]>('/api/v1/auth/sessions'),
  revokeSession: (id: string) =>
    apiFetch<{ revoked: boolean }>(`/api/v1/auth/sessions/${encodeURIComponent(id)}/revoke`, {
      method: 'POST',
    }),
  revokeAllSessions: () =>
    apiFetch<{ revoked_all: boolean }>('/api/v1/auth/sessions/revoke-all', { method: 'POST' }),
  enrollMfa: () => apiFetch<MfaEnrollResponse>('/api/v1/auth/mfa/enroll', { method: 'POST' }),
  verifyMfa: (code: string) =>
    apiFetch<MfaActivateResponse>('/api/v1/auth/mfa/verify', {
      method: 'POST',
      body: JSON.stringify({ code }),
    }),
  disableMfa: (code: string) =>
    apiFetch<{ mfa_disabled: boolean }>('/api/v1/auth/mfa/disable', {
      method: 'POST',
      body: JSON.stringify({ code }),
    }),
  getProfile: () => apiFetch<UserProfileResponse>('/api/v1/identity/profile'),
  updateProfile: (payload: { full_name?: string; sensitive?: ResidentSensitiveData }) =>
    apiFetch<UserProfileResponse>('/api/v1/identity/profile', {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),

  // Disaster Intelligence & Operations
  getIncidents: () => apiFetch<IncidentRecord[]>('/api/v1/incidents'),
  getDisasterEvents: () => apiFetch<DisasterEventDetail[]>('/api/v1/disaster-events'),
  createDisasterEvent: (payload: CreateDisasterEventPayload) =>
    apiFetch<DisasterEventDetail>('/api/v1/disaster-events', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  getRiskZones: () => apiFetch<RiskZoneRecord[]>('/api/v1/risk-zones'),
  createRiskZone: (payload: CreateRiskZonePayload) =>
    apiFetch<RiskZoneRecord>('/api/v1/risk-zones', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  getEvidence: () => apiFetch<NormalizedEvidenceRecord[]>('/api/v1/evidence'),
  getIntelligenceSources: () =>
    apiFetch<IngestionProviderStatus[]>('/api/v1/intelligence/sources'),
  triggerIngest: (payload: IngestRequestPayload) =>
    apiFetch<IngestResponsePayload>('/api/v1/intelligence/ingest', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  getWeatherObservations: () =>
    apiFetch<WeatherObservationRecord[]>('/api/v1/weather/observations'),
  getAlerts: () => apiFetch<EmergencyAlertRecord[]>('/api/v1/alerts'),
  createAlert: (payload: CreateAlertPayload) =>
    apiFetch<EmergencyAlertRecord>('/api/v1/alerts', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  // Resident
  getResidentWarnings: () => apiFetch<ResidentWarningsPayload>('/api/v1/residents/warnings'),
  getMyAssistanceRequests: () =>
    apiFetch<AssistanceRequestSummary[]>('/api/v1/residents/assistance'),
  submitAssistanceRequest: (payload: AssistancePayload) =>
    apiFetch<AssistanceResponse>('/api/v1/residents/assistance', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  getPreparednessPlan: () => apiFetch<PreparednessPlanRecord | null>('/api/v1/preparedness/plan'),
  upsertPreparednessPlan: (payload: {
    household_size: number;
    checklist: PreparednessChecklistItem[];
  }) =>
    apiFetch<PreparednessPlanRecord>('/api/v1/preparedness/plan', {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),
  getNotifications: () => apiFetch<NotificationRecord[]>('/api/v1/notifications'),

  // Coordinator Operations & AI Coordination
  getAssistanceQueue: () => apiFetch<AssistanceRequestSummary[]>('/api/v1/assistance-requests'),
  getShelters: () => apiFetch<ShelterRecord[]>('/api/v1/shelters'),
  createShelter: (payload: CreateShelterPayload) =>
    apiFetch<ShelterRecord>('/api/v1/shelters', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  updateShelter: (code: string, payload: UpdateShelterPayload) =>
    apiFetch<ShelterRecord>(`/api/v1/shelters/${encodeURIComponent(code)}`, {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),
  getResources: () => apiFetch<EmergencyResourceRecord[]>('/api/v1/resources'),
  createResource: (payload: {
    resource_code: string;
    resource_type: string;
    quantity_available: number;
    location_sector: string;
    status: string;
  }) =>
    apiFetch<EmergencyResourceRecord>('/api/v1/resources', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  getTeams: () => apiFetch<ResponseTeamRecord[]>('/api/v1/teams'),
  createTeam: (payload: {
    team_code: string;
    team_name: string;
    capability: string;
    readiness_status: string;
  }) =>
    apiFetch<ResponseTeamRecord>('/api/v1/teams', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  getProposals: () => apiFetch<ProposalRecord[]>('/api/v1/agents/proposals'),
  approveProposal: (id: string) =>
    apiFetch<ProposalRecord>(`/api/v1/agents/proposals/${encodeURIComponent(id)}/approve`, {
      method: 'POST',
    }),
  rejectProposal: (id: string) =>
    apiFetch<ProposalRecord>(`/api/v1/agents/proposals/${encodeURIComponent(id)}/reject`, {
      method: 'POST',
    }),
  getVerifications: () => apiFetch<VerificationRecordView[]>('/api/v1/verifications'),
  submitVerification: (payload: {
    task_id: string;
    completion_notes: string;
    evidence_ids: string[];
  }) =>
    apiFetch<VerifyTaskResponse>('/api/v1/verifications', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  // Agent Runs & Telemetry
  getAgentRuns: () => apiFetch<AgentRunSummary[]>('/api/v1/agent-runs'),
  startAgentRun: (
    payload: {
      disaster_event_id?: string | null;
      sector: string;
      latitude?: number;
      longitude?: number;
      idempotency_key?: string;
      trigger_live_ingestion?: boolean;
    },
    sync = true,
  ) =>
    apiFetch<{ run: AgentRunSummary; created: boolean }>(
      `/api/v1/agent-runs${sync ? '?sync=true' : ''}`,
      {
        method: 'POST',
        body: JSON.stringify(payload),
      },
    ),
  getAgentRunDetail: (id: string) =>
    apiFetch<AgentRunDetailResponse>(`/api/v1/agent-runs/${encodeURIComponent(id)}`),
  cancelAgentRun: (id: string) =>
    apiFetch<AgentRunSummary>(`/api/v1/agent-runs/${encodeURIComponent(id)}/cancel`, {
      method: 'POST',
    }),
  getAiGatewayMetrics: () => apiFetch<ProviderHealthMetric[]>('/api/v1/ai-gateway/metrics'),

  // Admin
  getOrgMembers: (orgId: string) =>
    apiFetch<OrganisationMemberView[]>(`/api/v1/orgs/${encodeURIComponent(orgId)}/members`),
  addOrgMember: (orgId: string, payload: { user_id: string; role: UserRole }) =>
    apiFetch<{ updated: boolean }>(`/api/v1/orgs/${encodeURIComponent(orgId)}/members`, {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  adminUpdateUser: (userId: string, payload: { role?: UserRole; is_active?: boolean }) =>
    apiFetch<OrganisationMemberView>(`/api/v1/admin/users/${encodeURIComponent(userId)}`, {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),
  getAuditLogs: () => apiFetch<AuditLogRecord[]>('/api/v1/admin/audit-logs'),
  getAuthEvents: () => apiFetch<AuthEventRecord[]>('/api/v1/admin/auth-events'),

  // Public Restricted Demo Environment
  getDemoStatus: () => apiFetch<DemoEnvironmentStatus>('/api/v1/demo/status'),
  createDemoSession: (payload: DemoSessionRequest) =>
    apiFetch<DemoSessionResponse>('/api/v1/demo/session', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  getDemoScenario: () => apiFetch<DemoScenarioState>('/api/v1/demo/scenario'),
  runDemoScenarioStep: (step?: number) =>
    apiFetch<DemoScenarioState>('/api/v1/demo/scenario/step', {
      method: 'POST',
      body: JSON.stringify({ step: step ?? null }),
    }),
  resetDemoScenario: () =>
    apiFetch<DemoScenarioState>('/api/v1/demo/scenario/reset', {
      method: 'POST',
    }),
};
