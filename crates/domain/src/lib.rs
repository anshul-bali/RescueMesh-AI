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
    IncidentsRead,
    ProposalsDecide,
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

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct LivenessResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub timestamp_utc: String,
}
