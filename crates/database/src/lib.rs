use chrono::{DateTime, SecondsFormat, Utc};
use oracle::Connection;
use rescuemesh_domain::{
    AppError, AssistanceResponse, AuditLogRecord, DatabaseHealth, IncidentRecord, ProposalRecord,
    PublicUser, ShelterRecord, UserRole,
};
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct OracleConfig {
    pub user: Option<String>,
    pub password: Option<String>,
    pub connect_string: Option<String>,
    pub tns_admin: Option<String>,
    pub pool_max: u32,
}

impl OracleConfig {
    pub fn is_configured(&self) -> bool {
        self.user.as_ref().is_some_and(|s| !s.is_empty())
            && self.password.as_ref().is_some_and(|s| !s.is_empty())
            && self.connect_string.as_ref().is_some_and(|s| !s.is_empty())
    }
}

#[derive(Clone)]
pub struct OracleRepository {
    config: OracleConfig,
}

#[derive(Debug)]
pub struct StoredUserRecord {
    pub id: String,
    pub email: String,
    pub full_name: String,
    pub password_hash: String,
    pub role: UserRole,
    pub is_active: bool,
}

impl OracleRepository {
    pub fn new(config: OracleConfig) -> Self {
        if let Some(tns_admin) = config.tns_admin.as_deref().filter(|s| !s.is_empty()) {
            std::env::set_var("TNS_ADMIN", tns_admin);
        }
        Self { config }
    }

    pub fn is_configured(&self) -> bool {
        self.config.is_configured()
    }

    pub async fn run_blocking<F, T>(&self, task: F) -> Result<T, AppError>
    where
        F: FnOnce(&Connection) -> Result<T, AppError> + Send + 'static,
        T: Send + 'static,
    {
        if !self.config.is_configured() {
            return Err(AppError::DependencyUnavailable(
                "Oracle Autonomous AI Database credentials are not configured (set ORACLE_USER, ORACLE_PASSWORD, ORACLE_CONNECT_STRING)."
                    .to_string(),
            ));
        }

        let user = self.config.user.clone().unwrap_or_default();
        let password = self.config.password.clone().unwrap_or_default();
        let dsn = self.config.connect_string.clone().unwrap_or_default();

        tokio::task::spawn_blocking(move || {
            let conn = Connection::connect(&user, &password, &dsn).map_err(|e| {
                AppError::DependencyUnavailable(format!("Oracle connect failed: {e}"))
            })?;
            task(&conn)
        })
        .await
        .map_err(|e| AppError::Internal(format!("Database blocking task failed: {e}")))?
    }

    pub async fn ping(&self) -> DatabaseHealth {
        if !self.is_configured() {
            return DatabaseHealth {
                connected: false,
                driver: "oracle (ODPI-C)",
                status: "unconfigured".to_string(),
                detail: "Oracle credentials not configured; running in development state"
                    .to_string(),
            };
        }

        match self
            .run_blocking(|conn| {
                let mut rows = conn
                    .query("SELECT 1 FROM DUAL", &[])
                    .map_err(|e| AppError::DependencyUnavailable(e.to_string()))?;
                if rows.next().is_some() {
                    Ok(())
                } else {
                    Err(AppError::DependencyUnavailable(
                        "Oracle health query returned no rows".to_string(),
                    ))
                }
            })
            .await
        {
            Ok(()) => DatabaseHealth {
                connected: true,
                driver: "oracle (ODPI-C)",
                status: "operational".to_string(),
                detail: "Oracle Autonomous AI Database query succeeded".to_string(),
            },
            Err(err) => DatabaseHealth {
                connected: false,
                driver: "oracle (ODPI-C)",
                status: "unavailable".to_string(),
                detail: err.to_string(),
            },
        }
    }

    pub async fn find_user_by_email(
        &self,
        email: String,
    ) -> Result<Option<StoredUserRecord>, AppError> {
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, email, full_name, password_hash, role, is_active FROM rm_users WHERE email = :1",
                    &[&email],
                )
                .map_err(|e| AppError::DependencyUnavailable(e.to_string()))?;

            match rows.next() {
                Some(Ok(row)) => {
                    let role_raw: String = row.get(4).map_err(|e| AppError::Internal(e.to_string()))?;
                    let role = UserRole::from_db(&role_raw)
                        .ok_or_else(|| AppError::Internal("Unknown role stored in rm_users".to_string()))?;
                    let active: i32 = row.get(5).unwrap_or(0);
                    Ok(Some(StoredUserRecord {
                        id: row.get(0).map_err(|e| AppError::Internal(e.to_string()))?,
                        email: row.get(1).map_err(|e| AppError::Internal(e.to_string()))?,
                        full_name: row.get(2).map_err(|e| AppError::Internal(e.to_string()))?,
                        password_hash: row.get(3).map_err(|e| AppError::Internal(e.to_string()))?,
                        role,
                        is_active: active == 1,
                    }))
                }
                Some(Err(e)) => Err(AppError::DependencyUnavailable(e.to_string())),
                None => Ok(None),
            }
        })
        .await
    }

    pub async fn create_user_with_session(
        &self,
        user: PublicUser,
        password_hash: String,
        token_jti: String,
        expires_at: DateTime<Utc>,
    ) -> Result<(), AppError> {
        let session_id = Uuid::new_v4().to_string();
        let audit_id = Uuid::new_v4().to_string();
        let expires_iso = expires_at.to_rfc3339_opts(SecondsFormat::Micros, false);
        let role_str = user.role.as_str().to_string();
        let audit_action = "Registered resident account";

        self.run_blocking(move |conn| {
            let mut existing = conn
                .query("SELECT id FROM rm_users WHERE email = :1", &[&user.email])
                .map_err(|e| AppError::DependencyUnavailable(e.to_string()))?;
            if existing.next().is_some() {
                return Err(AppError::Conflict("An account with this email already exists".to_string()));
            }

            conn.execute(
                "INSERT INTO rm_users (id, email, password_hash, full_name, role) VALUES (:1, :2, :3, :4, :5)",
                &[&user.id, &user.email, &password_hash, &user.full_name, &role_str],
            )
            .map_err(|e| AppError::Internal(format!("Insert rm_users failed: {e}")))?;

            conn.execute(
                "INSERT INTO rm_sessions (id, user_id, token_jti, expires_at) VALUES (:1, :2, :3, TO_TIMESTAMP_TZ(:4, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM'))",
                &[&session_id, &user.id, &token_jti, &expires_iso],
            )
            .map_err(|e| AppError::Internal(format!("Insert rm_sessions failed: {e}")))?;

            conn.execute(
                "INSERT INTO rm_audit_logs (id, actor_id, actor_role, action_text, outcome) VALUES (:1, :2, :3, :4, 'Recorded')",
                &[&audit_id, &user.id, &role_str, &audit_action],
            )
            .map_err(|e| AppError::Internal(format!("Insert rm_audit_logs failed: {e}")))?;

            conn.commit()
                .map_err(|e| AppError::Internal(format!("Oracle commit failed: {e}")))?;
            Ok(())
        })
        .await
    }

    pub async fn create_session(
        &self,
        user_id: String,
        token_jti: String,
        expires_at: DateTime<Utc>,
    ) -> Result<(), AppError> {
        let session_id = Uuid::new_v4().to_string();
        let expires_iso = expires_at.to_rfc3339_opts(SecondsFormat::Micros, false);

        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO rm_sessions (id, user_id, token_jti, expires_at) VALUES (:1, :2, :3, TO_TIMESTAMP_TZ(:4, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM'))",
                &[&session_id, &user_id, &token_jti, &expires_iso],
            )
            .map_err(|e| AppError::Internal(format!("Insert rm_sessions failed: {e}")))?;
            conn.commit()
                .map_err(|e| AppError::Internal(format!("Oracle commit failed: {e}")))?;
            Ok(())
        })
        .await
    }

    pub async fn is_session_active(&self, token_jti: String) -> Result<bool, AppError> {
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT revoked FROM rm_sessions WHERE token_jti = :1 AND expires_at > SYSTIMESTAMP",
                    &[&token_jti],
                )
                .map_err(|e| AppError::DependencyUnavailable(e.to_string()))?;

            match rows.next() {
                Some(Ok(row)) => {
                    let revoked: i32 = row.get(0).unwrap_or(1);
                    Ok(revoked == 0)
                }
                Some(Err(e)) => Err(AppError::DependencyUnavailable(e.to_string())),
                None => Ok(false),
            }
        })
        .await
    }

    pub async fn revoke_session(&self, token_jti: String) -> Result<(), AppError> {
        self.run_blocking(move |conn| {
            conn.execute(
                "UPDATE rm_sessions SET revoked = 1 WHERE token_jti = :1",
                &[&token_jti],
            )
            .map_err(|e| AppError::DependencyUnavailable(e.to_string()))?;
            conn.commit()
                .map_err(|e| AppError::Internal(format!("Oracle commit failed: {e}")))?;
            Ok(())
        })
        .await
    }

    pub async fn list_incidents(&self) -> Result<Vec<IncidentRecord>, AppError> {
        self.run_blocking(|conn| {
            let mut rows = conn
                .query(
                    "SELECT id, title, sector, severity, assigned_team, verification_label, confidence_pct, water_level_m, rainfall_mm_hr, evidence_summary FROM rm_incidents ORDER BY CASE severity WHEN 'Critical' THEN 1 WHEN 'High' THEN 2 ELSE 3 END, id",
                    &[],
                )
                .map_err(|e| AppError::DependencyUnavailable(e.to_string()))?;

            let mut out = Vec::new();
            for row_res in &mut rows {
                let row = row_res.map_err(|e| AppError::Internal(e.to_string()))?;
                out.push(IncidentRecord {
                    id: row.get(0).map_err(|e| AppError::Internal(e.to_string()))?,
                    title: row.get(1).map_err(|e| AppError::Internal(e.to_string()))?,
                    sector: row.get(2).map_err(|e| AppError::Internal(e.to_string()))?,
                    severity: row.get(3).map_err(|e| AppError::Internal(e.to_string()))?,
                    assigned_team: row.get(4).map_err(|e| AppError::Internal(e.to_string()))?,
                    verification_label: row.get(5).map_err(|e| AppError::Internal(e.to_string()))?,
                    confidence_pct: row.get(6).map_err(|e| AppError::Internal(e.to_string()))?,
                    water_level_m: row.get(7).map_err(|e| AppError::Internal(e.to_string()))?,
                    rainfall_mm_hr: row.get(8).map_err(|e| AppError::Internal(e.to_string()))?,
                    evidence_summary: row.get(9).map_err(|e| AppError::Internal(e.to_string()))?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub async fn list_shelters(&self) -> Result<Vec<ShelterRecord>, AppError> {
        self.run_blocking(|conn| {
            let mut rows = conn
                .query(
                    "SELECT id, name, sector, distance_km, available_beds, total_beds, accessibility, status FROM rm_shelters ORDER BY distance_km ASC",
                    &[],
                )
                .map_err(|e| AppError::DependencyUnavailable(e.to_string()))?;

            let mut list = Vec::new();
            for row_res in &mut rows {
                let row = row_res.map_err(|e| AppError::Internal(e.to_string()))?;
                list.push(ShelterRecord {
                    id: row.get(0).map_err(|e| AppError::Internal(e.to_string()))?,
                    name: row.get(1).map_err(|e| AppError::Internal(e.to_string()))?,
                    sector: row.get(2).map_err(|e| AppError::Internal(e.to_string()))?,
                    distance_km: row.get(3).map_err(|e| AppError::Internal(e.to_string()))?,
                    available_beds: row.get(4).map_err(|e| AppError::Internal(e.to_string()))?,
                    total_beds: row.get(5).map_err(|e| AppError::Internal(e.to_string()))?,
                    accessibility: row.get(6).map_err(|e| AppError::Internal(e.to_string()))?,
                    status: row.get(7).map_err(|e| AppError::Internal(e.to_string()))?,
                });
            }
            Ok(list)
        })
        .await
    }

    pub async fn create_assistance_request(
        &self,
        actor: &PublicUser,
        assistance_type: String,
        household_notes: String,
    ) -> Result<AssistanceResponse, AppError> {
        let request_id = format!("REQ-{}", Uuid::new_v4().to_string()[..6].to_uppercase());
        let req_id_db = request_id.clone();
        let user_id = actor.id.clone();
        let role_str = actor.role.as_str().to_string();
        let audit_id = Uuid::new_v4().to_string();
        let audit_msg = format!("Submitted assistance request {request_id}");

        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO rm_assistance_requests (id, user_id, assistance_type, household_notes, status) VALUES (:1, :2, :3, :4, 'queued')",
                &[&req_id_db, &user_id, &assistance_type, &household_notes],
            )
            .map_err(|e| AppError::Internal(format!("Failed inserting assistance request: {e}")))?;

            conn.execute(
                "INSERT INTO rm_audit_logs (id, actor_id, actor_role, action_text, outcome) VALUES (:1, :2, :3, :4, 'Recorded')",
                &[&audit_id, &user_id, &role_str, &audit_msg],
            )
            .map_err(|e| AppError::Internal(format!("Failed writing audit log: {e}")))?;

            conn.commit()
                .map_err(|e| AppError::Internal(format!("Oracle commit failed: {e}")))?;
            Ok(())
        })
        .await?;

        Ok(AssistanceResponse {
            request_id,
            status: "queued".to_string(),
            message: "Assistance request persisted to Oracle Autonomous AI Database".to_string(),
            persisted_to_oracle: true,
        })
    }

    pub async fn list_proposals(&self) -> Result<Vec<ProposalRecord>, AppError> {
        self.run_blocking(|conn| {
            let mut rows = conn
                .query(
                    "SELECT id, title, agent_label, confidence_pct, urgency, description, action_label, status FROM rm_agent_proposals ORDER BY created_at DESC",
                    &[],
                )
                .map_err(|e| AppError::DependencyUnavailable(e.to_string()))?;

            let mut out = Vec::new();
            for row_res in &mut rows {
                let row = row_res.map_err(|e| AppError::Internal(e.to_string()))?;
                out.push(ProposalRecord {
                    id: row.get(0).map_err(|e| AppError::Internal(e.to_string()))?,
                    title: row.get(1).map_err(|e| AppError::Internal(e.to_string()))?,
                    agent: row.get(2).map_err(|e| AppError::Internal(e.to_string()))?,
                    confidence_pct: row.get(3).map_err(|e| AppError::Internal(e.to_string()))?,
                    urgency: row.get(4).map_err(|e| AppError::Internal(e.to_string()))?,
                    description: row.get(5).map_err(|e| AppError::Internal(e.to_string()))?,
                    action_label: row.get(6).map_err(|e| AppError::Internal(e.to_string()))?,
                    status: row.get(7).map_err(|e| AppError::Internal(e.to_string()))?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub async fn decide_proposal(
        &self,
        id: String,
        actor: &PublicUser,
        decision: &'static str,
    ) -> Result<ProposalRecord, AppError> {
        let actor_id = actor.id.clone();
        let role_str = actor.role.as_str().to_string();
        let audit_id = Uuid::new_v4().to_string();
        let action_text = format!("Marked proposal {id} as {decision}");

        self.run_blocking(move |conn| {
            let stmt = conn
                .execute(
                    "UPDATE rm_agent_proposals SET status = :1, decided_by = :2, decided_at = SYSTIMESTAMP WHERE id = :3",
                    &[&decision, &actor_id, &id],
                )
                .map_err(|e| AppError::DependencyUnavailable(e.to_string()))?;

            if stmt.row_count().unwrap_or(0) == 0 {
                return Err(AppError::NotFound(format!("Proposal {id} not found")));
            }

            conn.execute(
                "INSERT INTO rm_audit_logs (id, actor_id, actor_role, action_text, outcome) VALUES (:1, :2, :3, :4, 'Recorded')",
                &[&audit_id, &actor_id, &role_str, &action_text],
            )
            .map_err(|e| AppError::Internal(format!("Failed writing audit log: {e}")))?;

            let mut rows = conn
                .query(
                    "SELECT id, title, agent_label, confidence_pct, urgency, description, action_label, status FROM rm_agent_proposals WHERE id = :1",
                    &[&id],
                )
                .map_err(|e| AppError::Internal(e.to_string()))?;

            let record = match rows.next() {
                Some(Ok(row)) => ProposalRecord {
                    id: row.get(0).map_err(|e| AppError::Internal(e.to_string()))?,
                    title: row.get(1).map_err(|e| AppError::Internal(e.to_string()))?,
                    agent: row.get(2).map_err(|e| AppError::Internal(e.to_string()))?,
                    confidence_pct: row.get(3).map_err(|e| AppError::Internal(e.to_string()))?,
                    urgency: row.get(4).map_err(|e| AppError::Internal(e.to_string()))?,
                    description: row.get(5).map_err(|e| AppError::Internal(e.to_string()))?,
                    action_label: row.get(6).map_err(|e| AppError::Internal(e.to_string()))?,
                    status: row.get(7).map_err(|e| AppError::Internal(e.to_string()))?,
                },
                _ => return Err(AppError::NotFound(format!("Proposal {id} not found"))),
            };

            conn.commit()
                .map_err(|e| AppError::Internal(format!("Oracle commit failed: {e}")))?;
            Ok(record)
        })
        .await
    }

    pub async fn list_audit_logs(&self) -> Result<Vec<AuditLogRecord>, AppError> {
        self.run_blocking(|conn| {
            let mut rows = conn
                .query(
                    "SELECT id, actor_id, actor_role, action_text, outcome, TO_CHAR(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') FROM rm_audit_logs ORDER BY created_at DESC FETCH FIRST 50 ROWS ONLY",
                    &[],
                )
                .map_err(|e| AppError::DependencyUnavailable(e.to_string()))?;

            let mut out = Vec::new();
            for row_res in &mut rows {
                let row = row_res.map_err(|e| AppError::Internal(e.to_string()))?;
                out.push(AuditLogRecord {
                    id: row.get(0).map_err(|e| AppError::Internal(e.to_string()))?,
                    actor_id: row.get(1).map_err(|e| AppError::Internal(e.to_string()))?,
                    actor_role: row.get(2).map_err(|e| AppError::Internal(e.to_string()))?,
                    action_text: row.get(3).map_err(|e| AppError::Internal(e.to_string()))?,
                    outcome: row.get(4).map_err(|e| AppError::Internal(e.to_string()))?,
                    created_at: row.get(5).map_err(|e| AppError::Internal(e.to_string()))?,
                });
            }
            Ok(out)
        })
        .await
    }
}
