use crate::config::{ApiConfig, DemoConfig};
use chrono::{DateTime, Duration, Utc};
use rescuemesh_coordination::CoordinationAgent;
use rescuemesh_cryptography::{constant_time_eq, generate_opaque_token, sha256_hex};
use rescuemesh_database::{CreateUserParams, RescueMeshRepository};
use rescuemesh_domain::{
    AgentRunSummary, AppError, AssistanceRequestSummary, CoordinationAgentOutput,
    CreateAlertPayload, CreateDisasterEventPayload, CreateResourcePayload,
    CreateResponseTeamPayload, CreateRiskZonePayload, CreateShelterPayload, DemoEnvironmentStatus,
    DemoRoleIdentity, DemoScenarioState, DemoScenarioStepView, DemoSessionResponse,
    EvidenceAgentOutput, EvidenceQualityState, EvidenceVerificationStatus, IotSensorIngestPayload,
    NormalizedEvidenceRecord, Permission, PreparednessAgentOutput, PreparednessChecklistItem,
    ProposalRecord, PublicUser, UpsertPreparednessPlanPayload, UserRole, VerificationOutcome,
};
use rescuemesh_evidence::EvidenceAgent;
use rescuemesh_orchestration::AgentOrchestrator;
use rescuemesh_preparedness::PreparednessAgent;
use rescuemesh_security::{require_permission, AuthRateLimiter};
use rescuemesh_verification::{TaskVerificationInput, VerificationAgent};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;

pub const DEMO_RESIDENT_EMAIL: &str = "resident@demo.rescuemesh.ai";
pub const DEMO_COORDINATOR_EMAIL: &str = "coordinator@demo.rescuemesh.ai";
pub const DEMO_ADMIN_EMAIL: &str = "admin@demo.rescuemesh.ai";

#[derive(Clone, Debug)]
pub struct DemoActiveSession {
    pub session_id: String,
    pub visitor_id: String,
    pub organisation_id: String,
    pub user: PublicUser,
    pub csrf_secret: String,
    pub expires_at: DateTime<Utc>,
    pub actions_used: u32,
    pub actions_quota: u32,
}

#[derive(Clone, Debug)]
struct VisitorSandboxState {
    visitor_id: String,
    organisation_id: String,
    active_role: UserRole,
    expires_at: DateTime<Utc>,
    actions_used: u32,
    latest_run_id: Option<String>,
    latest_task_id: Option<String>,
    latest_request_id: Option<String>,
    latest_evidence_ids: Vec<String>,
    steps: Vec<DemoScenarioStepView>,
}

#[derive(Clone)]
struct DemoSessionEntry {
    session_id: String,
    visitor_id: String,
    role: UserRole,
    csrf_secret: String,
    expires_at: DateTime<Utc>,
}

#[derive(Default)]
struct DemoStore {
    sandboxes: HashMap<String, VisitorSandboxState>,
    sessions_by_hash: HashMap<String, DemoSessionEntry>,
    ip_rate_windows: HashMap<String, (DateTime<Utc>, u32)>,
}

pub struct DemoService {
    cfg: DemoConfig,
    backend_mode: String,
    ai_mode: String,
    dedicated_demo_oracle: bool,
    demo_repo: Arc<dyn RescueMeshRepository>,
    demo_orchestrator: Arc<AgentOrchestrator>,
    password_limiter: AuthRateLimiter,
    store: Mutex<DemoStore>,
}

impl DemoService {
    pub fn new(
        api_cfg: &ApiConfig,
        demo_repo: Arc<dyn RescueMeshRepository>,
        demo_orchestrator: Arc<AgentOrchestrator>,
        dedicated_demo_oracle: bool,
    ) -> Self {
        let backend_mode = if dedicated_demo_oracle {
            "oracle_demo_db".to_string()
        } else {
            "isolated_memory_sandbox".to_string()
        };
        let ai_mode =
            if api_cfg.demo.allow_live_ai && !demo_orchestrator.gateway.providers().is_empty() {
                "live_restricted".to_string()
            } else {
                "deterministic_demo".to_string()
            };

        Self {
            cfg: api_cfg.demo.clone(),
            backend_mode,
            ai_mode,
            dedicated_demo_oracle,
            demo_repo,
            demo_orchestrator,
            password_limiter: AuthRateLimiter::new(
                api_cfg.security.max_failed_logins,
                api_cfg.security.lockout_minutes,
                api_cfg.security.lockout_minutes,
            ),
            store: Mutex::new(DemoStore::default()),
        }
    }

    pub fn config(&self) -> &DemoConfig {
        &self.cfg
    }

    pub fn backend_mode(&self) -> &str {
        &self.backend_mode
    }

    pub fn ai_mode(&self) -> &str {
        &self.ai_mode
    }

    pub fn role_identities() -> Vec<DemoRoleIdentity> {
        vec![
            DemoRoleIdentity {
                role: UserRole::DemoResident,
                email: DEMO_RESIDENT_EMAIL.to_string(),
                display_name: "Maya Lin (Demo Resident)".to_string(),
                summary: "Explore local hazard advisories, encrypted household preparedness, and assistance requests.".to_string(),
            },
            DemoRoleIdentity {
                role: UserRole::DemoCoordinator,
                email: DEMO_COORDINATOR_EMAIL.to_string(),
                display_name: "Elena Rostova (Demo Coordinator)".to_string(),
                summary: "Monitor incidents, execute four-agent analysis, approve proposed tasks, and verify completion.".to_string(),
            },
            DemoRoleIdentity {
                role: UserRole::DemoAdministrator,
                email: DEMO_ADMIN_EMAIL.to_string(),
                display_name: "Marcus Vance (Demo Administrator)".to_string(),
                summary: "Inspect sandboxed audit logs, role bindings, data provider health, and AI metrics.".to_string(),
            },
        ]
    }

    pub async fn status(&self) -> DemoEnvironmentStatus {
        let _ = self.cleanup_expired_visitors().await;
        let active_visitors = self.store.lock().await.sandboxes.len();
        DemoEnvironmentStatus {
            enabled: true,
            backend_mode: self.backend_mode.clone(),
            dedicated_demo_oracle_configured: self.dedicated_demo_oracle,
            ai_mode: self.ai_mode.clone(),
            live_ai_allowed: self.cfg.allow_live_ai,
            session_ttl_minutes: self.cfg.session_ttl_minutes,
            actions_quota_per_session: self.cfg.max_actions_per_session,
            active_visitors,
            demo_identities: Self::role_identities(),
        }
    }

    pub fn normalize_demo_role(raw: &str) -> Result<UserRole, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "resident" | "demo_resident" | DEMO_RESIDENT_EMAIL => Ok(UserRole::DemoResident),
            "coordinator" | "demo_coordinator" | DEMO_COORDINATOR_EMAIL => {
                Ok(UserRole::DemoCoordinator)
            }
            "administrator" | "admin" | "demo_administrator" | DEMO_ADMIN_EMAIL => {
                Ok(UserRole::DemoAdministrator)
            }
            _ => Err(AppError::BadRequest(format!(
                "Invalid demo role '{raw}'. Expected demo_resident, demo_coordinator, or demo_administrator"
            ))),
        }
    }

    fn identity_for_role(visitor_id: &str, org_id: &str, role: &UserRole) -> PublicUser {
        let (suffix, email, full_name) = match role {
            UserRole::DemoCoordinator => (
                "coord",
                DEMO_COORDINATOR_EMAIL,
                "Elena Rostova (Demo Coordinator)",
            ),
            UserRole::DemoAdministrator => (
                "admin",
                DEMO_ADMIN_EMAIL,
                "Marcus Vance (Demo Administrator)",
            ),
            _ => ("res", DEMO_RESIDENT_EMAIL, "Maya Lin (Demo Resident)"),
        };
        PublicUser {
            id: format!("demo-{visitor_id}-{suffix}"),
            email: email.to_string(),
            full_name: full_name.to_string(),
            role: role.clone(),
            email_verified: true,
            mfa_enabled: false,
            organisation_id: Some(org_id.to_string()),
        }
    }

    fn initial_steps() -> Vec<DemoScenarioStepView> {
        vec![
            DemoScenarioStepView {
                step_number: 1,
                title: "Synthetic Rainfall Escalates".to_string(),
                actor_role: "Telemetry Sensor (SYN-RG-701)".to_string(),
                required_role: None,
                status: "pending".to_string(),
                summary: "Escalate synthetic precipitation (68.5 mm/hr) and Sector 7 river gauge (4.92 m).".to_string(),
                artifact_ids: vec![],
                completed_at: None,
            },
            DemoScenarioStepView {
                step_number: 2,
                title: "Evidence Agent Validates Observations".to_string(),
                actor_role: "Evidence Agent".to_string(),
                required_role: None,
                status: "pending".to_string(),
                summary: "Reconcile synthetic telemetry provenance, checksums, and freshness windows.".to_string(),
                artifact_ids: vec![],
                completed_at: None,
            },
            DemoScenarioStepView {
                step_number: 3,
                title: "Preparedness Agent Generates Recommendations".to_string(),
                actor_role: "Preparedness Agent".to_string(),
                required_role: None,
                status: "pending".to_string(),
                summary: "Produce household safety checklists and uncertainty-aware informational alert.".to_string(),
                artifact_ids: vec![],
                completed_at: None,
            },
            DemoScenarioStepView {
                step_number: 4,
                title: "Simulated Resident Requests Assistance".to_string(),
                actor_role: "Maya Lin (Resident Demo)".to_string(),
                required_role: Some(UserRole::DemoResident),
                status: "pending".to_string(),
                summary: "Submit an assistance request from resident@demo.rescuemesh.ai inside visitor sandbox.".to_string(),
                artifact_ids: vec![],
                completed_at: None,
            },
            DemoScenarioStepView {
                step_number: 5,
                title: "Coordination Agent Proposes Response Tasks".to_string(),
                actor_role: "Coordination Agent".to_string(),
                required_role: Some(UserRole::DemoCoordinator),
                status: "pending".to_string(),
                summary: "Prioritise requests, check team/shelter availability, and propose human-gated task.".to_string(),
                artifact_ids: vec![],
                completed_at: None,
            },
            DemoScenarioStepView {
                step_number: 6,
                title: "Demo Coordinator Approves Task".to_string(),
                actor_role: "Elena Rostova (Coordinator Demo)".to_string(),
                required_role: Some(UserRole::DemoCoordinator),
                status: "pending".to_string(),
                summary: "Record mandatory human approval decision in isolated TASK_APPROVALS.".to_string(),
                artifact_ids: vec![],
                completed_at: None,
            },
            DemoScenarioStepView {
                step_number: 7,
                title: "Simulated Response Team Completes Task".to_string(),
                actor_role: "Swift-Water Unit SW-B4".to_string(),
                required_role: Some(UserRole::DemoCoordinator),
                status: "pending".to_string(),
                summary: "Simulate field deployment completion and perimeter pump stabilization.".to_string(),
                artifact_ids: vec![],
                completed_at: None,
            },
            DemoScenarioStepView {
                step_number: 8,
                title: "Verification Agent Validates Outcome".to_string(),
                actor_role: "Verification Agent".to_string(),
                required_role: Some(UserRole::DemoCoordinator),
                status: "pending".to_string(),
                summary: "Verify completion notes and evidence attribution; mark task Verified.".to_string(),
                artifact_ids: vec![],
                completed_at: None,
            },
        ]
    }

    async fn check_ip_rate_limit(&self, ip_prefix: &str) -> Result<(), AppError> {
        let now = Utc::now();
        let mut guard = self.store.lock().await;
        let entry = guard
            .ip_rate_windows
            .entry(ip_prefix.to_string())
            .or_insert((now, 0));
        if now - entry.0 >= Duration::minutes(1) {
            *entry = (now, 1);
            return Ok(());
        }
        entry.1 += 1;
        if entry.1 > self.cfg.rate_limit_per_min {
            return Err(AppError::RateLimited(format!(
                "Demo rate limit exceeded ({}/min). Wait a minute before starting or resetting demo sessions.",
                self.cfg.rate_limit_per_min
            )));
        }
        Ok(())
    }

    async fn seed_visitor_sandbox(&self, visitor_id: &str, org_id: &str) -> Result<(), AppError> {
        self.demo_repo
            .ensure_organisation(
                org_id,
                org_id,
                &format!("RescueMesh Demo Sandbox ({visitor_id})"),
                "synthetic_visitor_sandbox",
            )
            .await?;

        for role in [
            UserRole::DemoResident,
            UserRole::DemoCoordinator,
            UserRole::DemoAdministrator,
        ] {
            let identity = Self::identity_for_role(visitor_id, org_id, &role);
            if self
                .demo_repo
                .find_user_by_id(&identity.id)
                .await?
                .is_none()
            {
                self.demo_repo
                    .register_user(CreateUserParams {
                        id: identity.id,
                        email: identity.email,
                        password_hash: "!DEMO_ONE_CLICK_SESSION!".to_string(),
                        full_name: identity.full_name,
                        role,
                        organisation_id: org_id.to_string(),
                        encrypted_profile_pii: None,
                        encrypted_medical_info: None,
                        encrypted_location_pii: None,
                        encryption_key_version: "v1".to_string(),
                        verification_token_hash: sha256_hex(Uuid::new_v4().as_bytes()),
                        verification_expires_at: Utc::now() + Duration::hours(1),
                    })
                    .await?;
            }
        }

        // Realistic synthetic baseline fixtures scoped strictly to visitor's org
        let evt = self
            .demo_repo
            .create_disaster_event(
                org_id,
                &CreateDisasterEventPayload {
                    code: format!("DEMO-{}-01", visitor_id[..4].to_ascii_uppercase()),
                    title: "Synthetic Levee Seepage — Sector 7 Bridge".to_string(),
                    hazard_type: "flood".to_string(),
                    sector: "Sector 7 — Riverfront".to_string(),
                    severity: "High".to_string(),
                    status: Some("active".to_string()),
                    is_synthetic: Some(true),
                },
            )
            .await?;

        self.demo_repo
            .create_disaster_event(
                org_id,
                &CreateDisasterEventPayload {
                    code: format!("DEMO-{}-02", visitor_id[..4].to_ascii_uppercase()),
                    title: "Synthetic Substation Surge — Sector 4 East".to_string(),
                    hazard_type: "infrastructure".to_string(),
                    sector: "Sector 4 — East".to_string(),
                    severity: "Advisory".to_string(),
                    status: Some("monitoring".to_string()),
                    is_synthetic: Some(true),
                },
            )
            .await?;

        let _ = self
            .demo_repo
            .insert_weather_observation(
                org_id,
                "SYN-RG-701",
                "Sector 7 — Riverfront",
                24.5,
                15.2,
                28.0,
                "NE",
            )
            .await?;

        let _ = self
            .demo_repo
            .create_risk_zone(
                org_id,
                &CreateRiskZonePayload {
                    zone_code: "RZ-DEMO-7".to_string(),
                    sector: "Sector 7 — Riverfront".to_string(),
                    severity: "Critical".to_string(),
                    geojson_boundary: serde_json::json!({
                        "type": "Polygon",
                        "coordinates": [[[78.46, 17.39], [78.49, 17.39], [78.49, 17.42], [78.46, 17.42], [78.46, 17.39]]]
                    }),
                    disaster_event_id: Some(evt.id.clone()),
                },
            )
            .await?;

        let _ = self
            .demo_repo
            .create_shelter(
                org_id,
                &CreateShelterPayload {
                    code: format!("SH-{}-01", visitor_id[..4].to_ascii_uppercase()),
                    name: "North Ridge High School (Synthetic)".to_string(),
                    sector: "Sector 7".to_string(),
                    latitude: 17.414,
                    longitude: 78.482,
                    available_beds: 142,
                    total_beds: 220,
                    accessibility_notes: Some("Wheelchair Step-Free • Backup Power".to_string()),
                    status: "Open".to_string(),
                },
            )
            .await?;

        let _ = self
            .demo_repo
            .create_team(
                org_id,
                &CreateResponseTeamPayload {
                    team_code: format!("SW-{}", visitor_id[..4].to_ascii_uppercase()),
                    team_name: "Swift-Water Unit B4 (Demo)".to_string(),
                    capability: "flood_rescue".to_string(),
                    readiness_status: "ready".to_string(),
                },
            )
            .await?;

        let _ = self
            .demo_repo
            .create_resource(
                org_id,
                &CreateResourcePayload {
                    resource_code: format!("PUMP-{}", visitor_id[..4].to_ascii_uppercase()),
                    resource_type: "High-Capacity Flood Pumps".to_string(),
                    quantity_available: 6,
                    location_sector: "Sector 7".to_string(),
                    status: "available".to_string(),
                },
            )
            .await?;

        let admin_actor = Self::identity_for_role(visitor_id, org_id, &UserRole::DemoAdministrator);
        let _ = self
            .demo_repo
            .create_alert(
                org_id,
                &admin_actor.id,
                &CreateAlertPayload {
                    disaster_event_id: evt.id.clone(),
                    title: "Synthetic Baseline Flood Watch — Sector 7".to_string(),
                    body: "Informational demonstration watch seeded for Sector 7 basin."
                        .to_string(),
                    severity: "Advisory".to_string(),
                    expires_at: None,
                },
            )
            .await?;

        let res_actor = Self::identity_for_role(visitor_id, org_id, &UserRole::DemoResident);
        let _ = self
            .demo_repo
            .upsert_preparedness_plan(
                org_id,
                &res_actor.id,
                &UpsertPreparednessPlanPayload {
                    household_size: 2,
                    checklist: vec![
                        PreparednessChecklistItem {
                            id: "demo-c1".to_string(),
                            label: "72-hour potable water reserve & medications".to_string(),
                            completed: true,
                            category: "supplies".to_string(),
                        },
                        PreparednessChecklistItem {
                            id: "demo-c2".to_string(),
                            label: "Verified route to North Ridge High School shelter".to_string(),
                            completed: false,
                            category: "evacuation".to_string(),
                        },
                    ],
                },
            )
            .await?;

        Ok(())
    }

    pub async fn create_or_switch_session(
        &self,
        ip_prefix: &str,
        existing_raw_token: Option<&str>,
        role_raw: &str,
        reset_visitor: bool,
    ) -> Result<DemoSessionResponse, AppError> {
        self.check_ip_rate_limit(ip_prefix).await?;
        let role = Self::normalize_demo_role(role_raw)?;
        let _ = self.cleanup_expired_visitors().await;

        let now = Utc::now();
        let existing_visitor_id = if !reset_visitor {
            if let Some(tok) = existing_raw_token {
                let hash = sha256_hex(tok.as_bytes());
                let guard = self.store.lock().await;
                guard
                    .sessions_by_hash
                    .get(&hash)
                    .filter(|s| s.expires_at > now)
                    .map(|s| s.visitor_id.clone())
            } else {
                None
            }
        } else {
            None
        };

        let (visitor_id, org_id, needs_seed) = if let Some(vid) = existing_visitor_id {
            let guard = self.store.lock().await;
            if let Some(sb) = guard.sandboxes.get(&vid) {
                (sb.visitor_id.clone(), sb.organisation_id.clone(), false)
            } else {
                let new_vid = Uuid::new_v4().simple().to_string()[..12].to_string();
                let new_org = format!("demo-v-{new_vid}");
                (new_vid, new_org, true)
            }
        } else {
            let count = self.store.lock().await.sandboxes.len();
            if count >= self.cfg.max_concurrent_visitors {
                return Err(AppError::RateLimited(
                    "Maximum active demonstration sandboxes reached; try again shortly".to_string(),
                ));
            }
            let new_vid = Uuid::new_v4().simple().to_string()[..12].to_string();
            let new_org = format!("demo-v-{new_vid}");
            (new_vid, new_org, true)
        };

        if needs_seed {
            self.seed_visitor_sandbox(&visitor_id, &org_id).await?;
        }

        let expires_at = now + Duration::minutes(self.cfg.session_ttl_minutes);
        let (raw_token, token_hash) = generate_opaque_token("rm_demo_");
        let (csrf_secret, _) = generate_opaque_token("rm_dcsrf_");
        let session_id = Uuid::new_v4().to_string();

        let actions_used = {
            let mut guard = self.store.lock().await;
            let actions_used = {
                let sb = guard
                    .sandboxes
                    .entry(visitor_id.clone())
                    .or_insert_with(|| VisitorSandboxState {
                        visitor_id: visitor_id.clone(),
                        organisation_id: org_id.clone(),
                        active_role: role.clone(),
                        expires_at,
                        actions_used: 0,
                        latest_run_id: None,
                        latest_task_id: None,
                        latest_request_id: None,
                        latest_evidence_ids: Vec::new(),
                        steps: Self::initial_steps(),
                    });
                sb.active_role = role.clone();
                sb.expires_at = expires_at;
                sb.actions_used
            };
            guard.sessions_by_hash.insert(
                token_hash,
                DemoSessionEntry {
                    session_id,
                    visitor_id: visitor_id.clone(),
                    role: role.clone(),
                    csrf_secret: csrf_secret.clone(),
                    expires_at,
                },
            );
            actions_used
        };

        let user = Self::identity_for_role(&visitor_id, &org_id, &role);
        let _ = self
            .demo_repo
            .record_auth_event(
                Some(&user.id),
                Some(&org_id),
                "demo_session_issued",
                "success",
                Some(ip_prefix),
                &format!(
                    "Issued short-lived restricted demo session for {}",
                    user.email
                ),
            )
            .await;

        Ok(DemoSessionResponse {
            session_token: raw_token,
            csrf_token: csrf_secret,
            user,
            visitor_id,
            expires_at: expires_at.to_rfc3339(),
            ttl_minutes: self.cfg.session_ttl_minutes,
            backend_mode: self.backend_mode.clone(),
            ai_mode: self.ai_mode.clone(),
            actions_used,
            actions_quota: self.cfg.max_actions_per_session,
        })
    }

    pub async fn login_with_demo_password(
        &self,
        ip_prefix: &str,
        email: &str,
        password: &str,
        existing_raw_token: Option<&str>,
    ) -> Result<DemoSessionResponse, AppError> {
        let normalized_email = email.trim().to_ascii_lowercase();
        let rate_key = format!("demo-pwd:{ip_prefix}:{normalized_email}");
        self.password_limiter
            .check_allowed(&rate_key, Utc::now())
            .await?;

        let Some(ref expected) = self.cfg.password_seed else {
            return Err(AppError::Forbidden(
                "Password login for demo accounts is disabled; use one-click Explore Demo access."
                    .to_string(),
            ));
        };

        if !constant_time_eq(expected, password) {
            self.password_limiter
                .record_failure(&rate_key, Utc::now())
                .await;
            return Err(AppError::Unauthorized(
                "Invalid demo credentials".to_string(),
            ));
        }

        let role = Self::normalize_demo_role(&normalized_email)?;
        self.password_limiter.clear(&rate_key).await;
        self.create_or_switch_session(ip_prefix, existing_raw_token, role.as_str(), false)
            .await
    }

    pub async fn authenticate_session(
        &self,
        raw_token: &str,
    ) -> Result<DemoActiveSession, AppError> {
        if !raw_token.starts_with("rm_demo_") {
            return Err(AppError::Unauthorized(
                "Not a demonstration session token".to_string(),
            ));
        }
        let hash = sha256_hex(raw_token.as_bytes());
        let now = Utc::now();

        let (entry, org_id, actions_used, sb_expires) = {
            let guard = self.store.lock().await;
            let Some(entry) = guard.sessions_by_hash.get(&hash).cloned() else {
                return Err(AppError::Unauthorized(
                    "Demonstration session not found or expired".to_string(),
                ));
            };
            let Some(sb) = guard.sandboxes.get(&entry.visitor_id) else {
                return Err(AppError::Unauthorized(
                    "Demonstration visitor sandbox has expired".to_string(),
                ));
            };
            (
                entry,
                sb.organisation_id.clone(),
                sb.actions_used,
                sb.expires_at,
            )
        };

        if entry.expires_at <= now || sb_expires <= now {
            let _ = self.cleanup_expired_visitors().await;
            return Err(AppError::Unauthorized(
                "Demonstration session expired; start a fresh Explore Demo session".to_string(),
            ));
        }

        let user = Self::identity_for_role(&entry.visitor_id, &org_id, &entry.role);
        Ok(DemoActiveSession {
            session_id: entry.session_id,
            visitor_id: entry.visitor_id,
            organisation_id: org_id,
            user,
            csrf_secret: entry.csrf_secret,
            expires_at: entry.expires_at,
            actions_used,
            actions_quota: self.cfg.max_actions_per_session,
        })
    }

    pub async fn revoke_session(&self, raw_token: &str) {
        let hash = sha256_hex(raw_token.as_bytes());
        self.store.lock().await.sessions_by_hash.remove(&hash);
    }

    pub async fn force_expire_visitor_for_test(&self, visitor_id: &str) {
        let past = Utc::now() - Duration::minutes(1);
        let mut guard = self.store.lock().await;
        if let Some(sb) = guard.sandboxes.get_mut(visitor_id) {
            sb.expires_at = past;
        }
        for s in guard.sessions_by_hash.values_mut() {
            if s.visitor_id == visitor_id {
                s.expires_at = past;
            }
        }
    }

    pub async fn cleanup_expired_visitors(&self) -> usize {
        let now = Utc::now();
        let expired: Vec<(String, String)> = {
            let mut guard = self.store.lock().await;
            let expired_ids: Vec<(String, String)> = guard
                .sandboxes
                .iter()
                .filter(|(_, sb)| sb.expires_at <= now)
                .map(|(vid, sb)| (vid.clone(), sb.organisation_id.clone()))
                .collect();
            for (vid, _) in &expired_ids {
                guard.sandboxes.remove(vid);
            }
            let active_vids: HashSet<String> = guard.sandboxes.keys().cloned().collect();
            guard
                .sessions_by_hash
                .retain(|_, s| s.expires_at > now && active_vids.contains(&s.visitor_id));
            guard
                .ip_rate_windows
                .retain(|_, (ts, _)| now - *ts < Duration::minutes(5));
            expired_ids
        };

        for (_, org_id) in &expired {
            let _ = self.demo_repo.purge_organisation(org_id).await;
        }
        expired.len()
    }

    pub async fn increment_action_quota(&self, visitor_id: &str) -> Result<(u32, u32), AppError> {
        let mut guard = self.store.lock().await;
        let sb = guard
            .sandboxes
            .get_mut(visitor_id)
            .ok_or_else(|| AppError::Unauthorized("Demo sandbox expired".to_string()))?;
        if sb.actions_used >= self.cfg.max_actions_per_session {
            return Err(AppError::RateLimited(format!(
                "Demo session quota ({} actions) reached. Reset or start a fresh demo session.",
                self.cfg.max_actions_per_session
            )));
        }
        sb.actions_used += 1;
        Ok((sb.actions_used, self.cfg.max_actions_per_session))
    }

    pub async fn scenario_state(&self, session: Option<&DemoActiveSession>) -> DemoScenarioState {
        if let Some(sess) = session {
            let guard = self.store.lock().await;
            if let Some(sb) = guard.sandboxes.get(&sess.visitor_id) {
                let completed_count =
                    sb.steps.iter().filter(|s| s.status == "completed").count() as u8;
                return DemoScenarioState {
                    visitor_id: Some(sb.visitor_id.clone()),
                    organisation_id: Some(sb.organisation_id.clone()),
                    active_role: Some(sess.user.role.clone()),
                    active_email: Some(sess.user.email.clone()),
                    expires_at: Some(sb.expires_at.to_rfc3339()),
                    actions_used: sb.actions_used,
                    actions_quota: self.cfg.max_actions_per_session,
                    backend_mode: self.backend_mode.clone(),
                    ai_mode: self.ai_mode.clone(),
                    current_step: completed_count,
                    latest_run_id: sb.latest_run_id.clone(),
                    latest_task_id: sb.latest_task_id.clone(),
                    latest_request_id: sb.latest_request_id.clone(),
                    steps: sb.steps.clone(),
                };
            }
        }
        DemoScenarioState {
            visitor_id: None,
            organisation_id: None,
            active_role: None,
            active_email: None,
            expires_at: None,
            actions_used: 0,
            actions_quota: self.cfg.max_actions_per_session,
            backend_mode: self.backend_mode.clone(),
            ai_mode: self.ai_mode.clone(),
            current_step: 0,
            latest_run_id: None,
            latest_task_id: None,
            latest_request_id: None,
            steps: Self::initial_steps(),
        }
    }

    pub async fn reset_scenario(
        &self,
        session: &DemoActiveSession,
    ) -> Result<DemoScenarioState, AppError> {
        self.increment_action_quota(&session.visitor_id).await?;
        self.demo_repo
            .purge_organisation(&session.organisation_id)
            .await?;
        self.seed_visitor_sandbox(&session.visitor_id, &session.organisation_id)
            .await?;

        {
            let mut guard = self.store.lock().await;
            if let Some(sb) = guard.sandboxes.get_mut(&session.visitor_id) {
                sb.latest_run_id = None;
                sb.latest_task_id = None;
                sb.latest_request_id = None;
                sb.latest_evidence_ids.clear();
                sb.steps = Self::initial_steps();
            }
        }
        Ok(self.scenario_state(Some(session)).await)
    }

    pub async fn execute_scenario_step(
        &self,
        session: &DemoActiveSession,
        requested_step: Option<u8>,
    ) -> Result<DemoScenarioState, AppError> {
        self.increment_action_quota(&session.visitor_id).await?;
        let org_id = &session.organisation_id;

        let (step_num, sb_snapshot) = {
            let guard = self.store.lock().await;
            let sb = guard
                .sandboxes
                .get(&session.visitor_id)
                .ok_or_else(|| AppError::Unauthorized("Demo sandbox expired".to_string()))?;
            let next_step = match requested_step {
                Some(n) if (1..=8).contains(&n) => n,
                Some(n) => {
                    return Err(AppError::BadRequest(format!(
                        "Scenario step must be between 1 and 8 (got {n})"
                    )));
                }
                None => sb
                    .steps
                    .iter()
                    .find(|s| s.status != "completed")
                    .map(|s| s.step_number)
                    .unwrap_or(8),
            };
            if next_step > 1 {
                let prev_done = sb
                    .steps
                    .get((next_step - 2) as usize)
                    .is_some_and(|s| s.status == "completed");
                if !prev_done {
                    return Err(AppError::BadRequest(format!(
                        "Execute Step {} before Step {}",
                        next_step - 1,
                        next_step
                    )));
                }
            }
            (next_step, sb.clone())
        };

        let mut new_run_id = sb_snapshot.latest_run_id.clone();
        let mut new_task_id = sb_snapshot.latest_task_id.clone();
        let mut new_req_id = sb_snapshot.latest_request_id.clone();
        let mut new_ev_ids = sb_snapshot.latest_evidence_ids.clone();

        let (summary, artifacts): (String, Vec<String>) = match step_num {
            1 => {
                let wx = self
                    .demo_repo
                    .insert_weather_observation(
                        org_id,
                        "SYN-RG-701",
                        "Sector 7 — Riverfront",
                        68.5,
                        14.1,
                        42.0,
                        "NNE",
                    )
                    .await?;
                let sensor = self
                    .demo_repo
                    .insert_sensor_reading(
                        org_id,
                        &IotSensorIngestPayload {
                            sensor_code: "SYN-WL-701".to_string(),
                            sector: "Sector 7 — Riverfront".to_string(),
                            metric_name: "water_level_m".to_string(),
                            metric_value: 4.92,
                            unit: "m".to_string(),
                            observed_at_utc: Utc::now().to_rfc3339(),
                            disaster_event_id: None,
                        },
                    )
                    .await?;
                (
                    format!(
                        "Synthetic rainfall escalated to 68.5 mm/hr (weather {}) and river gauge SYN-WL-701 hit 4.92 m (sensor {}).",
                        wx.id, sensor.id
                    ),
                    vec![wx.id, sensor.id],
                )
            }
            2 => {
                let now = Utc::now();
                let ts = now.to_rfc3339();
                let evt_id = self
                    .demo_repo
                    .list_disaster_events(org_id)
                    .await?
                    .into_iter()
                    .next()
                    .map(|e| e.id);
                let p1 = serde_json::json!({ "severity": "High", "rainfall_mm_hr": 68.5, "synthetic": true });
                let p2 = serde_json::json!({ "severity": "High", "water_level_m": 4.92, "synthetic": true });
                let raw_records = vec![
                    NormalizedEvidenceRecord {
                        id: format!("ev-syn-meteo-{}", Uuid::new_v4().simple()),
                        organisation_id: org_id.to_string(),
                        disaster_event_id: evt_id.clone(),
                        source_id: format!("src-{org_id}-open-meteo"),
                        source_code: "OPEN_METEO".to_string(),
                        source_url: "synthetic://demo/open-meteo/sector-7".to_string(),
                        observed_at: ts.clone(),
                        ingested_at: ts.clone(),
                        geographic_scope: "Sector 7 — Riverfront".to_string(),
                        measurement_units: "mm/hr".to_string(),
                        quality_state: EvidenceQualityState::Synthetic,
                        verification_status: EvidenceVerificationStatus::Verified,
                        content_checksum: sha256_hex(p1.to_string().as_bytes()),
                        confidence_pct: 91.0,
                        summary: "Synthetic Meteorological Feed: 68.5 mm/hr rainfall over Sector 7.".to_string(),
                        normalized_payload_json: p1,
                        freshness_seconds: 5,
                    },
                    NormalizedEvidenceRecord {
                        id: format!("ev-syn-gauge-{}", Uuid::new_v4().simple()),
                        organisation_id: org_id.to_string(),
                        disaster_event_id: evt_id.clone(),
                        source_id: format!("src-{org_id}-usgs-water"),
                        source_code: "USGS_WATER".to_string(),
                        source_url: "synthetic://demo/gauge/syn-wl-701".to_string(),
                        observed_at: ts.clone(),
                        ingested_at: ts,
                        geographic_scope: "Sector 7 — Riverfront".to_string(),
                        measurement_units: "m".to_string(),
                        quality_state: EvidenceQualityState::Synthetic,
                        verification_status: EvidenceVerificationStatus::Verified,
                        content_checksum: sha256_hex(p2.to_string().as_bytes()),
                        confidence_pct: 93.0,
                        summary: "Synthetic River Gauge SYN-WL-701: stage 4.92 m (0.08 m below levee freeboard).".to_string(),
                        normalized_payload_json: p2,
                        freshness_seconds: 5,
                    },
                ];
                self.demo_repo.upsert_evidence_records(&raw_records).await?;
                let (ev_out, _, ev_model): (EvidenceAgentOutput, _, String) = EvidenceAgent::run(
                    &self.demo_orchestrator.gateway,
                    "Sector 7 — Riverfront",
                    raw_records,
                )
                .await;
                let (run, _, _) = self
                    .demo_repo
                    .enqueue_agent_run_and_job(
                        org_id,
                        evt_id.as_deref(),
                        &format!("demo-step2-{}", Uuid::new_v4()),
                        "demo_scenario_evidence",
                        &serde_json::json!({ "sector": "Sector 7", "synthetic": true }),
                        120,
                    )
                    .await?;
                self.demo_repo
                    .record_agent_event(
                        &run.id,
                        "evidence",
                        1,
                        "completed",
                        &serde_json::json!({
                            "decision_summary": ev_out.decision_summary,
                            "model_used": ev_model,
                            "evidence_count": ev_out.source_ids.len(),
                        }),
                        ev_out.confidence_pct,
                    )
                    .await?;
                self.demo_repo
                    .record_ai_provider_log(
                        &run.id,
                        "rule_engine",
                        "deterministic-demo-v1",
                        14,
                        0,
                        0,
                        0,
                        "success",
                        None,
                    )
                    .await?;
                self.demo_repo
                    .update_agent_run_state(
                        &run.id,
                        "running",
                        "evidence_validated",
                        14,
                        None,
                        false,
                    )
                    .await?;

                new_run_id = Some(run.id.clone());
                new_ev_ids = ev_out.source_ids.clone();
                (
                    format!(
                        "Evidence Agent validated {} synthetic observations (confidence {:.0}%) under run {}.",
                        ev_out.source_ids.len(),
                        ev_out.confidence_pct,
                        run.trace_id
                    ),
                    vec![run.id],
                )
            }
            3 => {
                let run_id = sb_snapshot.latest_run_id.clone().ok_or_else(|| {
                    AppError::BadRequest(
                        "Run Step 2 before Preparedness Agent (Step 3)".to_string(),
                    )
                })?;
                let evidence = self.demo_repo.list_evidence_records(org_id, 10).await?;
                let (ev_out, _, _) = EvidenceAgent::run(
                    &self.demo_orchestrator.gateway,
                    "Sector 7 — Riverfront",
                    evidence,
                )
                .await;
                let shelters = self.demo_repo.list_shelters(org_id).await?;
                let (prep, _, prep_model): (PreparednessAgentOutput, _, String) =
                    PreparednessAgent::run(&self.demo_orchestrator.gateway, &ev_out, &shelters)
                        .await;
                if let Some(ev) = self.demo_repo.list_disaster_events(org_id).await?.first() {
                    let _ = self
                        .demo_repo
                        .create_alert(
                            org_id,
                            &session.user.id,
                            &CreateAlertPayload {
                                disaster_event_id: ev.id.clone(),
                                title: "Preparedness Guidance (Synthetic Demo) — Sector 7 Lowlands"
                                    .to_string(),
                                body: format!(
                                    "{} {} Official evacuation order issued: {}.",
                                    prep.headline,
                                    prep.uncertainty_note,
                                    prep.is_official_evacuation_order
                                ),
                                severity: "High".to_string(),
                                expires_at: None,
                            },
                        )
                        .await?;
                }
                self.demo_repo
                    .record_agent_event(
                        &run_id,
                        "preparedness",
                        2,
                        "completed",
                        &serde_json::json!({
                            "headline": prep.headline,
                            "safety_actions": prep.safety_actions,
                            "uncertainty_note": prep.uncertainty_note,
                            "is_official_evacuation_order": prep.is_official_evacuation_order,
                            "model_used": prep_model,
                        }),
                        ev_out.confidence_pct,
                    )
                    .await?;
                self.demo_repo
                    .update_agent_run_state(
                        &run_id,
                        "running",
                        "preparedness_ready",
                        26,
                        None,
                        false,
                    )
                    .await?;
                (
                    format!(
                        "Preparedness Agent generated {} household safety actions with explicit uncertainty & advisory banner.",
                        prep.safety_actions.len()
                    ),
                    vec![run_id],
                )
            }
            4 => {
                require_permission(&session.user.role, Permission::AssistanceCreate)?;
                let res_actor =
                    Self::identity_for_role(&session.visitor_id, org_id, &UserRole::DemoResident);
                let resp = self
                    .demo_repo
                    .create_assistance_request(
                        &res_actor,
                        org_id,
                        "Mobility / Evacuation Transport".to_string(),
                        serde_json::json!({
                            "synthetic_resident": DEMO_RESIDENT_EMAIL,
                            "notes": "Scenario Step 4: Two elderly residents at Sector 7 require high-clearance transport.",
                        })
                        .to_string(),
                    )
                    .await?;
                new_req_id = Some(resp.request_id.clone());
                (
                    format!(
                        "Simulated resident ({DEMO_RESIDENT_EMAIL}) submitted isolated request {} (queued).",
                        resp.request_id
                    ),
                    vec![resp.request_id],
                )
            }
            5 => {
                require_permission(&session.user.role, Permission::AgentRunManage)?;
                let run_id = sb_snapshot
                    .latest_run_id
                    .clone()
                    .ok_or_else(|| AppError::BadRequest("Missing Step 2 run_id".to_string()))?;
                let reqs: Vec<AssistanceRequestSummary> =
                    self.demo_repo.list_assistance_requests(org_id).await?;
                let teams = self.demo_repo.list_teams(org_id).await?;
                let resources = self.demo_repo.list_resources(org_id).await?;
                let evidence = self.demo_repo.list_evidence_records(org_id, 10).await?;
                let (ev_out, _, _) = EvidenceAgent::run(
                    &self.demo_orchestrator.gateway,
                    "Sector 7 — Riverfront",
                    evidence,
                )
                .await;
                let (coord_out, _, coord_model): (CoordinationAgentOutput, _, String) =
                    CoordinationAgent::run(
                        &self.demo_orchestrator.gateway,
                        &ev_out,
                        &reqs,
                        &teams,
                        &resources,
                    )
                    .await;
                let first_prop = coord_out.proposed_tasks.first();
                let title = first_prop
                    .map(|t| t.title.clone())
                    .unwrap_or_else(|| "Deploy Swift-Water Unit SW-B4 to Sector 7".to_string());
                let desc = first_prop
                    .map(|t| t.description.clone())
                    .unwrap_or_else(|| {
                        "Assist Sector 7 residents & reinforce levee pumps.".to_string()
                    });
                let priority = first_prop
                    .map(|t| t.priority.clone())
                    .unwrap_or_else(|| "High".to_string());

                let created = self
                    .demo_repo
                    .create_proposed_task(org_id, None, None, &title, &desc, &priority)
                    .await?;
                self.demo_repo
                    .record_agent_event(
                        &run_id,
                        "coordination",
                        3,
                        "awaiting_human_approval",
                        &serde_json::json!({
                            "decision_summary": coord_out.decision_summary,
                            "proposed_task_id": created.id,
                            "requires_human_approval": true,
                            "model_used": coord_model,
                        }),
                        ev_out.confidence_pct,
                    )
                    .await?;
                self.demo_repo
                    .update_agent_run_state(
                        &run_id,
                        "awaiting_human_approval",
                        "human_approval_gate",
                        41,
                        None,
                        false,
                    )
                    .await?;
                new_task_id = Some(created.id.clone());
                (
                    format!(
                        "Coordination Agent proposed task '{}' ({}), paused at human approval gate.",
                        created.title, created.id
                    ),
                    vec![created.id],
                )
            }
            6 => {
                require_permission(&session.user.role, Permission::ProposalsDecide)?;
                let task_id = sb_snapshot.latest_task_id.clone().ok_or_else(|| {
                    AppError::BadRequest("Run Step 5 before approving task (Step 6)".to_string())
                })?;
                let approved: ProposalRecord = self
                    .demo_repo
                    .decide_proposal(org_id, task_id.clone(), &session.user, "approved")
                    .await?;
                (
                    format!(
                        "Demo coordinator ({}) approved task {} in sandboxed TASK_APPROVALS.",
                        session.user.email, approved.id
                    ),
                    vec![approved.id],
                )
            }
            7 => {
                require_permission(&session.user.role, Permission::OperationsManage)?;
                let task_id = sb_snapshot.latest_task_id.clone().ok_or_else(|| {
                    AppError::BadRequest("Run Step 6 before field completion (Step 7)".to_string())
                })?;
                let completed = self
                    .demo_repo
                    .complete_proposed_task(
                        org_id,
                        &task_id,
                        &session.user,
                        "Swift-Water Unit SW-B4 deployed mobile pumps and evacuated synthetic household cleanly.",
                    )
                    .await?;
                (
                    format!(
                        "Simulated response team completed approved task {} with field telemetry notes.",
                        completed.id
                    ),
                    vec![completed.id],
                )
            }
            8 => {
                require_permission(&session.user.role, Permission::VerificationDecide)?;
                let task_id = sb_snapshot.latest_task_id.clone().ok_or_else(|| {
                    AppError::BadRequest(
                        "Run Step 7 before Verification Agent (Step 8)".to_string(),
                    )
                })?;
                let evidence = self.demo_repo.list_evidence_records(org_id, 10).await?;
                let evidence_ids: Vec<String> = evidence.iter().map(|e| e.id.clone()).collect();
                let (ev_out, _, _) = EvidenceAgent::run(
                    &self.demo_orchestrator.gateway,
                    "Sector 7 — Riverfront",
                    evidence,
                )
                .await;
                let approved = self.demo_repo.has_task_approval(org_id, &task_id).await?;
                let (verification, _, ver_model) = VerificationAgent::run(
                    &self.demo_orchestrator.gateway,
                    &ev_out,
                    &TaskVerificationInput {
                        task_id: task_id.clone(),
                        human_approval_recorded: approved,
                        completion_notes: "Swift-Water Unit SW-B4 completed flood barrier and evacuated Sector 7 resident safely.".to_string(),
                        supplied_evidence_ids: evidence_ids,
                        has_resource_conflicts: false,
                    },
                )
                .await;
                let rec = self
                    .demo_repo
                    .record_verification(
                        org_id,
                        Some(&task_id),
                        "verification_agent",
                        verification.outcome,
                        verification.confidence_pct,
                        &verification.decision_summary,
                        &verification.follow_up_recommendations,
                    )
                    .await?;
                if let Some(ref run_id) = sb_snapshot.latest_run_id {
                    self.demo_repo
                        .record_agent_event(
                            run_id,
                            "verification",
                            4,
                            "completed",
                            &serde_json::json!({
                                "decision_summary": verification.decision_summary,
                                "outcome": verification.outcome.as_str(),
                                "model_used": ver_model,
                            }),
                            verification.confidence_pct,
                        )
                        .await?;
                    self.demo_repo
                        .update_agent_run_state(run_id, "completed", "verified", 58, None, true)
                        .await?;
                }
                let outcome_label = match verification.outcome {
                    VerificationOutcome::Verified => "Verified",
                    VerificationOutcome::Unresolved => "Unresolved",
                    VerificationOutcome::Failed => "Failed",
                };
                (
                    format!(
                        "Verification Agent marked task {} as '{}' (confidence {:.0}%).",
                        task_id, outcome_label, rec.confidence_pct
                    ),
                    vec![rec.id],
                )
            }
            _ => unreachable!(),
        };

        let done_ts = Utc::now().to_rfc3339();
        {
            let mut guard = self.store.lock().await;
            if let Some(sb) = guard.sandboxes.get_mut(&session.visitor_id) {
                sb.latest_run_id = new_run_id;
                sb.latest_task_id = new_task_id;
                sb.latest_request_id = new_req_id;
                sb.latest_evidence_ids = new_ev_ids;
                if let Some(step) = sb.steps.get_mut((step_num - 1) as usize) {
                    step.status = "completed".to_string();
                    step.summary = summary;
                    step.artifact_ids = artifacts;
                    step.completed_at = Some(done_ts);
                }
            }
        }

        Ok(self.scenario_state(Some(session)).await)
    }

    pub async fn default_run_sync_in_demo(
        &self,
        session: &DemoActiveSession,
        sector: &str,
        idempotency_key: &str,
    ) -> Result<AgentRunSummary, AppError> {
        self.increment_action_quota(&session.visitor_id).await?;
        let (run, _, created) = self
            .demo_orchestrator
            .enqueue_workflow(
                self.demo_repo.as_ref(),
                &session.organisation_id,
                &rescuemesh_domain::StartAgentRunPayload {
                    disaster_event_id: None,
                    sector: sector.to_string(),
                    latitude: Some(17.4065),
                    longitude: Some(78.4772),
                    idempotency_key: Some(idempotency_key.to_string()),
                    trigger_live_ingestion: Some(false),
                },
            )
            .await?;
        if created {
            if let Ok(Some(res)) = self
                .demo_orchestrator
                .process_next_job(self.demo_repo.as_ref(), "demo-sync", None)
                .await
            {
                return Ok(res.run);
            }
        }
        Ok(run)
    }
}
