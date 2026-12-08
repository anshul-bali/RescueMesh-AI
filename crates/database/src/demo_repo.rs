//! Isolated synthetic demonstration repository (`DemoSandboxRepository`).
//! Used when `DEMO_ORACLE_*` is not yet configured; strictly rejects non-demo (`!org_id.starts_with("demo-")`) access.

use crate::mem_store::MemoryStore;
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

fn require_demo_org(org_id: &str) -> Result<(), AppError> {
    if org_id.starts_with("demo-") {
        Ok(())
    } else {
        Err(AppError::Forbidden(format!(
            "Demo sandbox rejects access to non-demo organisation '{org_id}'"
        )))
    }
}

#[derive(Clone, Default)]
pub struct DemoSandboxRepository {
    inner: MemoryStore,
}

impl DemoSandboxRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl RescueMeshRepository for DemoSandboxRepository {
    async fn ping(&self) -> DatabaseHealth {
        DatabaseHealth {
            connected: true,
            driver: "demo-isolated-sandbox",
            status: "demo-ready".to_string(),
            detail: "Isolated per-visitor synthetic demonstration store (DEMO_ORACLE_* pending)"
                .to_string(),
        }
    }

    async fn register_user(&self, params: CreateUserParams) -> Result<PublicUser, AppError> {
        require_demo_org(&params.organisation_id)?;
        if !params.role.is_demo() {
            return Err(AppError::Forbidden(
                "Demo sandbox rejects non-demo user roles".to_string(),
            ));
        }
        self.inner.register_user(params).await
    }

    async fn find_user_by_email(&self, email: &str) -> Result<Option<StoredUser>, AppError> {
        self.inner.find_user_by_email(email).await
    }

    async fn find_user_by_id(&self, user_id: &str) -> Result<Option<StoredUser>, AppError> {
        self.inner.find_user_by_id(user_id).await
    }

    async fn create_session(&self, params: CreateSessionParams) -> Result<(), AppError> {
        if let Some(ref org) = params.organisation_id {
            require_demo_org(org)?;
        }
        self.inner.create_session(params).await
    }

    async fn find_active_session_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<ActiveSessionRecord>, AppError> {
        let res = self.inner.find_active_session_by_hash(token_hash).await?;
        if let Some(ref active) = res {
            if !active.user.role.is_demo() {
                return Err(AppError::Forbidden(
                    "Non-demo role found inside demo sandbox".to_string(),
                ));
            }
        }
        Ok(res)
    }

    async fn list_user_sessions(
        &self,
        user_id: &str,
        current_session_id: &str,
    ) -> Result<Vec<SessionSummary>, AppError> {
        self.inner
            .list_user_sessions(user_id, current_session_id)
            .await
    }

    async fn revoke_session(&self, user_id: &str, session_id: &str) -> Result<bool, AppError> {
        self.inner.revoke_session(user_id, session_id).await
    }

    async fn revoke_all_user_sessions(&self, user_id: &str) -> Result<u64, AppError> {
        self.inner.revoke_all_user_sessions(user_id).await
    }

    async fn create_auth_token(
        &self,
        _user_id: &str,
        _purpose: &str,
        _token_hash: &str,
        _target_value: Option<&str>,
        _expires_at: DateTime<Utc>,
    ) -> Result<(), AppError> {
        Err(AppError::Forbidden(
            "Auth tokens are disabled in public demonstration sandboxes".to_string(),
        ))
    }

    async fn consume_email_verification(&self, _token_hash: &str) -> Result<String, AppError> {
        Err(AppError::Forbidden(
            "Email verification tokens are disabled in demo sandboxes".to_string(),
        ))
    }

    async fn consume_password_reset(
        &self,
        _token_hash: &str,
        _new_password_hash: &str,
    ) -> Result<String, AppError> {
        Err(AppError::Forbidden(
            "Password resets are disabled in demo sandboxes".to_string(),
        ))
    }

    async fn consume_email_change(&self, _token_hash: &str) -> Result<String, AppError> {
        Err(AppError::Forbidden(
            "Email changes are disabled in demo sandboxes".to_string(),
        ))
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
        self.inner
            .update_encrypted_profile(
                user_id,
                full_name,
                encrypted_profile_pii,
                encrypted_medical_info,
                encrypted_location_pii,
                encryption_key_version,
            )
            .await
    }

    async fn upsert_totp_pending(
        &self,
        _user_id: &str,
        _encrypted_secret: &str,
    ) -> Result<String, AppError> {
        Err(AppError::Forbidden(
            "TOTP enrollment is disabled in demo sandboxes".to_string(),
        ))
    }

    async fn activate_totp_and_save_recovery(
        &self,
        _user_id: &str,
        _recovery_code_hashes: Vec<String>,
    ) -> Result<(), AppError> {
        Err(AppError::Forbidden(
            "TOTP activation is disabled in demo sandboxes".to_string(),
        ))
    }

    async fn get_verified_totp(
        &self,
        _user_id: &str,
    ) -> Result<Option<StoredMfaCredential>, AppError> {
        Ok(None)
    }

    async fn consume_recovery_code(
        &self,
        _user_id: &str,
        _code_hash: &str,
    ) -> Result<bool, AppError> {
        Ok(false)
    }

    async fn disable_mfa(&self, _user_id: &str) -> Result<(), AppError> {
        Ok(())
    }

    async fn register_passkey(
        &self,
        _user_id: &str,
        _label: &str,
        _cred_id: &str,
        _encrypted_public_key: &str,
    ) -> Result<String, AppError> {
        Err(AppError::Forbidden(
            "Passkey enrollment is disabled in demo sandboxes".to_string(),
        ))
    }

    async fn find_passkey(&self, _cred_id: &str) -> Result<Option<StoredMfaCredential>, AppError> {
        Ok(None)
    }

    async fn add_org_member(
        &self,
        org_id: &str,
        user_id: &str,
        role: UserRole,
    ) -> Result<(), AppError> {
        require_demo_org(org_id)?;
        if !role.is_demo() {
            return Err(AppError::Forbidden(
                "Demo sandboxes only allow demo_* roles".to_string(),
            ));
        }
        self.inner.add_org_member(org_id, user_id, role).await
    }

    async fn list_org_members(
        &self,
        org_id: &str,
    ) -> Result<Vec<OrganisationMemberView>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_org_members(org_id).await
    }

    async fn record_auth_event(
        &self,
        user_id: Option<&str>,
        org_id: Option<&str>,
        event_type: &str,
        outcome: &str,
        ip_prefix: Option<&str>,
        detail: &str,
    ) -> Result<(), AppError> {
        if let Some(org) = org_id {
            require_demo_org(org)?;
        }
        self.inner
            .record_auth_event(user_id, org_id, event_type, outcome, ip_prefix, detail)
            .await
    }

    async fn list_incidents(&self, org_id: &str) -> Result<Vec<IncidentRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_incidents(org_id).await
    }

    async fn list_shelters(&self, org_id: &str) -> Result<Vec<ShelterRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_shelters(org_id).await
    }

    async fn create_assistance_request(
        &self,
        actor: &PublicUser,
        org_id: &str,
        assistance_type: String,
        encrypted_details: String,
    ) -> Result<AssistanceResponse, AppError> {
        require_demo_org(org_id)?;
        self.inner
            .create_assistance_request(actor, org_id, assistance_type, encrypted_details)
            .await
    }

    async fn list_proposals(&self, org_id: &str) -> Result<Vec<ProposalRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_proposals(org_id).await
    }

    async fn decide_proposal(
        &self,
        org_id: &str,
        task_id: String,
        actor: &PublicUser,
        decision: &'static str,
    ) -> Result<ProposalRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner
            .decide_proposal(org_id, task_id, actor, decision)
            .await
    }

    async fn list_audit_logs(&self, org_id: &str) -> Result<Vec<AuditLogRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_audit_logs(org_id).await
    }

    async fn list_evidence_sources(
        &self,
        org_id: &str,
    ) -> Result<Vec<IngestionProviderStatus>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_evidence_sources(org_id).await
    }

    async fn upsert_evidence_records(
        &self,
        records: &[NormalizedEvidenceRecord],
    ) -> Result<(), AppError> {
        for r in records {
            require_demo_org(&r.organisation_id)?;
        }
        self.inner.upsert_evidence_records(records).await
    }

    async fn list_evidence_records(
        &self,
        org_id: &str,
        limit: usize,
    ) -> Result<Vec<NormalizedEvidenceRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_evidence_records(org_id, limit).await
    }

    async fn insert_sensor_reading(
        &self,
        org_id: &str,
        payload: &IotSensorIngestPayload,
    ) -> Result<SensorReadingRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner.insert_sensor_reading(org_id, payload).await
    }

    async fn list_weather_observations(
        &self,
        org_id: &str,
        limit: usize,
    ) -> Result<Vec<WeatherObservationRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_weather_observations(org_id, limit).await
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
        require_demo_org(org_id)?;
        self.inner
            .enqueue_agent_run_and_job(
                org_id,
                disaster_event_id,
                idempotency_key,
                job_type,
                payload_json,
                timeout_secs,
            )
            .await
    }

    async fn claim_next_agent_job(
        &self,
        worker_id: &str,
    ) -> Result<Option<AgentJobRecord>, AppError> {
        self.inner.claim_next_agent_job(worker_id).await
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
        self.inner
            .update_agent_run_state(
                run_id,
                status,
                current_stage,
                latency_ms,
                error_summary,
                completed,
            )
            .await
    }

    async fn complete_or_retry_agent_job(
        &self,
        job_id: &str,
        new_status: &str,
        next_run_at: DateTime<Utc>,
        dead_letter_reason: Option<&str>,
    ) -> Result<(), AppError> {
        self.inner
            .complete_or_retry_agent_job(job_id, new_status, next_run_at, dead_letter_reason)
            .await
    }

    async fn cancel_agent_run(
        &self,
        org_id: &str,
        run_id: &str,
        cancelled_by: &str,
    ) -> Result<AgentRunSummary, AppError> {
        require_demo_org(org_id)?;
        self.inner
            .cancel_agent_run(org_id, run_id, cancelled_by)
            .await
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
        self.inner
            .record_agent_event(
                run_id,
                agent_name,
                step_order,
                status,
                output_summary,
                confidence_pct,
            )
            .await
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
        self.inner
            .record_ai_provider_log(
                run_id,
                provider,
                model_name,
                latency_ms,
                retry_count,
                prompt_tokens,
                completion_tokens,
                status,
                error_message,
            )
            .await
    }

    async fn record_agent_artifact(
        &self,
        run_id: &str,
        artifact_type: &str,
        payload_json: &serde_json::Value,
    ) -> Result<(), AppError> {
        self.inner
            .record_agent_artifact(run_id, artifact_type, payload_json)
            .await
    }

    async fn list_agent_runs(&self, org_id: &str) -> Result<Vec<AgentRunSummary>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_agent_runs(org_id).await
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
        require_demo_org(org_id)?;
        self.inner.get_agent_run_detail(org_id, run_id).await
    }

    async fn create_proposed_task(
        &self,
        org_id: &str,
        disaster_event_id: Option<&str>,
        team_id: Option<&str>,
        title: &str,
        description: &str,
        priority: &str,
    ) -> Result<ProposalRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner
            .create_proposed_task(
                org_id,
                disaster_event_id,
                team_id,
                title,
                description,
                priority,
            )
            .await
    }

    async fn enqueue_outbox_event(
        &self,
        org_id: Option<&str>,
        topic: &str,
        payload: &serde_json::Value,
    ) -> Result<OutboxEventRecord, AppError> {
        if let Some(org) = org_id {
            require_demo_org(org)?;
        }
        self.inner
            .enqueue_outbox_event(org_id, topic, payload)
            .await
    }

    async fn claim_and_dispatch_outbox(&self) -> Result<Vec<OutboxEventRecord>, AppError> {
        self.inner.claim_and_dispatch_outbox().await
    }

    async fn list_disaster_events(
        &self,
        org_id: &str,
    ) -> Result<Vec<DisasterEventDetail>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_disaster_events(org_id).await
    }

    async fn create_disaster_event(
        &self,
        org_id: &str,
        payload: &CreateDisasterEventPayload,
    ) -> Result<DisasterEventDetail, AppError> {
        require_demo_org(org_id)?;
        self.inner.create_disaster_event(org_id, payload).await
    }

    async fn list_risk_zones(&self, org_id: &str) -> Result<Vec<RiskZoneRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_risk_zones(org_id).await
    }

    async fn create_risk_zone(
        &self,
        org_id: &str,
        payload: &CreateRiskZonePayload,
    ) -> Result<RiskZoneRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner.create_risk_zone(org_id, payload).await
    }

    async fn list_alerts(&self, org_id: &str) -> Result<Vec<EmergencyAlertRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_alerts(org_id).await
    }

    async fn create_alert(
        &self,
        org_id: &str,
        issued_by: &str,
        payload: &CreateAlertPayload,
    ) -> Result<EmergencyAlertRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner.create_alert(org_id, issued_by, payload).await
    }

    async fn list_assistance_requests(
        &self,
        org_id: &str,
    ) -> Result<Vec<AssistanceRequestSummary>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_assistance_requests(org_id).await
    }

    async fn get_preparedness_plan(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<PreparednessPlanRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.get_preparedness_plan(org_id, user_id).await
    }

    async fn upsert_preparedness_plan(
        &self,
        org_id: &str,
        user_id: &str,
        payload: &UpsertPreparednessPlanPayload,
    ) -> Result<PreparednessPlanRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner
            .upsert_preparedness_plan(org_id, user_id, payload)
            .await
    }

    async fn create_shelter(
        &self,
        org_id: &str,
        payload: &CreateShelterPayload,
    ) -> Result<ShelterRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner.create_shelter(org_id, payload).await
    }

    async fn update_shelter(
        &self,
        org_id: &str,
        code: &str,
        payload: &UpdateShelterPayload,
    ) -> Result<ShelterRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner.update_shelter(org_id, code, payload).await
    }

    async fn list_resources(&self, org_id: &str) -> Result<Vec<EmergencyResourceRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_resources(org_id).await
    }

    async fn create_resource(
        &self,
        org_id: &str,
        payload: &CreateResourcePayload,
    ) -> Result<EmergencyResourceRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner.create_resource(org_id, payload).await
    }

    async fn list_teams(&self, org_id: &str) -> Result<Vec<ResponseTeamRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_teams(org_id).await
    }

    async fn create_team(
        &self,
        org_id: &str,
        payload: &CreateResponseTeamPayload,
    ) -> Result<ResponseTeamRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner.create_team(org_id, payload).await
    }

    async fn list_verifications(
        &self,
        org_id: &str,
    ) -> Result<Vec<VerificationRecordView>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_verifications(org_id).await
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
        require_demo_org(org_id)?;
        self.inner
            .record_verification(
                org_id,
                task_id,
                verifier_type,
                outcome,
                confidence_pct,
                notes,
                follow_ups,
            )
            .await
    }

    async fn has_task_approval(&self, org_id: &str, task_id: &str) -> Result<bool, AppError> {
        require_demo_org(org_id)?;
        self.inner.has_task_approval(org_id, task_id).await
    }

    async fn list_notifications(
        &self,
        org_id: &str,
        user_id: Option<&str>,
    ) -> Result<Vec<NotificationRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_notifications(org_id, user_id).await
    }

    async fn create_notification(
        &self,
        org_id: &str,
        user_id: Option<&str>,
        channel: &str,
        severity: &str,
        summary: &str,
    ) -> Result<NotificationRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner
            .create_notification(org_id, user_id, channel, severity, summary)
            .await
    }

    async fn list_user_assistance_requests(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Vec<AssistanceRequestSummary>, AppError> {
        require_demo_org(org_id)?;
        self.inner
            .list_user_assistance_requests(org_id, user_id)
            .await
    }

    async fn list_auth_events(&self, org_id: &str) -> Result<Vec<AuthEventRecord>, AppError> {
        require_demo_org(org_id)?;
        self.inner.list_auth_events(org_id).await
    }

    async fn admin_update_user(
        &self,
        org_id: &str,
        target_user_id: &str,
        actor: &PublicUser,
        payload: &AdminUpdateUserPayload,
    ) -> Result<OrganisationMemberView, AppError> {
        require_demo_org(org_id)?;
        if let Some(ref role) = payload.role {
            if !role.is_demo() {
                return Err(AppError::Forbidden(
                    "Demo admin cannot promote accounts to production roles".to_string(),
                ));
            }
        }
        self.inner
            .admin_update_user(org_id, target_user_id, actor, payload)
            .await
    }

    async fn ensure_organisation(
        &self,
        org_id: &str,
        slug: &str,
        name: &str,
        org_type: &str,
    ) -> Result<(), AppError> {
        require_demo_org(org_id)?;
        self.inner
            .ensure_organisation(org_id, slug, name, org_type)
            .await
    }

    async fn purge_organisation(&self, org_id: &str) -> Result<(), AppError> {
        require_demo_org(org_id)?;
        self.inner.purge_organisation(org_id).await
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
        require_demo_org(org_id)?;
        self.inner
            .insert_weather_observation(
                org_id,
                station_code,
                sector,
                rainfall_mm_hr,
                temperature_c,
                wind_kmh,
                wind_direction,
            )
            .await
    }

    async fn complete_proposed_task(
        &self,
        org_id: &str,
        task_id: &str,
        actor: &PublicUser,
        completion_note: &str,
    ) -> Result<ProposalRecord, AppError> {
        require_demo_org(org_id)?;
        self.inner
            .complete_proposed_task(org_id, task_id, actor, completion_note)
            .await
    }
}
