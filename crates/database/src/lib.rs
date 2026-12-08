pub mod demo_repo;
mod mem_store;
mod ops_oracle;
pub mod oracle_repo;

#[cfg(any(test, feature = "test-utils"))]
pub mod test_repo;

pub use demo_repo::DemoSandboxRepository;
pub use oracle_repo::{OracleConfig, OracleRepository};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rescuemesh_domain::{
    AdminUpdateUserPayload, AgentEventRecord, AgentJobRecord, AgentRunSummary, AiProviderLogRecord,
    AppError, AssistanceRequestSummary, AssistanceResponse, AuditLogRecord, AuthEventRecord,
    CreateAlertPayload, CreateDisasterEventPayload, CreateResourcePayload,
    CreateResponseTeamPayload, CreateRiskZonePayload, CreateShelterPayload, DatabaseHealth,
    DisasterEventDetail, EmergencyAlertRecord, EmergencyResourceRecord, IncidentRecord,
    IngestionProviderStatus, IotSensorIngestPayload, NormalizedEvidenceRecord, NotificationRecord,
    OrganisationMemberView, OutboxEventRecord, PreparednessPlanRecord, ProposalRecord, PublicUser,
    ResponseTeamRecord, RiskZoneRecord, SensorReadingRecord, SessionSummary, ShelterRecord,
    UpdateShelterPayload, UpsertPreparednessPlanPayload, UserRole, VerificationOutcome,
    VerificationRecordView, WeatherObservationRecord,
};

#[derive(Clone, Debug)]
pub struct StoredUser {
    pub id: String,
    pub email: String,
    pub full_name: String,
    pub password_hash: String,
    pub primary_role: UserRole,
    pub email_verified: bool,
    pub mfa_enabled: bool,
    pub is_active: bool,
    pub organisation_id: Option<String>,
    pub encrypted_profile_pii: Option<String>,
    pub encrypted_medical_info: Option<String>,
    pub encrypted_location_pii: Option<String>,
    pub encryption_key_version: String,
}

#[derive(Clone, Debug)]
pub struct ActiveSessionRecord {
    pub session_id: String,
    pub user: PublicUser,
    pub csrf_secret: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct AuthTokenRecord {
    pub id: String,
    pub user_id: String,
    pub purpose: String,
    pub target_value: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub consumed_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug)]
pub struct StoredMfaCredential {
    pub id: String,
    pub user_id: String,
    pub credential_type: String,
    pub encrypted_secret: String,
    pub webauthn_cred_id: Option<String>,
    pub sign_count: u64,
    pub verified: bool,
}

#[derive(Clone, Debug)]
pub struct CreateUserParams {
    pub id: String,
    pub email: String,
    pub password_hash: String,
    pub full_name: String,
    pub role: UserRole,
    pub organisation_id: String,
    pub encrypted_profile_pii: Option<String>,
    pub encrypted_medical_info: Option<String>,
    pub encrypted_location_pii: Option<String>,
    pub encryption_key_version: String,
    pub verification_token_hash: String,
    pub verification_expires_at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct CreateSessionParams {
    pub session_id: String,
    pub user_id: String,
    pub organisation_id: Option<String>,
    pub token_hash: String,
    pub csrf_secret: String,
    pub user_agent: Option<String>,
    pub ip_prefix: Option<String>,
    pub expires_at: DateTime<Utc>,
}

#[async_trait]
pub trait RescueMeshRepository: Send + Sync {
    async fn ping(&self) -> DatabaseHealth;
    async fn register_user(&self, params: CreateUserParams) -> Result<PublicUser, AppError>;
    async fn find_user_by_email(&self, email: &str) -> Result<Option<StoredUser>, AppError>;
    async fn find_user_by_id(&self, user_id: &str) -> Result<Option<StoredUser>, AppError>;
    async fn create_session(&self, params: CreateSessionParams) -> Result<(), AppError>;
    async fn find_active_session_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<ActiveSessionRecord>, AppError>;
    async fn list_user_sessions(
        &self,
        user_id: &str,
        current_session_id: &str,
    ) -> Result<Vec<SessionSummary>, AppError>;
    async fn revoke_session(&self, user_id: &str, session_id: &str) -> Result<bool, AppError>;
    async fn revoke_all_user_sessions(&self, user_id: &str) -> Result<u64, AppError>;

    async fn create_auth_token(
        &self,
        user_id: &str,
        purpose: &str,
        token_hash: &str,
        target_value: Option<&str>,
        expires_at: DateTime<Utc>,
    ) -> Result<(), AppError>;
    async fn consume_email_verification(&self, token_hash: &str) -> Result<String, AppError>;
    async fn consume_password_reset(
        &self,
        token_hash: &str,
        new_password_hash: &str,
    ) -> Result<String, AppError>;
    async fn consume_email_change(&self, token_hash: &str) -> Result<String, AppError>;

    async fn update_encrypted_profile(
        &self,
        user_id: &str,
        full_name: Option<String>,
        encrypted_profile_pii: Option<String>,
        encrypted_medical_info: Option<String>,
        encrypted_location_pii: Option<String>,
        encryption_key_version: String,
    ) -> Result<(), AppError>;

    async fn upsert_totp_pending(
        &self,
        user_id: &str,
        encrypted_secret: &str,
    ) -> Result<String, AppError>;
    async fn activate_totp_and_save_recovery(
        &self,
        user_id: &str,
        recovery_code_hashes: Vec<String>,
    ) -> Result<(), AppError>;
    async fn get_verified_totp(
        &self,
        user_id: &str,
    ) -> Result<Option<StoredMfaCredential>, AppError>;
    async fn consume_recovery_code(&self, user_id: &str, code_hash: &str)
        -> Result<bool, AppError>;
    async fn disable_mfa(&self, user_id: &str) -> Result<(), AppError>;

    async fn register_passkey(
        &self,
        user_id: &str,
        label: &str,
        cred_id: &str,
        encrypted_public_key: &str,
    ) -> Result<String, AppError>;
    async fn find_passkey(&self, cred_id: &str) -> Result<Option<StoredMfaCredential>, AppError>;

    async fn add_org_member(
        &self,
        org_id: &str,
        user_id: &str,
        role: UserRole,
    ) -> Result<(), AppError>;
    async fn list_org_members(&self, org_id: &str)
        -> Result<Vec<OrganisationMemberView>, AppError>;

    async fn record_auth_event(
        &self,
        user_id: Option<&str>,
        org_id: Option<&str>,
        event_type: &str,
        outcome: &str,
        ip_prefix: Option<&str>,
        detail: &str,
    ) -> Result<(), AppError>;

    async fn list_incidents(&self, org_id: &str) -> Result<Vec<IncidentRecord>, AppError>;
    async fn list_shelters(&self, org_id: &str) -> Result<Vec<ShelterRecord>, AppError>;
    async fn create_assistance_request(
        &self,
        actor: &PublicUser,
        org_id: &str,
        assistance_type: String,
        encrypted_details: String,
    ) -> Result<AssistanceResponse, AppError>;
    async fn list_proposals(&self, org_id: &str) -> Result<Vec<ProposalRecord>, AppError>;
    async fn decide_proposal(
        &self,
        org_id: &str,
        task_id: String,
        actor: &PublicUser,
        decision: &'static str,
    ) -> Result<ProposalRecord, AppError>;
    async fn list_audit_logs(&self, org_id: &str) -> Result<Vec<AuditLogRecord>, AppError>;

    // Part A: Disaster Intelligence & Sensor Ingestion
    async fn list_evidence_sources(
        &self,
        org_id: &str,
    ) -> Result<Vec<IngestionProviderStatus>, AppError>;
    async fn upsert_evidence_records(
        &self,
        records: &[NormalizedEvidenceRecord],
    ) -> Result<(), AppError>;
    async fn list_evidence_records(
        &self,
        org_id: &str,
        limit: usize,
    ) -> Result<Vec<NormalizedEvidenceRecord>, AppError>;
    async fn insert_sensor_reading(
        &self,
        org_id: &str,
        payload: &IotSensorIngestPayload,
    ) -> Result<SensorReadingRecord, AppError>;
    async fn list_weather_observations(
        &self,
        org_id: &str,
        limit: usize,
    ) -> Result<Vec<WeatherObservationRecord>, AppError>;

    // Part B & C: Orchestration Runs, Durable Job Queue & Outbox
    async fn enqueue_agent_run_and_job(
        &self,
        org_id: &str,
        disaster_event_id: Option<&str>,
        idempotency_key: &str,
        job_type: &str,
        payload_json: &serde_json::Value,
        timeout_secs: i64,
    ) -> Result<(AgentRunSummary, AgentJobRecord, bool), AppError>;
    async fn claim_next_agent_job(
        &self,
        worker_id: &str,
    ) -> Result<Option<AgentJobRecord>, AppError>;
    async fn update_agent_run_state(
        &self,
        run_id: &str,
        status: &str,
        current_stage: &str,
        latency_ms: i64,
        error_summary: Option<&str>,
        completed: bool,
    ) -> Result<(), AppError>;
    async fn complete_or_retry_agent_job(
        &self,
        job_id: &str,
        new_status: &str,
        next_run_at: DateTime<Utc>,
        dead_letter_reason: Option<&str>,
    ) -> Result<(), AppError>;
    async fn cancel_agent_run(
        &self,
        org_id: &str,
        run_id: &str,
        cancelled_by: &str,
    ) -> Result<AgentRunSummary, AppError>;
    async fn record_agent_event(
        &self,
        run_id: &str,
        agent_name: &str,
        step_order: i32,
        status: &str,
        output_summary: &serde_json::Value,
        confidence_pct: f64,
    ) -> Result<(), AppError>;
    #[allow(clippy::too_many_arguments)]
    async fn record_ai_provider_log(
        &self,
        run_id: &str,
        provider: &str,
        model_name: &str,
        latency_ms: i64,
        retry_count: i32,
        prompt_tokens: i32,
        completion_tokens: i32,
        status: &str,
        error_message: Option<&str>,
    ) -> Result<(), AppError>;
    async fn record_agent_artifact(
        &self,
        run_id: &str,
        artifact_type: &str,
        payload_json: &serde_json::Value,
    ) -> Result<(), AppError>;
    async fn list_agent_runs(&self, org_id: &str) -> Result<Vec<AgentRunSummary>, AppError>;
    async fn get_agent_run_detail(
        &self,
        org_id: &str,
        run_id: &str,
    ) -> Result<
        (
            AgentRunSummary,
            Vec<AgentEventRecord>,
            Vec<AiProviderLogRecord>,
        ),
        AppError,
    >;
    async fn create_proposed_task(
        &self,
        org_id: &str,
        disaster_event_id: Option<&str>,
        team_id: Option<&str>,
        title: &str,
        description: &str,
        priority: &str,
    ) -> Result<ProposalRecord, AppError>;
    async fn enqueue_outbox_event(
        &self,
        org_id: Option<&str>,
        topic: &str,
        payload: &serde_json::Value,
    ) -> Result<OutboxEventRecord, AppError>;
    async fn claim_and_dispatch_outbox(&self) -> Result<Vec<OutboxEventRecord>, AppError>;

    // Part E: Emergency Operations
    async fn list_disaster_events(
        &self,
        org_id: &str,
    ) -> Result<Vec<DisasterEventDetail>, AppError>;
    async fn create_disaster_event(
        &self,
        org_id: &str,
        payload: &CreateDisasterEventPayload,
    ) -> Result<DisasterEventDetail, AppError>;
    async fn list_risk_zones(&self, org_id: &str) -> Result<Vec<RiskZoneRecord>, AppError>;
    async fn create_risk_zone(
        &self,
        org_id: &str,
        payload: &CreateRiskZonePayload,
    ) -> Result<RiskZoneRecord, AppError>;
    async fn list_alerts(&self, org_id: &str) -> Result<Vec<EmergencyAlertRecord>, AppError>;
    async fn create_alert(
        &self,
        org_id: &str,
        issued_by: &str,
        payload: &CreateAlertPayload,
    ) -> Result<EmergencyAlertRecord, AppError>;
    async fn list_assistance_requests(
        &self,
        org_id: &str,
    ) -> Result<Vec<AssistanceRequestSummary>, AppError>;
    async fn get_preparedness_plan(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<PreparednessPlanRecord>, AppError>;
    async fn upsert_preparedness_plan(
        &self,
        org_id: &str,
        user_id: &str,
        payload: &UpsertPreparednessPlanPayload,
    ) -> Result<PreparednessPlanRecord, AppError>;
    async fn create_shelter(
        &self,
        org_id: &str,
        payload: &CreateShelterPayload,
    ) -> Result<ShelterRecord, AppError>;
    async fn update_shelter(
        &self,
        org_id: &str,
        code: &str,
        payload: &UpdateShelterPayload,
    ) -> Result<ShelterRecord, AppError>;
    async fn list_resources(&self, org_id: &str) -> Result<Vec<EmergencyResourceRecord>, AppError>;
    async fn create_resource(
        &self,
        org_id: &str,
        payload: &CreateResourcePayload,
    ) -> Result<EmergencyResourceRecord, AppError>;
    async fn list_teams(&self, org_id: &str) -> Result<Vec<ResponseTeamRecord>, AppError>;
    async fn create_team(
        &self,
        org_id: &str,
        payload: &CreateResponseTeamPayload,
    ) -> Result<ResponseTeamRecord, AppError>;
    async fn list_verifications(
        &self,
        org_id: &str,
    ) -> Result<Vec<VerificationRecordView>, AppError>;
    #[allow(clippy::too_many_arguments)]
    async fn record_verification(
        &self,
        org_id: &str,
        task_id: Option<&str>,
        verifier_type: &str,
        outcome: VerificationOutcome,
        confidence_pct: f64,
        notes: &str,
        follow_ups: &[String],
    ) -> Result<VerificationRecordView, AppError>;
    async fn has_task_approval(&self, org_id: &str, task_id: &str) -> Result<bool, AppError>;
    async fn list_notifications(
        &self,
        org_id: &str,
        user_id: Option<&str>,
    ) -> Result<Vec<NotificationRecord>, AppError>;
    async fn create_notification(
        &self,
        org_id: &str,
        user_id: Option<&str>,
        channel: &str,
        severity: &str,
        summary: &str,
    ) -> Result<NotificationRecord, AppError>;
    async fn list_user_assistance_requests(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Vec<AssistanceRequestSummary>, AppError>;
    async fn list_auth_events(&self, org_id: &str) -> Result<Vec<AuthEventRecord>, AppError>;
    async fn admin_update_user(
        &self,
        org_id: &str,
        target_user_id: &str,
        actor: &PublicUser,
        payload: &AdminUpdateUserPayload,
    ) -> Result<OrganisationMemberView, AppError>;

    async fn ensure_organisation(
        &self,
        org_id: &str,
        slug: &str,
        name: &str,
        org_type: &str,
    ) -> Result<(), AppError>;
    async fn purge_organisation(&self, org_id: &str) -> Result<(), AppError>;
    #[allow(clippy::too_many_arguments)]
    async fn insert_weather_observation(
        &self,
        org_id: &str,
        station_code: &str,
        sector: &str,
        rainfall_mm_hr: f64,
        temperature_c: f64,
        wind_kmh: f64,
        wind_direction: &str,
    ) -> Result<WeatherObservationRecord, AppError>;
    async fn complete_proposed_task(
        &self,
        org_id: &str,
        task_id: &str,
        actor: &PublicUser,
        completion_note: &str,
    ) -> Result<ProposalRecord, AppError>;
}
