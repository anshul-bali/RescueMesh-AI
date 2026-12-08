//! Internal in-memory repository backend shared between unit tests (`InMemoryTestRepository`)
//! and isolated non-Oracle demo sandboxes (`DemoSandboxRepository` when `DEMO_ORACLE_*` is unset).

use crate::{
    ActiveSessionRecord, CreateSessionParams, CreateUserParams, RescueMeshRepository,
    StoredMfaCredential, StoredUser,
};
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
    auth_events: Vec<(String, AuthEventRecord)>,
    weather: Vec<WeatherObservationRecord>,
    evidence: Vec<NormalizedEvidenceRecord>,
    sensors: Vec<SensorReadingRecord>,
    runs: Vec<AgentRunSummary>,
    jobs: Vec<AgentJobRecord>,
    agent_events: Vec<AgentEventRecord>,
    ai_logs: Vec<AiProviderLogRecord>,
    outbox: Vec<OutboxEventRecord>,
    events: Vec<DisasterEventDetail>,
    risk_zones: Vec<RiskZoneRecord>,
    alerts: Vec<EmergencyAlertRecord>,
    assistance: Vec<AssistanceRequestSummary>,
    plans: HashMap<(String, String), PreparednessPlanRecord>,
    shelters: Vec<(String, ShelterRecord)>,
    resources: Vec<EmergencyResourceRecord>,
    teams: Vec<ResponseTeamRecord>,
    proposals: Vec<(String, ProposalRecord)>,
    approvals: Vec<(String, String)>,
    verifications: Vec<VerificationRecordView>,
    notifications: Vec<NotificationRecord>,
}

#[derive(Clone, Default)]
pub struct MemoryStore {
    state: Arc<Mutex<State>>,
}

#[async_trait]
impl RescueMeshRepository for MemoryStore {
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
        let is_demo_org = params.organisation_id.starts_with("demo-");
        if st.users.values().any(|u| {
            u.email == params.email
                && (!is_demo_org || u.organisation_id.as_deref() == Some(&params.organisation_id))
        }) {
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

    async fn list_incidents(&self, org_id: &str) -> Result<Vec<IncidentRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .events
            .iter()
            .filter(|e| e.organisation_id == org_id)
            .map(|e| IncidentRecord {
                id: e.code.clone(),
                title: e.title.clone(),
                sector: e.sector.clone(),
                severity: e.severity.clone(),
                assigned_team: "Assigned Team".to_string(),
                verification_label: e.status.clone(),
                confidence_pct: 92,
                water_level_m: 4.5,
                rainfall_mm_hr: 35,
                evidence_summary: "Recorded in test DISASTER_EVENTS".to_string(),
            })
            .collect())
    }

    async fn list_shelters(&self, org_id: &str) -> Result<Vec<ShelterRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .shelters
            .iter()
            .filter(|(o, _)| o == org_id)
            .map(|(_, s)| s.clone())
            .collect())
    }

    async fn create_assistance_request(
        &self,
        actor: &PublicUser,
        org_id: &str,
        assistance_type: String,
        _encrypted_details: String,
    ) -> Result<AssistanceResponse, AppError> {
        let req_id = format!("REQ-{}", Uuid::new_v4().to_string()[..6].to_uppercase());
        let now = Utc::now().to_rfc3339();
        let mut st = self.state.lock().await;
        st.assistance.push(AssistanceRequestSummary {
            id: req_id.clone(),
            organisation_id: org_id.to_string(),
            user_id: actor.id.clone(),
            assistance_type,
            status: "queued".to_string(),
            assigned_unit: None,
            created_at: now.clone(),
            updated_at: now,
        });
        Ok(AssistanceResponse {
            request_id: req_id,
            status: "queued".to_string(),
            message: "Test assistance request recorded".to_string(),
            persisted_to_oracle: false,
        })
    }

    async fn list_proposals(&self, org_id: &str) -> Result<Vec<ProposalRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .proposals
            .iter()
            .filter(|(o, _)| o == org_id)
            .map(|(_, p)| p.clone())
            .collect())
    }

    async fn decide_proposal(
        &self,
        org_id: &str,
        task_id: String,
        actor: &PublicUser,
        decision: &'static str,
    ) -> Result<ProposalRecord, AppError> {
        let mut st = self.state.lock().await;
        let result = if let Some((_, prop)) = st
            .proposals
            .iter_mut()
            .find(|(o, p)| o == org_id && p.id == task_id)
        {
            prop.status = decision.to_string();
            let cloned = prop.clone();
            if decision == "approved" {
                st.approvals.push((org_id.to_string(), task_id.clone()));
            }
            Ok(cloned)
        } else {
            if decision == "approved" {
                st.approvals.push((org_id.to_string(), task_id.clone()));
            }
            Ok(ProposalRecord {
                id: task_id.clone(),
                title: "Coordinator Task".to_string(),
                agent: "Coordination Agent".to_string(),
                confidence_pct: 90,
                urgency: "High".to_string(),
                description: "Human decision recorded".to_string(),
                action_label: "Verify Dispatch".to_string(),
                status: decision.to_string(),
            })
        };
        st.audit_logs.push((
            org_id.to_string(),
            AuditLogRecord {
                id: Uuid::new_v4().to_string(),
                actor_id: actor.id.clone(),
                actor_role: actor.role.as_str().to_string(),
                action_text: format!("Coordinator {decision} task {task_id}"),
                outcome: "success".to_string(),
                created_at: Utc::now().to_rfc3339(),
            },
        ));
        result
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

    async fn list_evidence_sources(
        &self,
        _org_id: &str,
    ) -> Result<Vec<IngestionProviderStatus>, AppError> {
        Ok(vec![
            IngestionProviderStatus {
                source_code: "OPEN_METEO".to_string(),
                source_url: "https://api.open-meteo.com/v1/forecast".to_string(),
                license_type: "CC-BY-4.0".to_string(),
                status: "active".to_string(),
                last_synced_at: None,
                freshness_seconds: None,
                last_error: None,
            },
            IngestionProviderStatus {
                source_code: "GDACS".to_string(),
                source_url: "https://www.gdacs.org/gdacsapi/api/events/geteventlist/SEARCH"
                    .to_string(),
                license_type: "Public Humanitarian Open Data".to_string(),
                status: "active".to_string(),
                last_synced_at: None,
                freshness_seconds: None,
                last_error: None,
            },
        ])
    }

    async fn upsert_evidence_records(
        &self,
        records: &[NormalizedEvidenceRecord],
    ) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        st.evidence.extend(records.iter().cloned());
        Ok(())
    }

    async fn list_evidence_records(
        &self,
        org_id: &str,
        limit: usize,
    ) -> Result<Vec<NormalizedEvidenceRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .evidence
            .iter()
            .filter(|e| e.organisation_id == org_id)
            .rev()
            .take(limit)
            .cloned()
            .collect())
    }

    async fn insert_sensor_reading(
        &self,
        org_id: &str,
        payload: &IotSensorIngestPayload,
    ) -> Result<SensorReadingRecord, AppError> {
        let rec = SensorReadingRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            disaster_event_id: payload.disaster_event_id.clone(),
            sensor_code: payload.sensor_code.clone(),
            metric_name: payload.metric_name.clone(),
            metric_value: payload.metric_value,
            unit: payload.unit.clone(),
            recorded_at: payload.observed_at_utc.clone(),
        };
        self.state.lock().await.sensors.push(rec.clone());
        Ok(rec)
    }

    async fn list_weather_observations(
        &self,
        org_id: &str,
        limit: usize,
    ) -> Result<Vec<WeatherObservationRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .weather
            .iter()
            .filter(|w| w.organisation_id == org_id)
            .rev()
            .take(limit.clamp(1, 200))
            .cloned()
            .collect())
    }

    async fn enqueue_agent_run_and_job(
        &self,
        org_id: &str,
        disaster_event_id: Option<&str>,
        idempotency_key: &str,
        job_type: &str,
        payload_json: &serde_json::Value,
        timeout_secs: i64,
    ) -> Result<(AgentRunSummary, AgentJobRecord, bool), AppError> {
        let mut st = self.state.lock().await;
        if let Some(run) = st
            .runs
            .iter()
            .find(|r| {
                r.organisation_id == org_id && r.idempotency_key.as_deref() == Some(idempotency_key)
            })
            .cloned()
        {
            if let Some(job) = st.jobs.iter().find(|j| j.agent_run_id == run.id).cloned() {
                return Ok((run, job, false));
            }
        }
        let now = Utc::now();
        let run_id = Uuid::new_v4().to_string();
        let run = AgentRunSummary {
            id: run_id.clone(),
            organisation_id: org_id.to_string(),
            disaster_event_id: disaster_event_id.map(ToString::to_string),
            trace_id: format!("tr-{}", &run_id[..8]),
            idempotency_key: Some(idempotency_key.to_string()),
            status: "queued".to_string(),
            current_stage: "queued".to_string(),
            total_latency_ms: 0,
            error_summary: None,
            started_at: now.to_rfc3339(),
            completed_at: None,
        };
        let job = AgentJobRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            agent_run_id: run_id,
            job_type: job_type.to_string(),
            idempotency_key: idempotency_key.to_string(),
            payload_json: payload_json.clone(),
            status: "queued".to_string(),
            attempts: 0,
            max_attempts: 3,
            next_run_at: now.to_rfc3339(),
            timeout_at: Some((now + chrono::Duration::seconds(timeout_secs.max(30))).to_rfc3339()),
            dead_letter_reason: None,
        };
        st.runs.push(run.clone());
        st.jobs.push(job.clone());
        Ok((run, job, true))
    }

    async fn claim_next_agent_job(
        &self,
        _worker_id: &str,
    ) -> Result<Option<AgentJobRecord>, AppError> {
        let mut st = self.state.lock().await;
        let now = Utc::now();
        for job in &mut st.jobs {
            if job.status == "queued" {
                let expired = job
                    .timeout_at
                    .as_deref()
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .is_some_and(|dt| dt.with_timezone(&Utc) < now);
                if expired || job.attempts >= job.max_attempts {
                    job.status = "dead_letter".to_string();
                    job.dead_letter_reason =
                        Some("Exceeded max retries or timeout window".to_string());
                    continue;
                }
                job.status = "running".to_string();
                job.attempts += 1;
                return Ok(Some(job.clone()));
            }
        }
        Ok(None)
    }

    async fn update_agent_run_state(
        &self,
        run_id: &str,
        status: &str,
        current_stage: &str,
        latency_ms: i64,
        error_summary: Option<&str>,
        completed: bool,
    ) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        if let Some(r) = st.runs.iter_mut().find(|r| r.id == run_id) {
            if r.status != "cancelled" {
                r.status = status.to_string();
                r.current_stage = current_stage.to_string();
                r.total_latency_ms = latency_ms;
                r.error_summary = error_summary.map(ToString::to_string);
                if completed {
                    r.completed_at = Some(Utc::now().to_rfc3339());
                }
            }
        }
        Ok(())
    }

    async fn complete_or_retry_agent_job(
        &self,
        job_id: &str,
        new_status: &str,
        next_run_at: DateTime<Utc>,
        dead_letter_reason: Option<&str>,
    ) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        if let Some(j) = st.jobs.iter_mut().find(|j| j.id == job_id) {
            j.status = new_status.to_string();
            j.next_run_at = next_run_at.to_rfc3339();
            j.dead_letter_reason = dead_letter_reason.map(ToString::to_string);
        }
        Ok(())
    }

    async fn cancel_agent_run(
        &self,
        org_id: &str,
        run_id: &str,
        _cancelled_by: &str,
    ) -> Result<AgentRunSummary, AppError> {
        let mut st = self.state.lock().await;
        for j in &mut st.jobs {
            if j.agent_run_id == run_id {
                j.status = "cancelled".to_string();
            }
        }
        if let Some(r) = st
            .runs
            .iter_mut()
            .find(|r| r.id == run_id && r.organisation_id == org_id)
        {
            r.status = "cancelled".to_string();
            r.current_stage = "cancelled".to_string();
            r.completed_at = Some(Utc::now().to_rfc3339());
            return Ok(r.clone());
        }
        Err(AppError::NotFound(format!("Agent run {run_id} not found")))
    }

    async fn record_agent_event(
        &self,
        run_id: &str,
        agent_name: &str,
        step_order: i32,
        status: &str,
        output_summary: &serde_json::Value,
        confidence_pct: f64,
    ) -> Result<(), AppError> {
        self.state.lock().await.agent_events.push(AgentEventRecord {
            id: Uuid::new_v4().to_string(),
            agent_run_id: run_id.to_string(),
            agent_name: agent_name.to_string(),
            step_order,
            status: status.to_string(),
            output_summary: output_summary.clone(),
            confidence_pct,
            created_at: Utc::now().to_rfc3339(),
        });
        Ok(())
    }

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
    ) -> Result<(), AppError> {
        self.state.lock().await.ai_logs.push(AiProviderLogRecord {
            id: Uuid::new_v4().to_string(),
            agent_run_id: run_id.to_string(),
            provider: provider.to_string(),
            model_name: model_name.to_string(),
            latency_ms,
            retry_count,
            prompt_tokens,
            completion_tokens,
            status: status.to_string(),
            error_message: error_message.map(ToString::to_string),
            created_at: Utc::now().to_rfc3339(),
        });
        Ok(())
    }

    async fn record_agent_artifact(
        &self,
        _run_id: &str,
        _artifact_type: &str,
        _payload_json: &serde_json::Value,
    ) -> Result<(), AppError> {
        Ok(())
    }

    async fn list_agent_runs(&self, org_id: &str) -> Result<Vec<AgentRunSummary>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .runs
            .iter()
            .filter(|r| r.organisation_id == org_id)
            .rev()
            .cloned()
            .collect())
    }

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
    > {
        let st = self.state.lock().await;
        let run = st
            .runs
            .iter()
            .find(|r| r.id == run_id && r.organisation_id == org_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("Agent run {run_id} not found")))?;
        let events = st
            .agent_events
            .iter()
            .filter(|e| e.agent_run_id == run_id)
            .cloned()
            .collect();
        let logs = st
            .ai_logs
            .iter()
            .filter(|l| l.agent_run_id == run_id)
            .cloned()
            .collect();
        Ok((run, events, logs))
    }

    async fn create_proposed_task(
        &self,
        org_id: &str,
        _disaster_event_id: Option<&str>,
        _team_id: Option<&str>,
        title: &str,
        description: &str,
        priority: &str,
    ) -> Result<ProposalRecord, AppError> {
        let prop = ProposalRecord {
            id: format!("TASK-{}", Uuid::new_v4().to_string()[..8].to_uppercase()),
            title: title.to_string(),
            agent: "Coordination Agent".to_string(),
            confidence_pct: 90,
            urgency: priority.to_string(),
            description: description.to_string(),
            action_label: "Approve Dispatch".to_string(),
            status: "proposed".to_string(),
        };
        self.state
            .lock()
            .await
            .proposals
            .push((org_id.to_string(), prop.clone()));
        Ok(prop)
    }

    async fn enqueue_outbox_event(
        &self,
        org_id: Option<&str>,
        topic: &str,
        payload: &serde_json::Value,
    ) -> Result<OutboxEventRecord, AppError> {
        let rec = OutboxEventRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.map(ToString::to_string),
            event_topic: topic.to_string(),
            payload_json: payload.clone(),
            status: "pending".to_string(),
            attempts: 0,
            created_at: Utc::now().to_rfc3339(),
        };
        self.state.lock().await.outbox.push(rec.clone());
        Ok(rec)
    }

    async fn claim_and_dispatch_outbox(&self) -> Result<Vec<OutboxEventRecord>, AppError> {
        let mut st = self.state.lock().await;
        let mut dispatched = Vec::new();
        for ev in &mut st.outbox {
            if ev.status == "pending" {
                ev.status = "dispatched".to_string();
                ev.attempts += 1;
                dispatched.push(ev.clone());
            }
        }
        Ok(dispatched)
    }

    async fn list_disaster_events(
        &self,
        org_id: &str,
    ) -> Result<Vec<DisasterEventDetail>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .events
            .iter()
            .filter(|e| e.organisation_id == org_id)
            .cloned()
            .collect())
    }

    async fn create_disaster_event(
        &self,
        org_id: &str,
        payload: &CreateDisasterEventPayload,
    ) -> Result<DisasterEventDetail, AppError> {
        let now = Utc::now().to_rfc3339();
        let rec = DisasterEventDetail {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            code: payload.code.clone(),
            title: payload.title.clone(),
            hazard_type: payload.hazard_type.clone(),
            sector: payload.sector.clone(),
            severity: payload.severity.clone(),
            status: payload
                .status
                .clone()
                .unwrap_or_else(|| "active".to_string()),
            is_synthetic: payload.is_synthetic.unwrap_or(false),
            started_at: now.clone(),
            updated_at: now,
        };
        self.state.lock().await.events.push(rec.clone());
        Ok(rec)
    }

    async fn list_risk_zones(&self, org_id: &str) -> Result<Vec<RiskZoneRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .risk_zones
            .iter()
            .filter(|z| z.organisation_id == org_id)
            .cloned()
            .collect())
    }

    async fn create_risk_zone(
        &self,
        org_id: &str,
        payload: &CreateRiskZonePayload,
    ) -> Result<RiskZoneRecord, AppError> {
        let rec = RiskZoneRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            disaster_event_id: payload.disaster_event_id.clone(),
            zone_code: payload.zone_code.clone(),
            sector: payload.sector.clone(),
            severity: payload.severity.clone(),
            geojson_boundary: payload.geojson_boundary.clone(),
            updated_at: Utc::now().to_rfc3339(),
        };
        self.state.lock().await.risk_zones.push(rec.clone());
        Ok(rec)
    }

    async fn list_alerts(&self, org_id: &str) -> Result<Vec<EmergencyAlertRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .alerts
            .iter()
            .filter(|a| a.organisation_id == org_id)
            .cloned()
            .collect())
    }

    async fn create_alert(
        &self,
        org_id: &str,
        issued_by: &str,
        payload: &CreateAlertPayload,
    ) -> Result<EmergencyAlertRecord, AppError> {
        let rec = EmergencyAlertRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            disaster_event_id: payload.disaster_event_id.clone(),
            title: payload.title.clone(),
            body: payload.body.clone(),
            severity: payload.severity.clone(),
            issued_by: Some(issued_by.to_string()),
            issued_at: Utc::now().to_rfc3339(),
            expires_at: payload.expires_at.clone(),
            is_authoritative: false,
        };
        self.state.lock().await.alerts.push(rec.clone());
        Ok(rec)
    }

    async fn list_assistance_requests(
        &self,
        org_id: &str,
    ) -> Result<Vec<AssistanceRequestSummary>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .assistance
            .iter()
            .filter(|a| a.organisation_id == org_id)
            .cloned()
            .collect())
    }

    async fn get_preparedness_plan(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<PreparednessPlanRecord>, AppError> {
        Ok(self
            .state
            .lock()
            .await
            .plans
            .get(&(org_id.to_string(), user_id.to_string()))
            .cloned())
    }

    async fn upsert_preparedness_plan(
        &self,
        org_id: &str,
        user_id: &str,
        payload: &UpsertPreparednessPlanPayload,
    ) -> Result<PreparednessPlanRecord, AppError> {
        let rec = PreparednessPlanRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            user_id: user_id.to_string(),
            household_size: payload.household_size,
            checklist: payload.checklist.clone(),
            updated_at: Utc::now().to_rfc3339(),
        };
        self.state
            .lock()
            .await
            .plans
            .insert((org_id.to_string(), user_id.to_string()), rec.clone());
        Ok(rec)
    }

    async fn create_shelter(
        &self,
        org_id: &str,
        payload: &CreateShelterPayload,
    ) -> Result<ShelterRecord, AppError> {
        let rec = ShelterRecord {
            id: payload.code.clone(),
            name: payload.name.clone(),
            sector: payload.sector.clone(),
            distance_km: 1.0,
            available_beds: payload.available_beds,
            total_beds: payload.total_beds,
            accessibility: payload
                .accessibility_notes
                .clone()
                .unwrap_or_else(|| "Standard".to_string()),
            status: payload.status.clone(),
        };
        self.state
            .lock()
            .await
            .shelters
            .push((org_id.to_string(), rec.clone()));
        Ok(rec)
    }

    async fn update_shelter(
        &self,
        org_id: &str,
        code: &str,
        payload: &UpdateShelterPayload,
    ) -> Result<ShelterRecord, AppError> {
        let mut st = self.state.lock().await;
        if let Some((_, s)) = st
            .shelters
            .iter_mut()
            .find(|(o, s)| o == org_id && s.id == code)
        {
            if let Some(beds) = payload.available_beds {
                s.available_beds = beds;
            }
            if let Some(ref st_str) = payload.status {
                s.status = st_str.clone();
            }
            if let Some(ref acc) = payload.accessibility_notes {
                s.accessibility = acc.clone();
            }
            return Ok(s.clone());
        }
        Err(AppError::NotFound(format!("Shelter {code} not found")))
    }

    async fn list_resources(&self, org_id: &str) -> Result<Vec<EmergencyResourceRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .resources
            .iter()
            .filter(|r| r.organisation_id == org_id)
            .cloned()
            .collect())
    }

    async fn create_resource(
        &self,
        org_id: &str,
        payload: &CreateResourcePayload,
    ) -> Result<EmergencyResourceRecord, AppError> {
        let rec = EmergencyResourceRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            resource_code: payload.resource_code.clone(),
            resource_type: payload.resource_type.clone(),
            quantity_available: payload.quantity_available,
            location_sector: payload.location_sector.clone(),
            status: payload.status.clone(),
        };
        self.state.lock().await.resources.push(rec.clone());
        Ok(rec)
    }

    async fn list_teams(&self, org_id: &str) -> Result<Vec<ResponseTeamRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .teams
            .iter()
            .filter(|t| t.organisation_id == org_id)
            .cloned()
            .collect())
    }

    async fn create_team(
        &self,
        org_id: &str,
        payload: &CreateResponseTeamPayload,
    ) -> Result<ResponseTeamRecord, AppError> {
        let rec = ResponseTeamRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            team_code: payload.team_code.clone(),
            team_name: payload.team_name.clone(),
            capability: payload.capability.clone(),
            readiness_status: payload.readiness_status.clone(),
        };
        self.state.lock().await.teams.push(rec.clone());
        Ok(rec)
    }

    async fn list_verifications(
        &self,
        org_id: &str,
    ) -> Result<Vec<VerificationRecordView>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .verifications
            .iter()
            .filter(|v| v.organisation_id == org_id)
            .cloned()
            .collect())
    }

    async fn record_verification(
        &self,
        org_id: &str,
        task_id: Option<&str>,
        verifier_type: &str,
        outcome: VerificationOutcome,
        confidence_pct: f64,
        notes: &str,
        follow_ups: &[String],
    ) -> Result<VerificationRecordView, AppError> {
        let rec = VerificationRecordView {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            task_id: task_id.map(ToString::to_string),
            verifier_type: verifier_type.to_string(),
            outcome,
            passed: outcome == VerificationOutcome::Verified,
            confidence_pct,
            notes: notes.to_string(),
            follow_up_recommendations: follow_ups.to_vec(),
            verified_at: Utc::now().to_rfc3339(),
        };
        self.state.lock().await.verifications.push(rec.clone());
        Ok(rec)
    }

    async fn has_task_approval(&self, org_id: &str, task_id: &str) -> Result<bool, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .approvals
            .iter()
            .any(|(o, t)| o == org_id && t == task_id))
    }

    async fn list_notifications(
        &self,
        org_id: &str,
        user_id: Option<&str>,
    ) -> Result<Vec<NotificationRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .notifications
            .iter()
            .filter(|n| {
                n.organisation_id == org_id
                    && (n.user_id.is_none() || n.user_id.as_deref() == user_id)
            })
            .cloned()
            .collect())
    }

    async fn create_notification(
        &self,
        org_id: &str,
        user_id: Option<&str>,
        channel: &str,
        severity: &str,
        summary: &str,
    ) -> Result<NotificationRecord, AppError> {
        let rec = NotificationRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            user_id: user_id.map(ToString::to_string),
            channel: channel.to_string(),
            severity: severity.to_string(),
            summary: summary.to_string(),
            delivery_status: "queued".to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        self.state.lock().await.notifications.push(rec.clone());
        Ok(rec)
    }

    async fn list_user_assistance_requests(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Vec<AssistanceRequestSummary>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .assistance
            .iter()
            .filter(|a| a.organisation_id == org_id && a.user_id == user_id)
            .cloned()
            .collect())
    }

    async fn list_auth_events(&self, org_id: &str) -> Result<Vec<AuthEventRecord>, AppError> {
        let st = self.state.lock().await;
        Ok(st
            .audit_logs
            .iter()
            .filter(|(o, _)| o == org_id)
            .map(|(_, l)| AuthEventRecord {
                id: l.id.clone(),
                user_id: Some(l.actor_id.clone()),
                event_type: "auth".to_string(),
                outcome: l.outcome.clone(),
                ip_prefix: None,
                detail: Some(l.action_text.clone()),
                created_at: l.created_at.clone(),
            })
            .collect())
    }

    async fn admin_update_user(
        &self,
        org_id: &str,
        target_user_id: &str,
        _actor: &PublicUser,
        payload: &AdminUpdateUserPayload,
    ) -> Result<OrganisationMemberView, AppError> {
        let mut st = self.state.lock().await;
        let in_org = st
            .org_members
            .iter()
            .any(|(o, u, _)| o == org_id && u == target_user_id);
        if !in_org {
            return Err(AppError::NotFound(format!(
                "User {target_user_id} not in organisation"
            )));
        }
        if let Some(ref role) = payload.role {
            for (o, u, r) in &mut st.org_members {
                if o == org_id && u == target_user_id {
                    *r = role.clone();
                }
            }
            if let Some(u) = st.users.get_mut(target_user_id) {
                u.primary_role = role.clone();
            }
        }
        if let Some(active) = payload.is_active {
            if let Some(u) = st.users.get_mut(target_user_id) {
                u.is_active = active;
            }
        }
        let u = st
            .users
            .get(target_user_id)
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;
        Ok(OrganisationMemberView {
            user_id: u.id.clone(),
            email: u.email.clone(),
            full_name: u.full_name.clone(),
            org_role: u.primary_role.clone(),
        })
    }

    async fn ensure_organisation(
        &self,
        _org_id: &str,
        _slug: &str,
        _name: &str,
        _org_type: &str,
    ) -> Result<(), AppError> {
        Ok(())
    }

    async fn purge_organisation(&self, org_id: &str) -> Result<(), AppError> {
        let mut st = self.state.lock().await;
        let user_ids: Vec<String> = st
            .org_members
            .iter()
            .filter(|(o, _, _)| o == org_id)
            .map(|(_, u, _)| u.clone())
            .collect();
        st.org_members.retain(|(o, _, _)| o != org_id);
        st.sessions
            .retain(|_, s| s.organisation_id.as_deref() != Some(org_id));
        for uid in &user_ids {
            st.users.remove(uid);
        }
        st.audit_logs.retain(|(o, _)| o != org_id);
        st.auth_events.retain(|(o, _)| o != org_id);
        st.weather.retain(|w| w.organisation_id != org_id);
        st.evidence.retain(|e| e.organisation_id != org_id);
        st.sensors.retain(|s| s.organisation_id != org_id);
        st.runs.retain(|r| r.organisation_id != org_id);
        st.jobs.retain(|j| j.organisation_id != org_id);
        st.events.retain(|e| e.organisation_id != org_id);
        st.risk_zones.retain(|z| z.organisation_id != org_id);
        st.alerts.retain(|a| a.organisation_id != org_id);
        st.assistance.retain(|a| a.organisation_id != org_id);
        st.plans.retain(|(o, _), _| o != org_id);
        st.shelters.retain(|(o, _)| o != org_id);
        st.resources.retain(|r| r.organisation_id != org_id);
        st.teams.retain(|t| t.organisation_id != org_id);
        st.proposals.retain(|(o, _)| o != org_id);
        st.approvals.retain(|(o, _)| o != org_id);
        st.verifications.retain(|v| v.organisation_id != org_id);
        st.notifications.retain(|n| n.organisation_id != org_id);
        Ok(())
    }

    async fn insert_weather_observation(
        &self,
        org_id: &str,
        station_code: &str,
        sector: &str,
        rainfall_mm_hr: f64,
        temperature_c: f64,
        wind_kmh: f64,
        wind_direction: &str,
    ) -> Result<WeatherObservationRecord, AppError> {
        let rec = WeatherObservationRecord {
            id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            station_code: station_code.to_string(),
            sector: sector.to_string(),
            rainfall_mm_hr,
            temperature_c,
            wind_kmh,
            wind_direction: wind_direction.to_string(),
            observed_at: Utc::now().to_rfc3339(),
        };
        self.state.lock().await.weather.push(rec.clone());
        Ok(rec)
    }

    async fn complete_proposed_task(
        &self,
        org_id: &str,
        task_id: &str,
        actor: &PublicUser,
        completion_note: &str,
    ) -> Result<ProposalRecord, AppError> {
        let mut st = self.state.lock().await;
        let is_approved = st
            .approvals
            .iter()
            .any(|(o, t)| o == org_id && t == task_id);
        if !is_approved {
            return Err(AppError::BadRequest(format!(
                "Task {task_id} must be approved by a coordinator before field completion"
            )));
        }
        let prop = st
            .proposals
            .iter_mut()
            .find(|(o, p)| o == org_id && p.id == task_id)
            .map(|(_, p)| {
                p.status = "completed".to_string();
                p.description = format!("{} — Completed: {completion_note}", p.description);
                p.clone()
            })
            .ok_or_else(|| AppError::NotFound(format!("Task {task_id} not found")))?;

        st.audit_logs.push((
            org_id.to_string(),
            AuditLogRecord {
                id: Uuid::new_v4().to_string(),
                actor_id: actor.id.clone(),
                actor_role: actor.role.as_str().to_string(),
                action_text: format!(
                    "Completed field execution for task {task_id}: {completion_note}"
                ),
                outcome: "success".to_string(),
                created_at: Utc::now().to_rfc3339(),
            },
        ));
        Ok(prop)
    }
}
