use crate::routes;
use rescuemesh_domain::{
    ApiErrorResponse, AssistanceRequestPayload, AssistanceResponse, AuditLogRecord, DatabaseHealth,
    IncidentRecord, LivenessResponse, ProposalRecord, PublicUser, ReadinessResponse, ShelterRecord,
    UserRole,
};
use rescuemesh_identity::{AuthSessionResponse, LoginPayload, RegisterPayload};
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "RescueMesh AI API",
        version = "1.0.0",
        description = "Disaster intelligence, early-warning, resident preparedness and emergency coordination REST API."
    ),
    paths(
        routes::health_live,
        routes::health_ready,
        routes::api_status,
        routes::auth_register,
        routes::auth_login,
        routes::auth_me,
        routes::auth_logout,
        routes::list_incidents,
        routes::resident_warnings,
        routes::submit_assistance,
        routes::list_proposals,
        routes::approve_proposal,
        routes::reject_proposal,
        routes::list_audit_logs
    ),
    components(schemas(
        ApiErrorResponse,
        LivenessResponse,
        ReadinessResponse,
        DatabaseHealth,
        PublicUser,
        UserRole,
        RegisterPayload,
        LoginPayload,
        AuthSessionResponse,
        IncidentRecord,
        ShelterRecord,
        ProposalRecord,
        AuditLogRecord,
        AssistanceRequestPayload,
        AssistanceResponse
    ))
)]
pub struct ApiDoc;
