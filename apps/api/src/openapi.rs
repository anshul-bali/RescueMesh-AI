use crate::routes;
use rescuemesh_domain::{
    ApiErrorResponse, AssistanceRequestPayload, AssistanceResponse, AuditLogRecord, DatabaseHealth,
    IncidentRecord, LivenessResponse, OrganisationMemberView, ProposalRecord, PublicUser,
    ReadinessResponse, ResidentSensitiveData, SessionSummary, ShelterRecord, UserProfileResponse,
    UserRole,
};
use rescuemesh_identity::{
    AddOrgMemberPayload, AuthSessionResponse, EmailChangeRequestPayload, LoginPayload,
    MfaActivateResponse, MfaEnrollResponse, MfaVerifyPayload, PasskeyLoginFinishPayload,
    PasskeyRegisterFinishPayload, PasswordResetConfirmPayload, PasswordResetRequestPayload,
    ProfileUpdatePayload, RegisterPayload, RegisterResponse, VerifyTokenPayload,
};
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "RescueMesh AI API",
        version = "1.0.0",
        description = "Disaster intelligence, early-warning, identity, encryption, and emergency coordination REST API."
    ),
    paths(
        routes::health_live,
        routes::health_ready,
        routes::api_status,
        routes::auth_register,
        routes::auth_verify_email,
        routes::auth_login,
        routes::auth_logout,
        routes::auth_me,
        routes::auth_sessions,
        routes::auth_revoke_session,
        routes::auth_revoke_all_sessions,
        routes::auth_password_reset_request,
        routes::auth_password_reset_confirm,
        routes::auth_email_change_request,
        routes::auth_email_change_confirm,
        routes::auth_mfa_enroll,
        routes::auth_mfa_verify,
        routes::auth_mfa_disable,
        routes::auth_passkey_register_start,
        routes::auth_passkey_register_finish,
        routes::auth_passkey_login_finish,
        routes::identity_get_profile,
        routes::identity_update_profile,
        routes::list_org_members,
        routes::add_org_member,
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
        ResidentSensitiveData,
        UserProfileResponse,
        SessionSummary,
        OrganisationMemberView,
        UserRole,
        RegisterPayload,
        RegisterResponse,
        VerifyTokenPayload,
        LoginPayload,
        AuthSessionResponse,
        PasswordResetRequestPayload,
        PasswordResetConfirmPayload,
        EmailChangeRequestPayload,
        ProfileUpdatePayload,
        MfaEnrollResponse,
        MfaVerifyPayload,
        MfaActivateResponse,
        PasskeyRegisterFinishPayload,
        PasskeyLoginFinishPayload,
        AddOrgMemberPayload,
        IncidentRecord,
        ShelterRecord,
        ProposalRecord,
        AuditLogRecord,
        AssistanceRequestPayload,
        AssistanceResponse
    ))
)]
pub struct ApiDoc;
