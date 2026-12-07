//! Test-only in-memory repository implementing `RescueMeshRepository`.
//! Strictly gated behind `#[cfg(any(test, feature = "test-utils"))]` — never compiled into production binaries.

use crate::{
    ActiveSessionRecord, CreateSessionParams, CreateUserParams, RescueMeshRepository,
    StoredMfaCredential, StoredUser,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rescuemesh_domain::{
    AppError, AssistanceResponse, AuditLogRecord, DatabaseHealth, IncidentRecord,
    OrganisationMemberView, ProposalRecord, PublicUser, SessionSummary, ShelterRecord, UserRole,
};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Clone)]
struct TokenState {
    user_id: String,
    purpose: String,
    target_value: Option<String>,
    expires_at: DateTime<Utc>,
    consumed: bool,
}

#[derive(Clone)]
struct SessionState {
    id: String,
    user_id: String,
    organisation_id: Option<String>,
    csrf_secret: String,
    ip_prefix: Option<String>,
    user_agent: Option<String>,
    expires_at: DateTime<Utc>,
    revoked: bool,
    created_at: DateTime<Utc>,
}

#[derive(Default)]
struct State {
    users: HashMap<String, StoredUser>,
    sessions: HashMap<String, SessionState>,
    tokens: HashMap<String, TokenState>,
    mfa: Vec<StoredMfaCredential>,
    recovery_codes: HashMap<String, Vec<(String, bool)>>,
    org_members: Vec<(String, String, UserRole)>,
    audit_logs: Vec<(String, AuditLogRecord)>,
}

#[derive(Clone, Default)]
pub struct InMemoryTestRepository {
    state: Arc<Mutex<State>>,
}

#[async_trait]
impl RescueMeshRepository for InMemoryTestRepository {
    async fn ping(&self) -> DatabaseHealth {
        DatabaseHealth {
            connected: true,
            driver: "in-memory-test",
            status: "test-ready".to_string(),
            detail: "In-memory test repository".to_string(),
        }
    }

    async fn register_user(&self, params: CreateUserParams) -> Result<PublicUser, AppError> {
        let mut st = self.state.lock().await;
        if st.users.values().any(|u| u.email == params.email) {
            return Err(AppError::Conflict(
                "An account with this email already exists".to_string(),
            ));
        }

        let user = StoredUser {
            id: params.id.clone(),
            email: params.email.clone(),
            full_name: params.full_name.clone(),
            password_hash: params.password_hash,
            primary_role: params.role.clone(),
            email_verified: false,
            mfa_enabled: false,
            is_active: true,
            organisation_id: Some(params.organisation_id.clone()),
            encrypted_profile_pii: params.encrypted_profile_pii,
            encrypted_medical_info: params.encrypted_medical_info,
            encrypted_location_pii: params.encrypted_location_pii,
            encryption_key_version: params.encryption_key_version,
        };
        st.users.insert(params.id.clone(), user);
        st.org_members.push((
            params.organisation_id.clone(),
            params.id.clone(),
            params.role.clone(),
        ));
        st.tokens.insert(
            params.verification_token_hash.clone(),
            TokenState {
                user_id: params.id.clone(),
                purpose: "email_verify".to_string(),
                target_value: Some(params.email.clone()),
                expires_at: params.verification_expires_at,
                consumed: false,
            },
        );

        Ok(PublicUser {
            id: params.id,
            email: params.email,
            full_name: params.full_name,
            role: params.role,
            email_verified: false,
            mfa_enabled: false,
            organisation_id: Some(params.organisation_id),
        })
    }

    async fn find_user_by_email(&self, email: &str) -> Result<Option<StoredUser>, AppError> {
        let st = self.state.lock().await;
        Ok(st.users.values().find(|u| u.email == email).cloned())
    }

    async fn find_user_by_id(&self, user_id: &str) -> Result<Option<StoredUser>, AppError> {
        let st = self.state.lock().await;
        Ok(st.users.get(user_id).cloned())
    }

    async fn create_session(&self, params: CreateSessionParams) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        st.sessions.insert(
            params.token_hash,
            SessionState {
                id: params.session_id,
                user_id: params.user_id,
                organisation_id: params.organisation_id,
                csrf_secret: params.csrf_secret,
                ip_prefix: params.ip_prefix,
                user_agent: params.user_agent,
                expires_at: params.expires_at,
                revoked: false,
                created_at: Utc::now(),
            },
        );
        Ok(())
    }

    async fn find_active_session_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<ActiveSessionRecord>, AppError> {
        let st = self.state.lock().await;
        let Some(sess) = st.sessions.get(token_hash) else {
            return Ok(None);
        };
        if sess.revoked || sess.expires_at <= Utc::now() {
            return Ok(None);
        }
        let Some(user) = st.users.get(&sess.user_id) else {
            return Ok(None);
        };
        if !user.is_active {
            return Ok(None);
        }
        Ok(Some(ActiveSessionRecord {
            session_id: sess.id.clone(),
            csrf_secret: sess.csrf_secret.clone(),
            expires_at: sess.expires_at,
            user: PublicUser {
                id: user.id.clone(),
                email: user.email.clone(),
                full_name: user.full_name.clone(),
                role: user.primary_role.clone(),
                email_verified: user.email_verified,
                mfa_enabled: user.mfa_enabled,
                organisation_id: sess.organisation_id.clone(),
            },
        }))
    }

    async fn list_user_sessions(
        &self,
        user_id: &str,
        current_session_id: &str,
    ) -> Result<Vec<SessionSummary>, AppError> {
        let st = self.state.lock().await;
        let now = Utc::now();
        Ok(st
            .sessions
            .values()
            .filter(|s| s.user_id == user_id && !s.revoked && s.expires_at > now)
            .map(|s| SessionSummary {
                id: s.id.clone(),
                organisation_id: s.organisation_id.clone(),
                ip_prefix: s.ip_prefix.clone(),
                user_agent: s.user_agent.clone(),
                created_at: s.created_at.to_rfc3339(),
                expires_at: s.expires_at.to_rfc3339(),
                current: s.id == current_session_id,
            })
            .collect())
    }

    async fn revoke_session(&self, user_id: &str, session_id: &str) -> Result<bool, AppError> {
        let mut st = self.state.lock().await;
        for sess in st.sessions.values_mut() {
            if sess.id == session_id && sess.user_id == user_id && !sess.revoked {
                sess.revoked = true;
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn revoke_all_user_sessions(&self, user_id: &str) -> Result<u64, AppError> {
        let mut st = self.state.lock().await;
        let mut count = 0_u64;
        for sess in st.sessions.values_mut() {
            if sess.user_id == user_id && !sess.revoked {
                sess.revoked = true;
                count += 1;
            }
        }
        Ok(count)
    }

    async fn create_auth_token(
        &self,
        user_id: &str,
        purpose: &str,
        token_hash: &str,
        target_value: Option<&str>,
        expires_at: DateTime<Utc>,
    ) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        st.tokens.insert(
            token_hash.to_string(),
            TokenState {
                user_id: user_id.to_string(),
                purpose: purpose.to_string(),
                target_value: target_value.map(ToString::to_string),
                expires_at,
                consumed: false,
            },
        );
        Ok(())
    }

    async fn consume_email_verification(&self, token_hash: &str) -> Result<String, AppError> {
        let mut st = self.state.lock().await;
        let now = Utc::now();
        let uid = {
            let tok = st.tokens.get_mut(token_hash).ok_or_else(|| {
                AppError::BadRequest("Invalid or expired verification token".to_string())
            })?;
            if tok.purpose != "email_verify" || tok.consumed || tok.expires_at <= now {
                return Err(AppError::BadRequest(
                    "Invalid or expired verification token".to_string(),
                ));
            }
            tok.consumed = true;
            tok.user_id.clone()
        };
        if let Some(user) = st.users.get_mut(&uid) {
            user.email_verified = true;
        }
        Ok(uid)
    }

    async fn consume_password_reset(
        &self,
        token_hash: &str,
        new_password_hash: &str,
    ) -> Result<String, AppError> {
        let mut st = self.state.lock().await;
        let now = Utc::now();
        let uid = {
            let tok = st.tokens.get_mut(token_hash).ok_or_else(|| {
                AppError::BadRequest("Invalid or expired password reset token".to_string())
            })?;
            if tok.purpose != "password_reset" || tok.consumed || tok.expires_at <= now {
                return Err(AppError::BadRequest(
                    "Invalid or expired password reset token".to_string(),
                ));
            }
            tok.consumed = true;
            tok.user_id.clone()
        };
        if let Some(user) = st.users.get_mut(&uid) {
            user.password_hash = new_password_hash.to_string();
        }
        for sess in st.sessions.values_mut() {
            if sess.user_id == uid {
                sess.revoked = true;
            }
        }
        Ok(uid)
    }

    async fn consume_email_change(&self, token_hash: &str) -> Result<String, AppError> {
        let mut st = self.state.lock().await;
        let now = Utc::now();
        let (uid, target) = {
            let tok = st.tokens.get_mut(token_hash).ok_or_else(|| {
                AppError::BadRequest("Invalid or expired email change token".to_string())
            })?;
            if tok.purpose != "email_change" || tok.consumed || tok.expires_at <= now {
                return Err(AppError::BadRequest(
                    "Invalid or expired email change token".to_string(),
                ));
            }
            let target = tok
                .target_value
                .clone()
                .ok_or_else(|| AppError::BadRequest("Missing target email".to_string()))?;
            tok.consumed = true;
            (tok.user_id.clone(), target)
        };
        if let Some(user) = st.users.get_mut(&uid) {
            user.email = target.clone();
            user.email_verified = true;
        }
        Ok(target)
    }

    async fn update_encrypted_profile(
        &self,
        user_id: &str,
        full_name: Option<String>,
        encrypted_profile_pii: Option<String>,
        encrypted_medical_info: Option<String>,
        encrypted_location_pii: Option<String>,
        encryption_key_version: String,
    ) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        let user = st
            .users
            .get_mut(user_id)
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;
        if let Some(name) = full_name {
            user.full_name = name;
        }
        if encrypted_profile_pii.is_some() {
            user.encrypted_profile_pii = encrypted_profile_pii;
        }
        if encrypted_medical_info.is_some() {
            user.encrypted_medical_info = encrypted_medical_info;
        }
        if encrypted_location_pii.is_some() {
            user.encrypted_location_pii = encrypted_location_pii;
        }
        user.encryption_key_version = encryption_key_version;
        Ok(())
    }

    async fn upsert_totp_pending(
        &self,
        user_id: &str,
        encrypted_secret: &str,
    ) -> Result<String, AppError> {
        let mut st = self.state.lock().await;
        st.mfa
            .retain(|m| !(m.user_id == user_id && m.credential_type == "totp" && !m.verified));
        let id = Uuid::new_v4().to_string();
        st.mfa.push(StoredMfaCredential {
            id: id.clone(),
            user_id: user_id.to_string(),
            credential_type: "totp".to_string(),
            encrypted_secret: encrypted_secret.to_string(),
            webauthn_cred_id: None,
            sign_count: 0,
            verified: false,
        });
        Ok(id)
    }

    async fn activate_totp_and_save_recovery(
        &self,
        user_id: &str,
        recovery_code_hashes: Vec<String>,
    ) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        for m in &mut st.mfa {
            if m.user_id == user_id && m.credential_type == "totp" {
                m.verified = true;
            }
        }
        if let Some(user) = st.users.get_mut(user_id) {
            user.mfa_enabled = true;
        }
        st.recovery_codes.insert(
            user_id.to_string(),
            recovery_code_hashes
                .into_iter()
                .map(|h| (h, false))
                .collect(),
        );
        Ok(())
    }

    async fn get_verified_totp(
        &self,
        user_id: &str,
    ) -> Result<Option<StoredMfaCredential>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .mfa
            .iter()
            .rev()
            .find(|m| m.user_id == user_id && m.credential_type == "totp")
            .cloned())
    }

    async fn consume_recovery_code(
        &self,
        user_id: &str,
        code_hash: &str,
    ) -> Result<bool, AppError> {
        let mut st = self.state.lock().await;
        if let Some(list) = st.recovery_codes.get_mut(user_id) {
            for (h, used) in list {
                if h == code_hash && !*used {
                    *used = true;
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    async fn disable_mfa(&self, user_id: &str) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        st.mfa.retain(|m| m.user_id != user_id);
        st.recovery_codes.remove(user_id);
        if let Some(user) = st.users.get_mut(user_id) {
            user.mfa_enabled = false;
        }
        Ok(())
    }

    async fn register_passkey(
        &self,
        user_id: &str,
        _label: &str,
        cred_id: &str,
        encrypted_public_key: &str,
    ) -> Result<String, AppError> {
        let mut st = self.state.lock().await;
        let id = Uuid::new_v4().to_string();
        st.mfa.push(StoredMfaCredential {
            id: id.clone(),
            user_id: user_id.to_string(),
            credential_type: "webauthn".to_string(),
            encrypted_secret: encrypted_public_key.to_string(),
            webauthn_cred_id: Some(cred_id.to_string()),
            sign_count: 0,
            verified: true,
        });
        Ok(id)
    }

    async fn find_passkey(&self, cred_id: &str) -> Result<Option<StoredMfaCredential>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .mfa
            .iter()
            .find(|m| {
                m.credential_type == "webauthn" && m.webauthn_cred_id.as_deref() == Some(cred_id)
            })
            .cloned())
    }

    async fn add_org_member(
        &self,
        org_id: &str,
        user_id: &str,
        role: UserRole,
    ) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        st.org_members
            .retain(|(o, u, _)| !(o == org_id && u == user_id));
        st.org_members
            .push((org_id.to_string(), user_id.to_string(), role));
        Ok(())
    }

    async fn list_org_members(
        &self,
        org_id: &str,
    ) -> Result<Vec<OrganisationMemberView>, AppError> {
        let st = self.state.lock().await;
        let mut out = Vec::new();
        for (o, uid, role) in &st.org_members {
            if o == org_id {
                if let Some(u) = st.users.get(uid) {
                    out.push(OrganisationMemberView {
                        user_id: u.id.clone(),
                        email: u.email.clone(),
                        full_name: u.full_name.clone(),
                        org_role: role.clone(),
                    });
                }
            }
        }
        Ok(out)
    }

    async fn record_auth_event(
        &self,
        _user_id: Option<&str>,
        org_id: Option<&str>,
        event_type: &str,
        outcome: &str,
        _ip_prefix: Option<&str>,
        detail: &str,
    ) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        let org = org_id.unwrap_or("org-lower-basin").to_string();
        st.audit_logs.push((
            org,
            AuditLogRecord {
                id: Uuid::new_v4().to_string(),
                actor_id: "auth-service".to_string(),
                actor_role: "system".to_string(),
                action_text: format!("{event_type}: {detail}"),
                outcome: outcome.to_string(),
                created_at: Utc::now().to_rfc3339(),
            },
        ));
        Ok(())
    }

    async fn list_incidents(&self, _org_id: &str) -> Result<Vec<IncidentRecord>, AppError> {
        Ok(Vec::new())
    }

    async fn list_shelters(&self, _org_id: &str) -> Result<Vec<ShelterRecord>, AppError> {
        Ok(Vec::new())
    }

    async fn create_assistance_request(
        &self,
        _actor: &PublicUser,
        _org_id: &str,
        _assistance_type: String,
        _encrypted_details: String,
    ) -> Result<AssistanceResponse, AppError> {
        Ok(AssistanceResponse {
            request_id: format!("REQ-{}", Uuid::new_v4().to_string()[..6].to_uppercase()),
            status: "queued".to_string(),
            message: "Test assistance request recorded".to_string(),
            persisted_to_oracle: false,
        })
    }

    async fn list_proposals(&self, _org_id: &str) -> Result<Vec<ProposalRecord>, AppError> {
        Ok(Vec::new())
    }

    async fn decide_proposal(
        &self,
        _org_id: &str,
        task_id: String,
        _actor: &PublicUser,
        decision: &'static str,
    ) -> Result<ProposalRecord, AppError> {
        Ok(ProposalRecord {
            id: task_id,
            title: "Test Task".to_string(),
            agent: "Coordination Agent".to_string(),
            confidence_pct: 90,
            urgency: "Urgent".to_string(),
            description: "Test".to_string(),
            action_label: "Approve Dispatch".to_string(),
            status: decision.to_string(),
        })
    }

    async fn list_audit_logs(&self, org_id: &str) -> Result<Vec<AuditLogRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .audit_logs
            .iter()
            .filter(|(o, _)| o == org_id)
            .map(|(_, l)| l.clone())
            .collect())
    }
}
