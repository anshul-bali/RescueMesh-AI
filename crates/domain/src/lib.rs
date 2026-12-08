use serde::{Deserialize, Serialize};
use thiserror::Error;
use utoipa::ToSchema;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    #[error("Forbidden: {0}")]
    Forbidden(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Too many requests: {0}")]
    RateLimited(String),

    #[error("Dependency unavailable: {0}")]
    DependencyUnavailable(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn status_code(&self) -> u16 {
        match self {
            AppError::BadRequest(_) => 400,
            AppError::Unauthorized(_) => 401,
            AppError::Forbidden(_) => 403,
            AppError::NotFound(_) => 404,
            AppError::Conflict(_) => 409,
            AppError::RateLimited(_) => 429,
            AppError::DependencyUnavailable(_) => 503,
            AppError::Internal(_) => 500,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            AppError::BadRequest(_) => "BAD_REQUEST",
            AppError::Unauthorized(_) => "UNAUTHORIZED",
            AppError::Forbidden(_) => "FORBIDDEN",
            AppError::NotFound(_) => "NOT_FOUND",
            AppError::Conflict(_) => "CONFLICT",
            AppError::RateLimited(_) => "RATE_LIMITED",
            AppError::DependencyUnavailable(_) => "DEPENDENCY_UNAVAILABLE",
            AppError::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApiErrorResponse {
    pub code: &'static str,
    pub error: String,
    pub status: u16,
    pub request_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    Resident,
    Coordinator,
    Administrator,
    DemoResident,
    DemoCoordinator,
    DemoAdministrator,
}

impl UserRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            UserRole::Resident => "resident",
            UserRole::Coordinator => "coordinator",
            UserRole::Administrator => "administrator",
            UserRole::DemoResident => "demo_resident",
            UserRole::DemoCoordinator => "demo_coordinator",
            UserRole::DemoAdministrator => "demo_administrator",
        }
    }

    pub fn is_demo(&self) -> bool {
        matches!(
            self,
            UserRole::DemoResident | UserRole::DemoCoordinator | UserRole::DemoAdministrator
        )
    }

    pub fn from_db(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "resident" => Some(UserRole::Resident),
            "coordinator" => Some(UserRole::Coordinator),
            "administrator" | "admin" => Some(UserRole::Administrator),
            "demo_resident" => Some(UserRole::DemoResident),
            "demo_coordinator" => Some(UserRole::DemoCoordinator),
            "demo_administrator" => Some(UserRole::DemoAdministrator),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    WarningsRead,
    AssistanceCreate,
    ProfileManageOwn,
    PreparednessManageOwn,
    NotificationsRead,
    IncidentsRead,
    ProposalsDecide,
    IntelligenceIngest,
    SensorsIngest,
    OperationsManage,
    VerificationDecide,
    AgentRunManage,
    OrganisationManageMembers,
    AuditRead,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PublicUser {
    pub id: String,
    pub email: String,
    pub full_name: String,
    pub role: UserRole,
    pub email_verified: bool,
    pub mfa_enabled: bool,
    pub organisation_id: Option<String>,
}

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct ResidentSensitiveData {
    pub phone_number: Option<String>,
    pub medical_notes: Option<String>,
    pub household_address: Option<String>,
    pub precise_lat: Option<f64>,
    pub precise_lon: Option<f64>,
}

impl std::fmt::Debug for ResidentSensitiveData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResidentSensitiveData")
            .field("has_phone", &self.phone_number.is_some())
            .field("has_medical_notes", &self.medical_notes.is_some())
            .field("has_address", &self.household_address.is_some())
            .field(
                "has_coordinates",
                &(self.precise_lat.is_some() && self.precise_lon.is_some()),
            )
            .finish()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct UserProfileResponse {
    pub user: PublicUser,
    pub sensitive: Option<ResidentSensitiveData>,
    pub encryption_key_version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct SessionSummary {
    pub id: String,
    pub organisation_id: Option<String>,
    pub ip_prefix: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: String,
    pub expires_at: String,
    pub current: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct OrganisationMemberView {
    pub user_id: String,
    pub email: String,
    pub full_name: String,
    pub org_role: UserRole,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct IncidentRecord {
    pub id: String,
    pub title: String,
    pub sector: String,
    pub severity: String,
    pub assigned_team: String,
    pub verification_label: String,
    pub confidence_pct: i32,
    pub water_level_m: f64,
    pub rainfall_mm_hr: i32,
    pub evidence_summary: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ShelterRecord {
    pub id: String,
    pub name: String,
    pub sector: String,
    pub distance_km: f64,
    pub available_beds: i32,
    pub total_beds: i32,
    pub accessibility: String,
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ProposalRecord {
    pub id: String,
    pub title: String,
    pub agent: String,
    pub confidence_pct: i32,
    pub urgency: String,
    pub description: String,
    pub action_label: String,
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AuditLogRecord {
    pub id: String,
    pub actor_id: String,
    pub actor_role: String,
    pub action_text: String,
    pub outcome: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct AssistanceRequestPayload {
    pub assistance_type: String,
    pub household_notes: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AssistanceResponse {
    pub request_id: String,
    pub status: String,
    pub message: String,
    pub persisted_to_oracle: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DatabaseHealth {
    pub connected: bool,
    pub driver: &'static str,
    pub status: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ReadinessResponse {
    pub status: &'static str,
    pub app_env: String,
    pub service: &'static str,
    pub oracle_db: DatabaseHealth,
    pub timestamp_utc: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct LivenessResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub timestamp_utc: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceQualityState {
    Valid,
    Stale,
    Contradictory,
    MissingData,
    UnavailableUpstream,
    Synthetic,
}

impl EvidenceQualityState {
    pub fn as_str(&self) -> &'static str {
        match self {
            EvidenceQualityState::Valid => "valid",
            EvidenceQualityState::Stale => "stale",
            EvidenceQualityState::Contradictory => "contradictory",
            EvidenceQualityState::MissingData => "missing_data",
            EvidenceQualityState::UnavailableUpstream => "unavailable_upstream",
            EvidenceQualityState::Synthetic => "synthetic",
        }
    }

    pub fn from_db(v: &str) -> Self {
        match v.trim().to_ascii_lowercase().as_str() {
            "stale" => Self::Stale,
            "contradictory" => Self::Contradictory,
            "missing_data" => Self::MissingData,
            "unavailable_upstream" => Self::UnavailableUpstream,
            "synthetic" => Self::Synthetic,
            _ => Self::Valid,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceVerificationStatus {
    Verified,
    Unverified,
    Conflicting,
    Rejected,
}

impl EvidenceVerificationStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            EvidenceVerificationStatus::Verified => "verified",
            EvidenceVerificationStatus::Unverified => "unverified",
            EvidenceVerificationStatus::Conflicting => "conflicting",
            EvidenceVerificationStatus::Rejected => "rejected",
        }
    }

    pub fn from_db(v: &str) -> Self {
        match v.trim().to_ascii_lowercase().as_str() {
            "verified" => Self::Verified,
            "conflicting" => Self::Conflicting,
            "rejected" => Self::Rejected,
            _ => Self::Unverified,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct NormalizedEvidenceRecord {
    pub id: String,
    pub organisation_id: String,
    pub disaster_event_id: Option<String>,
    pub source_id: String,
    pub source_code: String,
    pub source_url: String,
    pub observed_at: String,
    pub ingested_at: String,
    pub geographic_scope: String,
    pub measurement_units: String,
    pub quality_state: EvidenceQualityState,
    pub verification_status: EvidenceVerificationStatus,
    pub content_checksum: String,
    pub confidence_pct: f64,
    pub summary: String,
    pub normalized_payload_json: serde_json::Value,
    pub freshness_seconds: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct IngestionProviderStatus {
    pub source_code: String,
    pub source_url: String,
    pub license_type: String,
    pub status: String,
    pub last_synced_at: Option<String>,
    pub freshness_seconds: Option<i64>,
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct IotSensorIngestPayload {
    pub sensor_code: String,
    pub sector: String,
    pub disaster_event_id: Option<String>,
    pub metric_name: String,
    pub metric_value: f64,
    pub unit: String,
    pub observed_at_utc: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct SensorReadingRecord {
    pub id: String,
    pub organisation_id: String,
    pub disaster_event_id: Option<String>,
    pub sensor_code: String,
    pub metric_name: String,
    pub metric_value: f64,
    pub unit: String,
    pub recorded_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct WeatherObservationRecord {
    pub id: String,
    pub organisation_id: String,
    pub station_code: String,
    pub sector: String,
    pub rainfall_mm_hr: f64,
    pub temperature_c: f64,
    pub wind_kmh: f64,
    pub wind_direction: String,
    pub observed_at: String,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct CreateDisasterEventPayload {
    pub code: String,
    pub title: String,
    pub hazard_type: String,
    pub sector: String,
    pub severity: String,
    pub status: Option<String>,
    pub is_synthetic: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct DisasterEventDetail {
    pub id: String,
    pub organisation_id: String,
    pub code: String,
    pub title: String,
    pub hazard_type: String,
    pub sector: String,
    pub severity: String,
    pub status: String,
    pub is_synthetic: bool,
    pub started_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct CreateRiskZonePayload {
    pub disaster_event_id: Option<String>,
    pub zone_code: String,
    pub sector: String,
    pub severity: String,
    pub geojson_boundary: serde_json::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RiskZoneRecord {
    pub id: String,
    pub organisation_id: String,
    pub disaster_event_id: Option<String>,
    pub zone_code: String,
    pub sector: String,
    pub severity: String,
    pub geojson_boundary: serde_json::Value,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct CreateAlertPayload {
    pub disaster_event_id: String,
    pub title: String,
    pub body: String,
    pub severity: String,
    pub expires_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct EmergencyAlertRecord {
    pub id: String,
    pub organisation_id: String,
    pub disaster_event_id: String,
    pub title: String,
    pub body: String,
    pub severity: String,
    pub issued_by: Option<String>,
    pub issued_at: String,
    pub expires_at: Option<String>,
    pub is_authoritative: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AssistanceRequestSummary {
    pub id: String,
    pub organisation_id: String,
    pub user_id: String,
    pub assistance_type: String,
    pub status: String,
    pub assigned_unit: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct UpsertPreparednessPlanPayload {
    pub household_size: i32,
    pub checklist: Vec<PreparednessChecklistItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PreparednessChecklistItem {
    pub id: String,
    pub label: String,
    pub completed: bool,
    pub category: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PreparednessPlanRecord {
    pub id: String,
    pub organisation_id: String,
    pub user_id: String,
    pub household_size: i32,
    pub checklist: Vec<PreparednessChecklistItem>,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct CreateShelterPayload {
    pub code: String,
    pub name: String,
    pub sector: String,
    pub latitude: f64,
    pub longitude: f64,
    pub available_beds: i32,
    pub total_beds: i32,
    pub accessibility_notes: Option<String>,
    pub status: String,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct UpdateShelterPayload {
    pub available_beds: Option<i32>,
    pub status: Option<String>,
    pub accessibility_notes: Option<String>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct CreateResourcePayload {
    pub resource_code: String,
    pub resource_type: String,
    pub quantity_available: i32,
    pub location_sector: String,
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct EmergencyResourceRecord {
    pub id: String,
    pub organisation_id: String,
    pub resource_code: String,
    pub resource_type: String,
    pub quantity_available: i32,
    pub location_sector: String,
    pub status: String,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct CreateResponseTeamPayload {
    pub team_code: String,
    pub team_name: String,
    pub capability: String,
    pub readiness_status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ResponseTeamRecord {
    pub id: String,
    pub organisation_id: String,
    pub team_code: String,
    pub team_name: String,
    pub capability: String,
    pub readiness_status: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum VerificationOutcome {
    Verified,
    Unresolved,
    Failed,
}

impl VerificationOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            VerificationOutcome::Verified => "verified",
            VerificationOutcome::Unresolved => "unresolved",
            VerificationOutcome::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct SubmitVerificationPayload {
    pub task_id: String,
    pub completion_notes: String,
    pub evidence_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct VerificationRecordView {
    pub id: String,
    pub organisation_id: String,
    pub task_id: Option<String>,
    pub verifier_type: String,
    pub outcome: VerificationOutcome,
    pub passed: bool,
    pub confidence_pct: f64,
    pub notes: String,
    pub follow_up_recommendations: Vec<String>,
    pub verified_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct NotificationRecord {
    pub id: String,
    pub organisation_id: String,
    pub user_id: Option<String>,
    pub channel: String,
    pub severity: String,
    pub summary: String,
    pub delivery_status: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct OutboxEventRecord {
    pub id: String,
    pub organisation_id: Option<String>,
    pub event_topic: String,
    pub payload_json: serde_json::Value,
    pub status: String,
    pub attempts: i32,
    pub created_at: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AgentRunState {
    Queued,
    RunningEvidence,
    RunningPreparedness,
    RunningCoordination,
    AwaitingHumanApproval,
    RunningVerification,
    Completed,
    Cancelled,
    Failed,
    DeadLettered,
}

impl AgentRunState {
    pub fn as_str(&self) -> &'static str {
        match self {
            AgentRunState::Queued => "queued",
            AgentRunState::RunningEvidence => "running_evidence",
            AgentRunState::RunningPreparedness => "running_preparedness",
            AgentRunState::RunningCoordination => "running_coordination",
            AgentRunState::AwaitingHumanApproval => "awaiting_human_approval",
            AgentRunState::RunningVerification => "running_verification",
            AgentRunState::Completed => "completed",
            AgentRunState::Cancelled => "cancelled",
            AgentRunState::Failed => "failed",
            AgentRunState::DeadLettered => "dead_lettered",
        }
    }
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct StartAgentRunPayload {
    pub disaster_event_id: Option<String>,
    pub sector: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub idempotency_key: Option<String>,
    pub trigger_live_ingestion: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct EvidenceAgentOutput {
    pub sector: String,
    pub severity: String,
    pub confidence_pct: f64,
    pub source_ids: Vec<String>,
    pub conflicting_sources: Vec<String>,
    pub stale_sources: Vec<String>,
    pub unavailable_sources: Vec<String>,
    pub freshness_ok: bool,
    pub decision_summary: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PreparednessAgentOutput {
    pub headline: String,
    pub risk_level: String,
    pub vulnerable_groups: Vec<String>,
    pub safety_actions: Vec<String>,
    pub uncertainty_note: String,
    pub is_official_evacuation_order: bool,
    pub cited_evidence_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ProposedTaskDraft {
    pub title: String,
    pub description: String,
    pub priority: String,
    pub recommended_team_code: Option<String>,
    pub requires_human_approval: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct CoordinationAgentOutput {
    pub pending_assistance_count: usize,
    pub resource_conflicts: Vec<String>,
    pub proposed_tasks: Vec<ProposedTaskDraft>,
    pub requires_human_approval: bool,
    pub decision_summary: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct VerificationAgentOutput {
    pub task_id: String,
    pub outcome: VerificationOutcome,
    pub passed: bool,
    pub confidence_pct: f64,
    pub criteria_results: Vec<String>,
    pub follow_up_recommendations: Vec<String>,
    pub decision_summary: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AgentRunSummary {
    pub id: String,
    pub organisation_id: String,
    pub disaster_event_id: Option<String>,
    pub trace_id: String,
    pub idempotency_key: Option<String>,
    pub status: String,
    pub current_stage: String,
    pub total_latency_ms: i64,
    pub error_summary: Option<String>,
    pub started_at: String,
    pub completed_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AgentEventRecord {
    pub id: String,
    pub agent_run_id: String,
    pub agent_name: String,
    pub step_order: i32,
    pub status: String,
    pub output_summary: serde_json::Value,
    pub confidence_pct: f64,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AiProviderLogRecord {
    pub id: String,
    pub agent_run_id: String,
    pub provider: String,
    pub model_name: String,
    pub latency_ms: i64,
    pub retry_count: i32,
    pub prompt_tokens: i32,
    pub completion_tokens: i32,
    pub status: String,
    pub error_message: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AgentJobRecord {
    pub id: String,
    pub organisation_id: String,
    pub agent_run_id: String,
    pub job_type: String,
    pub idempotency_key: String,
    pub payload_json: serde_json::Value,
    pub status: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub next_run_at: String,
    pub timeout_at: Option<String>,
    pub dead_letter_reason: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct LiveStreamEvent {
    pub event_id: String,
    pub organisation_id: String,
    pub topic: String,
    pub payload: serde_json::Value,
    pub emitted_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AuthEventRecord {
    pub id: String,
    pub user_id: Option<String>,
    pub event_type: String,
    pub outcome: String,
    pub ip_prefix: Option<String>,
    pub detail: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct AdminUpdateUserPayload {
    pub role: Option<UserRole>,
    pub is_active: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct DemoRoleIdentity {
    pub role: UserRole,
    pub email: String,
    pub display_name: String,
    pub summary: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct DemoSessionRequest {
    pub role: String,
    pub reset_visitor: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct DemoSessionResponse {
    pub session_token: String,
    pub csrf_token: String,
    pub user: PublicUser,
    pub visitor_id: String,
    pub expires_at: String,
    pub ttl_minutes: i64,
    pub backend_mode: String,
    pub ai_mode: String,
    pub actions_used: u32,
    pub actions_quota: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct DemoScenarioStepView {
    pub step_number: u8,
    pub title: String,
    pub actor_role: String,
    pub required_role: Option<UserRole>,
    pub status: String,
    pub summary: String,
    pub artifact_ids: Vec<String>,
    pub completed_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct DemoScenarioState {
    pub visitor_id: Option<String>,
    pub organisation_id: Option<String>,
    pub active_role: Option<UserRole>,
    pub active_email: Option<String>,
    pub expires_at: Option<String>,
    pub actions_used: u32,
    pub actions_quota: u32,
    pub backend_mode: String,
    pub ai_mode: String,
    pub current_step: u8,
    pub latest_run_id: Option<String>,
    pub latest_task_id: Option<String>,
    pub latest_request_id: Option<String>,
    pub steps: Vec<DemoScenarioStepView>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct DemoScenarioStepRequest {
    pub step: Option<u8>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DemoEnvironmentStatus {
    pub enabled: bool,
    pub backend_mode: String,
    pub dedicated_demo_oracle_configured: bool,
    pub ai_mode: String,
    pub live_ai_allowed: bool,
    pub session_ttl_minutes: i64,
    pub actions_quota_per_session: u32,
    pub active_visitors: usize,
    pub demo_identities: Vec<DemoRoleIdentity>,
}
