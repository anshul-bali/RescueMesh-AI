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
#[serde(rename_all = "lowercase")]
pub enum UserRole {
    Resident,
    Coordinator,
    Admin,
}

impl UserRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            UserRole::Resident => "resident",
            UserRole::Coordinator => "coordinator",
            UserRole::Admin => "admin",
        }
    }

    pub fn from_db(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "resident" => Some(UserRole::Resident),
            "coordinator" => Some(UserRole::Coordinator),
            "admin" => Some(UserRole::Admin),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PublicUser {
    pub id: String,
    pub email: String,
    pub full_name: String,
    pub role: UserRole,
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
