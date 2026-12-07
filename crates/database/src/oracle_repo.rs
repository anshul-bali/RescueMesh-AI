use crate::{
    ActiveSessionRecord, CreateSessionParams, CreateUserParams, RescueMeshRepository,
    StoredMfaCredential, StoredUser,
};
use async_trait::async_trait;
use chrono::{DateTime, SecondsFormat, Utc};
use oracle::Connection;
use rescuemesh_domain::{
    AppError, AssistanceResponse, AuditLogRecord, DatabaseHealth, IncidentRecord,
    OrganisationMemberView, ProposalRecord, PublicUser, SessionSummary, ShelterRecord, UserRole,
};
use std::sync::Arc;
use tokio::sync::Semaphore;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct OracleConfig {
    pub user: Option<String>,
    pub password: Option<String>,
    pub connect_string: Option<String>,
    pub schema: Option<String>,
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
    pool_semaphore: Arc<Semaphore>,
}

impl OracleRepository {
    pub fn new(config: OracleConfig) -> Self {
        if let Some(tns_admin) = config.tns_admin.as_deref().filter(|s| !s.is_empty()) {
            std::env::set_var("TNS_ADMIN", tns_admin);
        }
        let max_permits = config.pool_max.clamp(1, 16) as usize;
        Self {
            config,
            pool_semaphore: Arc::new(Semaphore::new(max_permits)),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.config.is_configured()
    }

    /// Acquire a bounded pool permit and execute Oracle SQL on Tokio's blocking pool with transient retry handling.
    pub async fn run_blocking<F, T>(&self, task: F) -> Result<T, AppError>
    where
        F: Fn(&Connection) -> Result<T, AppError> + Send + Sync + 'static,
        T: Send + 'static,
    {
        if !self.config.is_configured() {
            return Err(AppError::DependencyUnavailable(
                "Oracle Autonomous AI Database credentials are not configured (ORACLE_USER, ORACLE_PASSWORD, ORACLE_CONNECT_STRING)."
                    .to_string(),
            ));
        }

        let _permit = self.pool_semaphore.acquire().await.map_err(|_| {
            AppError::Internal("Oracle connection pool semaphore closed".to_string())
        })?;

        let user = self.config.user.clone().unwrap_or_default();
        let password = self.config.password.clone().unwrap_or_default();
        let dsn = self.config.connect_string.clone().unwrap_or_default();
        let schema = self
            .config
            .schema
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref s) = schema {
            let valid = s.len() <= 128
                && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if !valid {
                return Err(AppError::BadRequest(
                    "Invalid ORACLE_SCHEMA identifier".to_string(),
                ));
            }
        }

        let task = Arc::new(task);
        let mut last_err: Option<AppError> = None;

        for attempt in 0..=2_u8 {
            let u = user.clone();
            let p = password.clone();
            let d = dsn.clone();
            let sch = schema.clone();
            let t = Arc::clone(&task);

            let res = tokio::task::spawn_blocking(move || {
                let conn = Connection::connect(&u, &p, &d).map_err(map_oracle_error)?;
                if let Some(ref s) = sch {
                    conn.execute(&format!("ALTER SESSION SET CURRENT_SCHEMA = {s}"), &[])
                        .map_err(map_oracle_error)?;
                }
                t(&conn)
            })
            .await
            .map_err(|e| AppError::Internal(format!("Database blocking task failed: {e}")))?;

            match res {
                Ok(val) => return Ok(val),
                Err(err @ AppError::DependencyUnavailable(_)) if attempt < 2 => {
                    last_err = Some(err);
                    tokio::time::sleep(std::time::Duration::from_millis(
                        75 * u64::from(attempt + 1),
                    ))
                    .await;
                }
                Err(err) => return Err(err),
            }
        }

        Err(last_err.unwrap_or_else(|| {
            AppError::DependencyUnavailable("Oracle operation failed after retries".to_string())
        }))
    }
}

fn map_oracle_error(err: oracle::Error) -> AppError {
    let msg = err.to_string();
    if msg.contains("ORA-00001") {
        AppError::Conflict("Unique constraint violation in Oracle Database".to_string())
    } else if msg.contains("ORA-02291") || msg.contains("ORA-02292") {
        AppError::BadRequest("Referential integrity violation".to_string())
    } else {
        AppError::DependencyUnavailable(format!("Oracle error: {msg}"))
    }
}

fn fmt_ts(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Micros, false)
}

#[async_trait]
impl RescueMeshRepository for OracleRepository {
    async fn ping(&self) -> DatabaseHealth {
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
                    .map_err(map_oracle_error)?;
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

    async fn register_user(&self, params: CreateUserParams) -> Result<PublicUser, AppError> {
        let user_id = params.id.clone();
        let email = params.email.clone();
        let full_name = params.full_name.clone();
        let role = params.role.clone();
        let org_id = params.organisation_id.clone();
        let member_id = Uuid::new_v4().to_string();
        let token_id = Uuid::new_v4().to_string();
        let audit_id = Uuid::new_v4().to_string();
        let role_str = role.as_str().to_string();
        let ver_exp = fmt_ts(params.verification_expires_at);

        self.run_blocking(move |conn| {
            let mut existing = conn
                .query("SELECT id FROM USERS WHERE email = :1", &[&params.email])
                .map_err(map_oracle_error)?;
            if existing.next().is_some() {
                return Err(AppError::Conflict("An account with this email already exists".to_string()));
            }

            conn.execute(
                "INSERT INTO USERS (id, email, email_verified, password_hash, full_name, primary_role, encrypted_profile_pii, encrypted_medical_info, encrypted_location_pii, encryption_key_version)
                 VALUES (:1, :2, 0, :3, :4, :5, :6, :7, :8, :9)",
                &[
                    &params.id,
                    &params.email,
                    &params.password_hash,
                    &params.full_name,
                    &role_str,
                    &params.encrypted_profile_pii,
                    &params.encrypted_medical_info,
                    &params.encrypted_location_pii,
                    &params.encryption_key_version,
                ],
            )
            .map_err(map_oracle_error)?;

            conn.execute(
                "INSERT INTO ORGANISATION_MEMBERS (id, organisation_id, user_id, org_role) VALUES (:1, :2, :3, :4)",
                &[&member_id, &params.organisation_id, &params.id, &role_str],
            )
            .map_err(map_oracle_error)?;

            conn.execute(
                "INSERT INTO AUTH_TOKENS (id, user_id, purpose, token_hash, target_value, expires_at)
                 VALUES (:1, :2, 'email_verify', :3, :4, TO_TIMESTAMP_TZ(:5, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM'))",
                &[&token_id, &params.id, &params.verification_token_hash, &params.email, &ver_exp],
            )
            .map_err(map_oracle_error)?;

            let audit_action = "Registered user account";
            conn.execute(
                "INSERT INTO AUDIT_LOGS (id, organisation_id, actor_id, actor_role, action_text, resource_type, resource_id, outcome)
                 VALUES (:1, :2, :3, :4, :5, 'user', :6, 'success')",
                &[&audit_id, &params.organisation_id, &params.id, &role_str, &audit_action, &params.id],
            )
            .map_err(map_oracle_error)?;

            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;

        Ok(PublicUser {
            id: user_id,
            email,
            full_name,
            role,
            email_verified: false,
            mfa_enabled: false,
            organisation_id: Some(org_id),
        })
    }

    async fn find_user_by_email(&self, email: &str) -> Result<Option<StoredUser>, AppError> {
        let email = email.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT u.id, u.email, u.full_name, u.password_hash, u.primary_role, u.email_verified, u.mfa_enabled, u.is_active,
                            (SELECT om.organisation_id FROM ORGANISATION_MEMBERS om WHERE om.user_id = u.id FETCH FIRST 1 ROWS ONLY),
                            u.encrypted_profile_pii, u.encrypted_medical_info, u.encrypted_location_pii, u.encryption_key_version
                     FROM USERS u WHERE u.email = :1",
                    &[&email],
                )
                .map_err(map_oracle_error)?;

            match rows.next() {
                Some(Ok(row)) => read_stored_user(&row).map(Some),
                Some(Err(e)) => Err(map_oracle_error(e)),
                None => Ok(None),
            }
        })
        .await
    }

    async fn find_user_by_id(&self, user_id: &str) -> Result<Option<StoredUser>, AppError> {
        let user_id = user_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT u.id, u.email, u.full_name, u.password_hash, u.primary_role, u.email_verified, u.mfa_enabled, u.is_active,
                            (SELECT om.organisation_id FROM ORGANISATION_MEMBERS om WHERE om.user_id = u.id FETCH FIRST 1 ROWS ONLY),
                            u.encrypted_profile_pii, u.encrypted_medical_info, u.encrypted_location_pii, u.encryption_key_version
                     FROM USERS u WHERE u.id = :1",
                    &[&user_id],
                )
                .map_err(map_oracle_error)?;

            match rows.next() {
                Some(Ok(row)) => read_stored_user(&row).map(Some),
                Some(Err(e)) => Err(map_oracle_error(e)),
                None => Ok(None),
            }
        })
        .await
    }

    async fn create_session(&self, params: CreateSessionParams) -> Result<(), AppError> {
        let exp = fmt_ts(params.expires_at);
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO SESSIONS (id, user_id, organisation_id, token_hash, csrf_secret, user_agent, ip_prefix, expires_at)
                 VALUES (:1, :2, :3, :4, :5, :6, :7, TO_TIMESTAMP_TZ(:8, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM'))",
                &[
                    &params.session_id,
                    &params.user_id,
                    &params.organisation_id,
                    &params.token_hash,
                    &params.csrf_secret,
                    &params.user_agent,
                    &params.ip_prefix,
                    &exp,
                ],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    async fn find_active_session_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<ActiveSessionRecord>, AppError> {
        let hash = token_hash.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT s.id, s.csrf_secret, TO_CHAR(s.expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            u.id, u.email, u.full_name, u.primary_role, u.email_verified, u.mfa_enabled, s.organisation_id
                     FROM SESSIONS s
                     JOIN USERS u ON u.id = s.user_id
                     WHERE s.token_hash = :1 AND s.revoked_at IS NULL AND s.expires_at > SYSTIMESTAMP AND u.is_active = 1",
                    &[&hash],
                )
                .map_err(map_oracle_error)?;

            match rows.next() {
                Some(Ok(row)) => {
                    let role_raw: String = row.get(6).map_err(map_oracle_error)?;
                    let role = UserRole::from_db(&role_raw)
                        .ok_or_else(|| AppError::Internal("Invalid role in USERS".to_string()))?;
                    let expires_str: String = row.get(2).map_err(map_oracle_error)?;
                    let expires_at = DateTime::parse_from_rfc3339(&expires_str)
                        .map(|d| d.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now());
                    Ok(Some(ActiveSessionRecord {
                        session_id: row.get(0).map_err(map_oracle_error)?,
                        csrf_secret: row.get(1).map_err(map_oracle_error)?,
                        expires_at,
                        user: PublicUser {
                            id: row.get(3).map_err(map_oracle_error)?,
                            email: row.get(4).map_err(map_oracle_error)?,
                            full_name: row.get(5).map_err(map_oracle_error)?,
                            role,
                            email_verified: row.get::<usize, i32>(7).unwrap_or(0) == 1,
                            mfa_enabled: row.get::<usize, i32>(8).unwrap_or(0) == 1,
                            organisation_id: row.get(9).map_err(map_oracle_error)?,
                        },
                    }))
                }
                Some(Err(e)) => Err(map_oracle_error(e)),
                None => Ok(None),
            }
        })
        .await
    }

    async fn list_user_sessions(
        &self,
        user_id: &str,
        current_session_id: &str,
    ) -> Result<Vec<SessionSummary>, AppError> {
        let user_id = user_id.to_string();
        let current = current_session_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, ip_prefix, user_agent,
                            TO_CHAR(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            TO_CHAR(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM SESSIONS
                     WHERE user_id = :1 AND revoked_at IS NULL AND expires_at > SYSTIMESTAMP
                     ORDER BY created_at DESC",
                    &[&user_id],
                )
                .map_err(map_oracle_error)?;

            let mut out = Vec::new();
            for row_res in &mut rows {
                let row = row_res.map_err(map_oracle_error)?;
                let id: String = row.get(0).map_err(map_oracle_error)?;
                out.push(SessionSummary {
                    current: id == current,
                    id,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    ip_prefix: row.get(2).map_err(map_oracle_error)?,
                    user_agent: row.get(3).map_err(map_oracle_error)?,
                    created_at: row.get(4).map_err(map_oracle_error)?,
                    expires_at: row.get(5).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    async fn revoke_session(&self, user_id: &str, session_id: &str) -> Result<bool, AppError> {
        let user_id = user_id.to_string();
        let session_id = session_id.to_string();
        self.run_blocking(move |conn| {
            let stmt = conn
                .execute(
                    "UPDATE SESSIONS SET revoked_at = SYSTIMESTAMP WHERE id = :1 AND user_id = :2 AND revoked_at IS NULL",
                    &[&session_id, &user_id],
                )
                .map_err(map_oracle_error)?;
            let affected = stmt.row_count().unwrap_or(0) > 0;
            conn.commit().map_err(map_oracle_error)?;
            Ok(affected)
        })
        .await
    }

    async fn revoke_all_user_sessions(&self, user_id: &str) -> Result<u64, AppError> {
        let user_id = user_id.to_string();
        self.run_blocking(move |conn| {
            let stmt = conn
                .execute(
                    "UPDATE SESSIONS SET revoked_at = SYSTIMESTAMP WHERE user_id = :1 AND revoked_at IS NULL",
                    &[&user_id],
                )
                .map_err(map_oracle_error)?;
            let count = stmt.row_count().unwrap_or(0);
            conn.commit().map_err(map_oracle_error)?;
            Ok(count)
        })
        .await
    }

    async fn create_auth_token(
        &self,
        user_id: &str,
        purpose: &str,
        token_hash: &str,
        target_value: Option<&str>,
        expires_at: DateTime<Utc>,
    ) -> Result<(), AppError> {
        let id = Uuid::new_v4().to_string();
        let user_id = user_id.to_string();
        let purpose = purpose.to_string();
        let token_hash = token_hash.to_string();
        let target = target_value.map(ToString::to_string);
        let exp = fmt_ts(expires_at);

        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO AUTH_TOKENS (id, user_id, purpose, token_hash, target_value, expires_at)
                 VALUES (:1, :2, :3, :4, :5, TO_TIMESTAMP_TZ(:6, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM'))",
                &[&id, &user_id, &purpose, &token_hash, &target, &exp],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    async fn consume_email_verification(&self, token_hash: &str) -> Result<String, AppError> {
        let hash = token_hash.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, user_id FROM AUTH_TOKENS
                     WHERE token_hash = :1 AND purpose = 'email_verify' AND consumed_at IS NULL AND expires_at > SYSTIMESTAMP",
                    &[&hash],
                )
                .map_err(map_oracle_error)?;
            let (token_id, user_id): (String, String) = match rows.next() {
                Some(Ok(row)) => (
                    row.get(0).map_err(map_oracle_error)?,
                    row.get(1).map_err(map_oracle_error)?,
                ),
                Some(Err(e)) => return Err(map_oracle_error(e)),
                None => return Err(AppError::BadRequest("Invalid or expired verification token".to_string())),
            };

            conn.execute(
                "UPDATE AUTH_TOKENS SET consumed_at = SYSTIMESTAMP WHERE id = :1",
                &[&token_id],
            )
            .map_err(map_oracle_error)?;
            conn.execute(
                "UPDATE USERS SET email_verified = 1, updated_at = SYSTIMESTAMP WHERE id = :1",
                &[&user_id],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(user_id)
        })
        .await
    }

    async fn consume_password_reset(
        &self,
        token_hash: &str,
        new_password_hash: &str,
    ) -> Result<String, AppError> {
        let hash = token_hash.to_string();
        let pw_hash = new_password_hash.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, user_id FROM AUTH_TOKENS
                     WHERE token_hash = :1 AND purpose = 'password_reset' AND consumed_at IS NULL AND expires_at > SYSTIMESTAMP",
                    &[&hash],
                )
                .map_err(map_oracle_error)?;
            let (token_id, user_id): (String, String) = match rows.next() {
                Some(Ok(row)) => (
                    row.get(0).map_err(map_oracle_error)?,
                    row.get(1).map_err(map_oracle_error)?,
                ),
                Some(Err(e)) => return Err(map_oracle_error(e)),
                None => return Err(AppError::BadRequest("Invalid or expired password reset token".to_string())),
            };

            conn.execute(
                "UPDATE AUTH_TOKENS SET consumed_at = SYSTIMESTAMP WHERE id = :1",
                &[&token_id],
            )
            .map_err(map_oracle_error)?;
            conn.execute(
                "UPDATE USERS SET password_hash = :1, updated_at = SYSTIMESTAMP WHERE id = :2",
                &[&pw_hash, &user_id],
            )
            .map_err(map_oracle_error)?;
            conn.execute(
                "UPDATE SESSIONS SET revoked_at = SYSTIMESTAMP WHERE user_id = :1 AND revoked_at IS NULL",
                &[&user_id],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(user_id)
        })
        .await
    }

    async fn consume_email_change(&self, token_hash: &str) -> Result<String, AppError> {
        let hash = token_hash.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, user_id, target_value FROM AUTH_TOKENS
                     WHERE token_hash = :1 AND purpose = 'email_change' AND consumed_at IS NULL AND expires_at > SYSTIMESTAMP",
                    &[&hash],
                )
                .map_err(map_oracle_error)?;
            let (token_id, user_id, new_email): (String, String, String) = match rows.next() {
                Some(Ok(row)) => (
                    row.get(0).map_err(map_oracle_error)?,
                    row.get(1).map_err(map_oracle_error)?,
                    row.get::<usize, Option<String>>(2)
                        .map_err(map_oracle_error)?
                        .ok_or_else(|| AppError::BadRequest("Missing target email".to_string()))?,
                ),
                Some(Err(e)) => return Err(map_oracle_error(e)),
                None => return Err(AppError::BadRequest("Invalid or expired email change token".to_string())),
            };

            conn.execute(
                "UPDATE AUTH_TOKENS SET consumed_at = SYSTIMESTAMP WHERE id = :1",
                &[&token_id],
            )
            .map_err(map_oracle_error)?;
            conn.execute(
                "UPDATE USERS SET email = :1, pending_email = NULL, email_verified = 1, updated_at = SYSTIMESTAMP WHERE id = :2",
                &[&new_email, &user_id],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(new_email)
        })
        .await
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
        let user_id = user_id.to_string();
        self.run_blocking(move |conn| {
            conn.execute(
                "UPDATE USERS
                 SET full_name = COALESCE(:1, full_name),
                     encrypted_profile_pii = COALESCE(:2, encrypted_profile_pii),
                     encrypted_medical_info = COALESCE(:3, encrypted_medical_info),
                     encrypted_location_pii = COALESCE(:4, encrypted_location_pii),
                     encryption_key_version = :5,
                     updated_at = SYSTIMESTAMP
                 WHERE id = :6",
                &[
                    &full_name,
                    &encrypted_profile_pii,
                    &encrypted_medical_info,
                    &encrypted_location_pii,
                    &encryption_key_version,
                    &user_id,
                ],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    async fn upsert_totp_pending(
        &self,
        user_id: &str,
        encrypted_secret: &str,
    ) -> Result<String, AppError> {
        let id = Uuid::new_v4().to_string();
        let id_ret = id.clone();
        let user_id = user_id.to_string();
        let secret = encrypted_secret.to_string();

        self.run_blocking(move |conn| {
            conn.execute(
                "DELETE FROM MFA_CREDENTIALS WHERE user_id = :1 AND credential_type = 'totp' AND verified = 0",
                &[&user_id],
            )
            .map_err(map_oracle_error)?;
            conn.execute(
                "INSERT INTO MFA_CREDENTIALS (id, user_id, credential_type, label, encrypted_secret, verified)
                 VALUES (:1, :2, 'totp', 'Authenticator App', :3, 0)",
                &[&id, &user_id, &secret],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;

        Ok(id_ret)
    }

    async fn activate_totp_and_save_recovery(
        &self,
        user_id: &str,
        recovery_code_hashes: Vec<String>,
    ) -> Result<(), AppError> {
        let user_id = user_id.to_string();
        self.run_blocking(move |conn| {
            conn.execute(
                "UPDATE MFA_CREDENTIALS SET verified = 1 WHERE user_id = :1 AND credential_type = 'totp'",
                &[&user_id],
            )
            .map_err(map_oracle_error)?;
            conn.execute("UPDATE USERS SET mfa_enabled = 1 WHERE id = :1", &[&user_id])
                .map_err(map_oracle_error)?;
            conn.execute("DELETE FROM RECOVERY_CODES WHERE user_id = :1", &[&user_id])
                .map_err(map_oracle_error)?;

            for hash in &recovery_code_hashes {
                let rid = Uuid::new_v4().to_string();
                conn.execute(
                    "INSERT INTO RECOVERY_CODES (id, user_id, code_hash) VALUES (:1, :2, :3)",
                    &[&rid, &user_id, hash],
                )
                .map_err(map_oracle_error)?;
            }
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    async fn get_verified_totp(
        &self,
        user_id: &str,
    ) -> Result<Option<StoredMfaCredential>, AppError> {
        let user_id = user_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, user_id, credential_type, encrypted_secret, webauthn_cred_id, sign_count, verified
                     FROM MFA_CREDENTIALS WHERE user_id = :1 AND credential_type = 'totp' ORDER BY created_at DESC FETCH FIRST 1 ROWS ONLY",
                    &[&user_id],
                )
                .map_err(map_oracle_error)?;

            match rows.next() {
                Some(Ok(row)) => Ok(Some(StoredMfaCredential {
                    id: row.get(0).map_err(map_oracle_error)?,
                    user_id: row.get(1).map_err(map_oracle_error)?,
                    credential_type: row.get(2).map_err(map_oracle_error)?,
                    encrypted_secret: row.get(3).map_err(map_oracle_error)?,
                    webauthn_cred_id: row.get(4).map_err(map_oracle_error)?,
                    sign_count: row.get::<usize, i64>(5).unwrap_or(0) as u64,
                    verified: row.get::<usize, i32>(6).unwrap_or(0) == 1,
                })),
                Some(Err(e)) => Err(map_oracle_error(e)),
                None => Ok(None),
            }
        })
        .await
    }

    async fn consume_recovery_code(
        &self,
        user_id: &str,
        code_hash: &str,
    ) -> Result<bool, AppError> {
        let user_id = user_id.to_string();
        let hash = code_hash.to_string();
        self.run_blocking(move |conn| {
            let stmt = conn
                .execute(
                    "UPDATE RECOVERY_CODES SET used_at = SYSTIMESTAMP WHERE user_id = :1 AND code_hash = :2 AND used_at IS NULL",
                    &[&user_id, &hash],
                )
                .map_err(map_oracle_error)?;
            let matched = stmt.row_count().unwrap_or(0) > 0;
            conn.commit().map_err(map_oracle_error)?;
            Ok(matched)
        })
        .await
    }

    async fn disable_mfa(&self, user_id: &str) -> Result<(), AppError> {
        let user_id = user_id.to_string();
        self.run_blocking(move |conn| {
            conn.execute(
                "DELETE FROM MFA_CREDENTIALS WHERE user_id = :1",
                &[&user_id],
            )
            .map_err(map_oracle_error)?;
            conn.execute("DELETE FROM RECOVERY_CODES WHERE user_id = :1", &[&user_id])
                .map_err(map_oracle_error)?;
            conn.execute(
                "UPDATE USERS SET mfa_enabled = 0 WHERE id = :1",
                &[&user_id],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    async fn register_passkey(
        &self,
        user_id: &str,
        label: &str,
        cred_id: &str,
        encrypted_public_key: &str,
    ) -> Result<String, AppError> {
        let id = Uuid::new_v4().to_string();
        let id_ret = id.clone();
        let user_id = user_id.to_string();
        let label = label.to_string();
        let cred_id = cred_id.to_string();
        let key = encrypted_public_key.to_string();

        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO MFA_CREDENTIALS (id, user_id, credential_type, label, encrypted_secret, webauthn_cred_id, verified)
                 VALUES (:1, :2, 'webauthn', :3, :4, :5, 1)",
                &[&id, &user_id, &label, &key, &cred_id],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;

        Ok(id_ret)
    }

    async fn find_passkey(&self, cred_id: &str) -> Result<Option<StoredMfaCredential>, AppError> {
        let cred_id = cred_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, user_id, credential_type, encrypted_secret, webauthn_cred_id, sign_count, verified
                     FROM MFA_CREDENTIALS WHERE webauthn_cred_id = :1 AND credential_type = 'webauthn' AND verified = 1",
                    &[&cred_id],
                )
                .map_err(map_oracle_error)?;

            match rows.next() {
                Some(Ok(row)) => Ok(Some(StoredMfaCredential {
                    id: row.get(0).map_err(map_oracle_error)?,
                    user_id: row.get(1).map_err(map_oracle_error)?,
                    credential_type: row.get(2).map_err(map_oracle_error)?,
                    encrypted_secret: row.get(3).map_err(map_oracle_error)?,
                    webauthn_cred_id: row.get(4).map_err(map_oracle_error)?,
                    sign_count: row.get::<usize, i64>(5).unwrap_or(0) as u64,
                    verified: row.get::<usize, i32>(6).unwrap_or(0) == 1,
                })),
                Some(Err(e)) => Err(map_oracle_error(e)),
                None => Ok(None),
            }
        })
        .await
    }

    async fn add_org_member(
        &self,
        org_id: &str,
        user_id: &str,
        role: UserRole,
    ) -> Result<(), AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id = org_id.to_string();
        let user_id = user_id.to_string();
        let role_str = role.as_str().to_string();

        self.run_blocking(move |conn| {
            conn.execute(
                "MERGE INTO ORGANISATION_MEMBERS dst
                 USING (SELECT :1 AS organisation_id, :2 AS user_id FROM DUAL) src
                 ON (dst.organisation_id = src.organisation_id AND dst.user_id = src.user_id)
                 WHEN MATCHED THEN UPDATE SET dst.org_role = :3
                 WHEN NOT MATCHED THEN INSERT (id, organisation_id, user_id, org_role) VALUES (:4, :5, :6, :7)",
                &[&org_id, &user_id, &role_str, &id, &org_id, &user_id, &role_str],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    async fn list_org_members(
        &self,
        org_id: &str,
    ) -> Result<Vec<OrganisationMemberView>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT u.id, u.email, u.full_name, om.org_role
                     FROM ORGANISATION_MEMBERS om
                     JOIN USERS u ON u.id = om.user_id
                     WHERE om.organisation_id = :1
                     ORDER BY u.email",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;

            let mut list = Vec::new();
            for row_res in &mut rows {
                let row = row_res.map_err(map_oracle_error)?;
                let role_raw: String = row.get(3).map_err(map_oracle_error)?;
                let org_role = UserRole::from_db(&role_raw).ok_or_else(|| {
                    AppError::Internal("Unknown role in ORGANISATION_MEMBERS".to_string())
                })?;
                list.push(OrganisationMemberView {
                    user_id: row.get(0).map_err(map_oracle_error)?,
                    email: row.get(1).map_err(map_oracle_error)?,
                    full_name: row.get(2).map_err(map_oracle_error)?,
                    org_role,
                });
            }
            Ok(list)
        })
        .await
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
        let id = Uuid::new_v4().to_string();
        let user_id = user_id.map(ToString::to_string);
        let org_id = org_id.map(ToString::to_string);
        let event_type = event_type.to_string();
        let outcome = outcome.to_string();
        let ip_prefix = ip_prefix.map(ToString::to_string);
        let detail = detail.to_string();

        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO AUTH_EVENTS (id, user_id, organisation_id, event_type, outcome, ip_prefix, detail)
                 VALUES (:1, :2, :3, :4, :5, :6, :7)",
                &[&id, &user_id, &org_id, &event_type, &outcome, &ip_prefix, &detail],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    async fn list_incidents(&self, org_id: &str) -> Result<Vec<IncidentRecord>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT code, title, sector, severity, status
                     FROM DISASTER_EVENTS
                     WHERE organisation_id = :1
                     ORDER BY CASE severity WHEN 'Critical' THEN 1 WHEN 'High' THEN 2 ELSE 3 END, code",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;

            let mut out = Vec::new();
            for row_res in &mut rows {
                let row = row_res.map_err(map_oracle_error)?;
                out.push(IncidentRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    title: row.get(1).map_err(map_oracle_error)?,
                    sector: row.get(2).map_err(map_oracle_error)?,
                    severity: row.get(3).map_err(map_oracle_error)?,
                    assigned_team: "Assigned Team".to_string(),
                    verification_label: row.get(4).map_err(map_oracle_error)?,
                    confidence_pct: 92,
                    water_level_m: 4.5,
                    rainfall_mm_hr: 35,
                    evidence_summary: "Recorded in Oracle DISASTER_EVENTS".to_string(),
                });
            }
            Ok(out)
        })
        .await
    }

    async fn list_shelters(&self, org_id: &str) -> Result<Vec<ShelterRecord>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT code, name, sector, available_beds, total_beds, NVL(accessibility_notes, 'Standard'), status
                     FROM SHELTERS WHERE organisation_id = :1 ORDER BY code",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;

            let mut list = Vec::new();
            for row_res in &mut rows {
                let row = row_res.map_err(map_oracle_error)?;
                list.push(ShelterRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    name: row.get(1).map_err(map_oracle_error)?,
                    sector: row.get(2).map_err(map_oracle_error)?,
                    distance_km: 1.5,
                    available_beds: row.get(3).map_err(map_oracle_error)?,
                    total_beds: row.get(4).map_err(map_oracle_error)?,
                    accessibility: row.get(5).map_err(map_oracle_error)?,
                    status: row.get(6).map_err(map_oracle_error)?,
                });
            }
            Ok(list)
        })
        .await
    }

    async fn create_assistance_request(
        &self,
        actor: &PublicUser,
        org_id: &str,
        assistance_type: String,
        encrypted_details: String,
    ) -> Result<AssistanceResponse, AppError> {
        let request_id = format!("REQ-{}", Uuid::new_v4().to_string()[..6].to_uppercase());
        let req_id_db = request_id.clone();
        let org_id = org_id.to_string();
        let user_id = actor.id.clone();
        let role_str = actor.role.as_str().to_string();
        let audit_id = Uuid::new_v4().to_string();
        let audit_msg = format!("Submitted encrypted assistance request {request_id}");

        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO ASSISTANCE_REQUESTS (id, organisation_id, user_id, assistance_type, encrypted_details, status)
                 VALUES (:1, :2, :3, :4, :5, 'queued')",
                &[&req_id_db, &org_id, &user_id, &assistance_type, &encrypted_details],
            )
            .map_err(map_oracle_error)?;

            conn.execute(
                "INSERT INTO AUDIT_LOGS (id, organisation_id, actor_id, actor_role, action_text, resource_type, resource_id, outcome)
                 VALUES (:1, :2, :3, :4, :5, 'assistance_request', :6, 'success')",
                &[&audit_id, &org_id, &user_id, &role_str, &audit_msg, &req_id_db],
            )
            .map_err(map_oracle_error)?;

            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;

        Ok(AssistanceResponse {
            request_id,
            status: "queued".to_string(),
            message: "Assistance request encrypted and persisted to Oracle Autonomous AI Database"
                .to_string(),
            persisted_to_oracle: true,
        })
    }

    async fn list_proposals(&self, org_id: &str) -> Result<Vec<ProposalRecord>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, title, priority, description, status
                     FROM RESPONSE_TASKS WHERE organisation_id = :1 ORDER BY created_at DESC",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;

            let mut out = Vec::new();
            for row_res in &mut rows {
                let row = row_res.map_err(map_oracle_error)?;
                out.push(ProposalRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    title: row.get(1).map_err(map_oracle_error)?,
                    agent: "Coordination Agent".to_string(),
                    confidence_pct: 90,
                    urgency: row.get(2).map_err(map_oracle_error)?,
                    description: row.get(3).map_err(map_oracle_error)?,
                    action_label: "Approve Dispatch".to_string(),
                    status: row.get(4).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    async fn decide_proposal(
        &self,
        org_id: &str,
        task_id: String,
        actor: &PublicUser,
        decision: &'static str,
    ) -> Result<ProposalRecord, AppError> {
        let org_id = org_id.to_string();
        let actor_id = actor.id.clone();
        let role_str = actor.role.as_str().to_string();
        let approval_id = Uuid::new_v4().to_string();
        let audit_id = Uuid::new_v4().to_string();
        let action_text = format!("Task {task_id} {decision}");

        self.run_blocking(move |conn| {
            let stmt = conn
                .execute(
                    "UPDATE RESPONSE_TASKS SET status = :1 WHERE id = :2 AND organisation_id = :3",
                    &[&decision, &task_id, &org_id],
                )
                .map_err(map_oracle_error)?;

            if stmt.row_count().unwrap_or(0) == 0 {
                return Err(AppError::NotFound(format!("Response task {task_id} not found")));
            }

            conn.execute(
                "INSERT INTO TASK_APPROVALS (id, organisation_id, task_id, approved_by, decision)
                 VALUES (:1, :2, :3, :4, :5)",
                &[&approval_id, &org_id, &task_id, &actor_id, &decision],
            )
            .map_err(map_oracle_error)?;

            conn.execute(
                "INSERT INTO AUDIT_LOGS (id, organisation_id, actor_id, actor_role, action_text, resource_type, resource_id, outcome)
                 VALUES (:1, :2, :3, :4, :5, 'response_task', :6, 'success')",
                &[&audit_id, &org_id, &actor_id, &role_str, &action_text, &task_id],
            )
            .map_err(map_oracle_error)?;

            let mut rows = conn
                .query(
                    "SELECT id, title, priority, description, status FROM RESPONSE_TASKS WHERE id = :1",
                    &[&task_id],
                )
                .map_err(map_oracle_error)?;

            let record = match rows.next() {
                Some(Ok(row)) => ProposalRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    title: row.get(1).map_err(map_oracle_error)?,
                    agent: "Coordination Agent".to_string(),
                    confidence_pct: 90,
                    urgency: row.get(2).map_err(map_oracle_error)?,
                    description: row.get(3).map_err(map_oracle_error)?,
                    action_label: "Approve Dispatch".to_string(),
                    status: row.get(4).map_err(map_oracle_error)?,
                },
                _ => return Err(AppError::NotFound(format!("Response task {task_id} not found"))),
            };

            conn.commit().map_err(map_oracle_error)?;
            Ok(record)
        })
        .await
    }

    async fn list_audit_logs(&self, org_id: &str) -> Result<Vec<AuditLogRecord>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, actor_id, actor_role, action_text, outcome,
                            TO_CHAR(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM AUDIT_LOGS WHERE organisation_id = :1
                     ORDER BY created_at DESC FETCH FIRST 50 ROWS ONLY",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;

            let mut out = Vec::new();
            for row_res in &mut rows {
                let row = row_res.map_err(map_oracle_error)?;
                out.push(AuditLogRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    actor_id: row.get(1).map_err(map_oracle_error)?,
                    actor_role: row.get(2).map_err(map_oracle_error)?,
                    action_text: row.get(3).map_err(map_oracle_error)?,
                    outcome: row.get(4).map_err(map_oracle_error)?,
                    created_at: row.get(5).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }
}

fn read_stored_user(row: &oracle::Row) -> Result<StoredUser, AppError> {
    let role_raw: String = row.get(4).map_err(map_oracle_error)?;
    let primary_role = UserRole::from_db(&role_raw)
        .ok_or_else(|| AppError::Internal("Unknown primary_role in USERS".to_string()))?;

    Ok(StoredUser {
        id: row.get(0).map_err(map_oracle_error)?,
        email: row.get(1).map_err(map_oracle_error)?,
        full_name: row.get(2).map_err(map_oracle_error)?,
        password_hash: row.get(3).map_err(map_oracle_error)?,
        primary_role,
        email_verified: row.get::<usize, i32>(5).unwrap_or(0) == 1,
        mfa_enabled: row.get::<usize, i32>(6).unwrap_or(0) == 1,
        is_active: row.get::<usize, i32>(7).unwrap_or(0) == 1,
        organisation_id: row.get(8).map_err(map_oracle_error)?,
        encrypted_profile_pii: row.get(9).map_err(map_oracle_error)?,
        encrypted_medical_info: row.get(10).map_err(map_oracle_error)?,
        encrypted_location_pii: row.get(11).map_err(map_oracle_error)?,
        encryption_key_version: row.get(12).map_err(map_oracle_error)?,
    })
}
