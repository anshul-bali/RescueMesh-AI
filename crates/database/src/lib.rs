pub mod oracle_repo;

#[cfg(any(test, feature = "test-utils"))]
pub mod test_repo;

pub use oracle_repo::{OracleConfig, OracleRepository};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rescuemesh_domain::{
    AppError, AssistanceResponse, AuditLogRecord, DatabaseHealth, IncidentRecord,
    OrganisationMemberView, ProposalRecord, PublicUser, SessionSummary, ShelterRecord, UserRole,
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
}
