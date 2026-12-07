use chrono::{DateTime, Duration, Utc};
use rescuemesh_cryptography::constant_time_eq;
use rescuemesh_domain::{AppError, Permission, UserRole};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

pub const SESSION_COOKIE_NAME: &str = "rm_session";
pub const CSRF_COOKIE_NAME: &str = "rm_csrf";

#[derive(Clone)]
pub struct SecurityConfig {
    pub session_ttl_hours: i64,
    pub cookie_secure: bool,
    pub max_failed_logins: u32,
    pub lockout_minutes: i64,
    pub turnstile_secret_key: Option<String>,
}

impl std::fmt::Debug for SecurityConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecurityConfig")
            .field("session_ttl_hours", &self.session_ttl_hours)
            .field("cookie_secure", &self.cookie_secure)
            .field("max_failed_logins", &self.max_failed_logins)
            .field("lockout_minutes", &self.lockout_minutes)
            .field("turnstile_configured", &self.turnstile_secret_key.is_some())
            .finish()
    }
}

pub fn permissions_for_role(role: &UserRole) -> &'static [Permission] {
    match role {
        UserRole::Resident | UserRole::DemoResident => &[
            Permission::WarningsRead,
            Permission::AssistanceCreate,
            Permission::ProfileManageOwn,
            Permission::PreparednessManageOwn,
            Permission::NotificationsRead,
        ],
        UserRole::Coordinator | UserRole::DemoCoordinator => &[
            Permission::WarningsRead,
            Permission::ProfileManageOwn,
            Permission::PreparednessManageOwn,
            Permission::NotificationsRead,
            Permission::IncidentsRead,
            Permission::ProposalsDecide,
            Permission::IntelligenceIngest,
            Permission::SensorsIngest,
            Permission::OperationsManage,
            Permission::VerificationDecide,
            Permission::AgentRunManage,
        ],
        UserRole::Administrator | UserRole::DemoAdministrator => &[
            Permission::WarningsRead,
            Permission::AssistanceCreate,
            Permission::ProfileManageOwn,
            Permission::PreparednessManageOwn,
            Permission::NotificationsRead,
            Permission::IncidentsRead,
            Permission::ProposalsDecide,
            Permission::IntelligenceIngest,
            Permission::SensorsIngest,
            Permission::OperationsManage,
            Permission::VerificationDecide,
            Permission::AgentRunManage,
            Permission::OrganisationManageMembers,
            Permission::AuditRead,
        ],
    }
}

pub fn require_permission(role: &UserRole, required: Permission) -> Result<(), AppError> {
    if permissions_for_role(role).contains(&required) {
        Ok(())
    } else {
        Err(AppError::Forbidden(format!(
            "Role '{}' lacks permission '{required:?}'",
            role.as_str()
        )))
    }
}

pub fn require_roles(role: &UserRole, allowed: &[UserRole]) -> Result<(), AppError> {
    if allowed.contains(role) {
        Ok(())
    } else {
        Err(AppError::Forbidden(format!(
            "Role '{}' does not have access to this resource",
            role.as_str()
        )))
    }
}

pub fn require_org_scope(user_org_id: Option<&str>, target_org_id: &str) -> Result<(), AppError> {
    match user_org_id {
        Some(org) if constant_time_eq(org, target_org_id) => Ok(()),
        _ => Err(AppError::Forbidden(
            "Cross-organisation access is prohibited".to_string(),
        )),
    }
}

pub fn verify_csrf(expected_secret: &str, provided_header: Option<&str>) -> Result<(), AppError> {
    let header = provided_header
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Forbidden("Missing X-CSRF-Token header".to_string()))?;

    if constant_time_eq(expected_secret, header) {
        Ok(())
    } else {
        Err(AppError::Forbidden(
            "Invalid X-CSRF-Token header".to_string(),
        ))
    }
}

pub fn build_session_cookie(token: &str, max_age_secs: i64, secure: bool) -> String {
    let secure_attr = if secure { "; Secure" } else { "" };
    format!("{SESSION_COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}{secure_attr}")
}

pub fn build_csrf_cookie(csrf_token: &str, max_age_secs: i64, secure: bool) -> String {
    let secure_attr = if secure { "; Secure" } else { "" };
    format!("{CSRF_COOKIE_NAME}={csrf_token}; Path=/; SameSite=Lax; Max-Age={max_age_secs}{secure_attr}")
}

pub fn build_clear_cookie(name: &str, http_only: bool, secure: bool) -> String {
    let http_only_attr = if http_only { "; HttpOnly" } else { "" };
    let secure_attr = if secure { "; Secure" } else { "" };
    format!("{name}=; Path=/; Max-Age=0; SameSite=Lax{http_only_attr}{secure_attr}")
}

#[derive(Clone, Debug)]
struct LockoutEntry {
    attempts: u32,
    window_start: DateTime<Utc>,
    locked_until: Option<DateTime<Utc>>,
}

#[derive(Clone)]
pub struct AuthRateLimiter {
    entries: Arc<Mutex<HashMap<String, LockoutEntry>>>,
    max_attempts: u32,
    window: Duration,
    lockout: Duration,
}

impl AuthRateLimiter {
    pub fn new(max_attempts: u32, window_minutes: i64, lockout_minutes: i64) -> Self {
        Self {
            entries: Arc::new(Mutex::new(HashMap::new())),
            max_attempts,
            window: Duration::minutes(window_minutes),
            lockout: Duration::minutes(lockout_minutes),
        }
    }

    pub async fn check_allowed(&self, key: &str, now: DateTime<Utc>) -> Result<(), AppError> {
        let mut guard = self.entries.lock().await;
        if let Some(entry) = guard.get_mut(key) {
            if let Some(until) = entry.locked_until {
                if now < until {
                    return Err(AppError::RateLimited(
                        "Account or client temporarily locked due to repeated failed authentication attempts"
                            .to_string(),
                    ));
                }
                entry.attempts = 0;
                entry.locked_until = None;
                entry.window_start = now;
            } else if now - entry.window_start > self.window {
                entry.attempts = 0;
                entry.window_start = now;
            }
        }
        Ok(())
    }

    pub async fn record_failure(&self, key: &str, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let mut guard = self.entries.lock().await;
        let entry = guard
            .entry(key.to_string())
            .or_insert_with(|| LockoutEntry {
                attempts: 0,
                window_start: now,
                locked_until: None,
            });

        if now - entry.window_start > self.window {
            entry.attempts = 0;
            entry.window_start = now;
            entry.locked_until = None;
        }

        entry.attempts += 1;
        if entry.attempts >= self.max_attempts {
            let until = now + self.lockout;
            entry.locked_until = Some(until);
            Some(until)
        } else {
            None
        }
    }

    pub async fn clear(&self, key: &str) {
        let mut guard = self.entries.lock().await;
        guard.remove(key);
    }
}

#[derive(Deserialize)]
struct TurnstileResponse {
    success: bool,
}

pub async fn verify_turnstile_token(
    client: &reqwest::Client,
    secret_key: Option<&str>,
    token: Option<&str>,
) -> Result<(), AppError> {
    let Some(secret) = secret_key.filter(|s| !s.trim().is_empty()) else {
        return Ok(());
    };
    let token = token.filter(|t| !t.trim().is_empty()).ok_or_else(|| {
        AppError::BadRequest("Cloudflare Turnstile token is required".to_string())
    })?;

    let resp = client
        .post("https://challenges.cloudflare.com/turnstile/v0/siteverify")
        .form(&[("secret", secret), ("response", token)])
        .send()
        .await
        .map_err(|e| {
            AppError::DependencyUnavailable(format!("Turnstile verification failed: {e}"))
        })?;

    let parsed: TurnstileResponse = resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Turnstile response decode failed: {e}")))?;

    if parsed.success {
        Ok(())
    } else {
        Err(AppError::Forbidden(
            "Cloudflare Turnstile verification rejected".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_and_org_isolation_enforced() {
        assert!(require_permission(&UserRole::Resident, Permission::WarningsRead).is_ok());
        assert!(require_permission(&UserRole::Resident, Permission::ProposalsDecide).is_err());
        assert!(require_permission(&UserRole::DemoResident, Permission::AuditRead).is_err());
        assert!(require_permission(&UserRole::Coordinator, Permission::ProposalsDecide).is_ok());
        assert!(require_permission(&UserRole::Coordinator, Permission::AuditRead).is_err());
        assert!(require_permission(&UserRole::Administrator, Permission::AuditRead).is_ok());

        assert!(require_org_scope(Some("org-a"), "org-a").is_ok());
        assert!(require_org_scope(Some("org-a"), "org-b").is_err());
        assert!(require_org_scope(None, "org-a").is_err());
    }

    #[test]
    fn csrf_verification_rejects_mismatch() {
        assert!(verify_csrf("secret-123", Some("secret-123")).is_ok());
        assert!(verify_csrf("secret-123", Some("secret-999")).is_err());
        assert!(verify_csrf("secret-123", None).is_err());
    }

    #[tokio::test]
    async fn lockout_triggers_after_max_failures() {
        let limiter = AuthRateLimiter::new(3, 15, 15);
        let t0 = Utc::now();
        assert!(limiter.check_allowed("user@example.com", t0).await.is_ok());
        assert!(limiter
            .record_failure("user@example.com", t0)
            .await
            .is_none());
        assert!(limiter
            .record_failure("user@example.com", t0)
            .await
            .is_none());
        assert!(limiter
            .record_failure("user@example.com", t0)
            .await
            .is_some());
        assert!(limiter
            .check_allowed("user@example.com", t0 + Duration::minutes(1))
            .await
            .is_err());
        assert!(limiter
            .check_allowed("user@example.com", t0 + Duration::minutes(16))
            .await
            .is_ok());
    }
}
