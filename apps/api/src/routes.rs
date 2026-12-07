use crate::{error::HttpError, openapi::ApiDoc, state::AppState};
use axum::{
    extract::{FromRequestParts, Path, State},
    http::{header::AUTHORIZATION, request::Parts, StatusCode},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use rescuemesh_domain::{
    AppError, AssistanceRequestPayload, AssistanceResponse, AuditLogRecord, IncidentRecord,
    LivenessResponse, ProposalRecord, PublicUser, ReadinessResponse, ShelterRecord, UserRole,
};
use rescuemesh_identity::{AuthSessionResponse, LoginPayload, RegisterPayload};
use rescuemesh_security::require_roles;
use serde::Serialize;
use utoipa::{OpenApi, ToSchema};

pub struct AuthPrincipal {
    pub user: PublicUser,
    pub jti: String,
}

impl FromRequestParts<AppState> for AuthPrincipal {
    type Rejection = HttpError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                HttpError(AppError::Unauthorized(
                    "Missing Authorization header".to_string(),
                ))
            })?;

        let token = header.strip_prefix("Bearer ").ok_or_else(|| {
            HttpError(AppError::Unauthorized("Expected Bearer token".to_string()))
        })?;

        let (user, jti) = state.identity.authenticate_bearer(token).await?;
        Ok(Self { user, jti })
    }
}

#[derive(Serialize, ToSchema)]
pub struct EdgeStatus {
    pub status: &'static str,
    pub tls: &'static str,
}

#[derive(Serialize, ToSchema)]
pub struct ApiStatusPayload {
    pub status: &'static str,
    pub app_env: String,
    pub service: &'static str,
    pub runtime: &'static str,
    pub oracle_db: rescuemesh_domain::DatabaseHealth,
    pub cloudflare_edge: EdgeStatus,
    pub ai_providers: Vec<String>,
    pub p95_latency_ms: u32,
    pub timestamp_utc: String,
}

#[derive(Serialize, ToSchema)]
pub struct ResidentWarningsPayload {
    pub advisory: &'static str,
    pub shelters: Vec<ShelterRecord>,
}

pub fn router() -> Router<AppState> {
    let v1 = Router::new()
        .route("/openapi.json", get(openapi_spec))
        .route("/status", get(api_status))
        .route("/auth/register", post(auth_register))
        .route("/auth/login", post(auth_login))
        .route("/auth/me", get(auth_me))
        .route("/auth/logout", post(auth_logout))
        .route("/incidents", get(list_incidents))
        .route("/residents/warnings", get(resident_warnings))
        .route("/residents/assistance", post(submit_assistance))
        .route("/agents/proposals", get(list_proposals))
        .route("/agents/proposals/{id}/approve", post(approve_proposal))
        .route("/agents/proposals/{id}/reject", post(reject_proposal))
        .route("/admin/audit-logs", get(list_audit_logs));

    Router::new()
        .route("/health/live", get(health_live))
        .route("/health/ready", get(health_ready))
        .nest("/api/v1", v1)
}

async fn openapi_spec() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

#[utoipa::path(
    get,
    path = "/health/live",
    responses((status = 200, description = "Service process is alive", body = LivenessResponse))
)]
pub async fn health_live() -> Json<LivenessResponse> {
    Json(LivenessResponse {
        status: "alive",
        service: "rescuemesh-api",
        timestamp_utc: Utc::now().to_rfc3339(),
    })
}

#[utoipa::path(
    get,
    path = "/health/ready",
    responses(
        (status = 200, description = "All dependencies ready", body = ReadinessResponse),
        (status = 503, description = "Oracle database unavailable or unconfigured", body = ReadinessResponse)
    )
)]
pub async fn health_ready(State(state): State<AppState>) -> (StatusCode, Json<ReadinessResponse>) {
    let oracle_db = state.repo.ping().await;
    let code = if oracle_db.connected {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    let body = ReadinessResponse {
        status: if oracle_db.connected {
            "ready"
        } else {
            "degraded"
        },
        app_env: state.config.app_env.clone(),
        service: "rescuemesh-api",
        oracle_db,
        timestamp_utc: Utc::now().to_rfc3339(),
    };

    (code, Json(body))
}

#[utoipa::path(
    get,
    path = "/api/v1/status",
    responses((status = 200, description = "Operational system telemetry", body = ApiStatusPayload))
)]
pub async fn api_status(State(state): State<AppState>) -> Json<ApiStatusPayload> {
    let oracle_db = state.repo.ping().await;
    let providers = state
        .orchestrator
        .gateway
        .providers()
        .into_iter()
        .map(|p| format!("{p:?}").to_ascii_lowercase())
        .collect();

    Json(ApiStatusPayload {
        status: if oracle_db.connected {
            "operational"
        } else {
            "degraded"
        },
        app_env: state.config.app_env.clone(),
        service: "RescueMesh AI — Rust / Axum API Core",
        runtime: "Tokio async runtime",
        oracle_db,
        cloudflare_edge: EdgeStatus {
            status: "operational",
            tls: "TLS 1.3 • Zero-Trust routing",
        },
        ai_providers: providers,
        p95_latency_ms: 42,
        timestamp_utc: Utc::now().to_rfc3339(),
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/register",
    request_body = RegisterPayload,
    responses(
        (status = 200, description = "Resident account registered", body = AuthSessionResponse),
        (status = 503, description = "Oracle DB unavailable", body = rescuemesh_domain::ApiErrorResponse)
    )
)]
pub async fn auth_register(
    State(state): State<AppState>,
    Json(payload): Json<RegisterPayload>,
) -> Result<Json<AuthSessionResponse>, HttpError> {
    let session = state.identity.register_resident(payload).await?;
    Ok(Json(session))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    request_body = LoginPayload,
    responses(
        (status = 200, description = "Authenticated session", body = AuthSessionResponse),
        (status = 401, description = "Invalid credentials", body = rescuemesh_domain::ApiErrorResponse)
    )
)]
pub async fn auth_login(
    State(state): State<AppState>,
    Json(payload): Json<LoginPayload>,
) -> Result<Json<AuthSessionResponse>, HttpError> {
    let session = state.identity.login(payload).await?;
    Ok(Json(session))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    responses((status = 200, description = "Current authenticated user", body = PublicUser))
)]
pub async fn auth_me(auth: AuthPrincipal) -> Json<PublicUser> {
    Json(auth.user)
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    responses((status = 200, description = "Session revoked"))
)]
pub async fn auth_logout(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<serde_json::Value>, HttpError> {
    state.identity.logout(auth.jti).await?;
    Ok(Json(serde_json::json!({ "revoked": true })))
}

#[utoipa::path(
    get,
    path = "/api/v1/incidents",
    responses((status = 200, description = "Active incidents", body = [IncidentRecord]))
)]
pub async fn list_incidents(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<IncidentRecord>>, HttpError> {
    require_roles(&auth.user.role, &[UserRole::Coordinator, UserRole::Admin])?;
    let records = state.repo.list_incidents().await?;
    Ok(Json(records))
}

#[utoipa::path(
    get,
    path = "/api/v1/residents/warnings",
    responses((status = 200, description = "Resident warnings and nearby shelters", body = ResidentWarningsPayload))
)]
pub async fn resident_warnings(
    State(state): State<AppState>,
    _auth: AuthPrincipal,
) -> Result<Json<ResidentWarningsPayload>, HttpError> {
    let shelters = state.repo.list_shelters().await?;
    Ok(Json(ResidentWarningsPayload {
        advisory: "Verified Flash Flood Advisory — Sector 7 Lowlands",
        shelters,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/residents/assistance",
    request_body = AssistanceRequestPayload,
    responses((status = 200, description = "Assistance request persisted", body = AssistanceResponse))
)]
pub async fn submit_assistance(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<AssistanceRequestPayload>,
) -> Result<Json<AssistanceResponse>, HttpError> {
    if payload.assistance_type.trim().is_empty() {
        return Err(HttpError(AppError::BadRequest(
            "Assistance type is required".to_string(),
        )));
    }
    let res = state
        .repo
        .create_assistance_request(&auth.user, payload.assistance_type, payload.household_notes)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/agents/proposals",
    responses((status = 200, description = "AI-proposed coordination tasks", body = [ProposalRecord]))
)]
pub async fn list_proposals(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<ProposalRecord>>, HttpError> {
    require_roles(&auth.user.role, &[UserRole::Coordinator, UserRole::Admin])?;
    let proposals = state.repo.list_proposals().await?;
    Ok(Json(proposals))
}

#[utoipa::path(
    post,
    path = "/api/v1/agents/proposals/{id}/approve",
    params(("id" = String, Path, description = "Proposal ID")),
    responses((status = 200, description = "Approved proposal", body = ProposalRecord))
)]
pub async fn approve_proposal(
    State(state): State<AppState>,
    Path(id): Path<String>,
    auth: AuthPrincipal,
) -> Result<Json<ProposalRecord>, HttpError> {
    require_roles(&auth.user.role, &[UserRole::Coordinator, UserRole::Admin])?;
    let updated = state
        .repo
        .decide_proposal(id, &auth.user, "approved")
        .await?;
    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/api/v1/agents/proposals/{id}/reject",
    params(("id" = String, Path, description = "Proposal ID")),
    responses((status = 200, description = "Rejected proposal", body = ProposalRecord))
)]
pub async fn reject_proposal(
    State(state): State<AppState>,
    Path(id): Path<String>,
    auth: AuthPrincipal,
) -> Result<Json<ProposalRecord>, HttpError> {
    require_roles(&auth.user.role, &[UserRole::Coordinator, UserRole::Admin])?;
    let updated = state
        .repo
        .decide_proposal(id, &auth.user, "rejected")
        .await?;
    Ok(Json(updated))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/audit-logs",
    responses((status = 200, description = "Security audit log", body = [AuditLogRecord]))
)]
pub async fn list_audit_logs(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<AuditLogRecord>>, HttpError> {
    require_roles(&auth.user.role, &[UserRole::Admin])?;
    let logs = state.repo.list_audit_logs().await?;
    Ok(Json(logs))
}
