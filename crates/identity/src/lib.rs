use chrono::{Duration, Utc};
use rescuemesh_cryptography::{
    generate_opaque_token, generate_totp_secret, hash_password, sha256_hex, verify_password,
    verify_totp_code, EnvelopeCiphertext, EnvelopeKeyManager,
};
use rescuemesh_database::{
    ActiveSessionRecord, CreateSessionParams, CreateUserParams, RescueMeshRepository,
};
use rescuemesh_domain::{
    AppError, OrganisationMemberView, Permission, PublicUser, ResidentSensitiveData,
    SessionSummary, UserProfileResponse, UserRole,
};
use rescuemesh_security::{require_org_scope, require_permission, AuthRateLimiter, SecurityConfig};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;
use uuid::Uuid;

pub const DEFAULT_ORG_ID: &str = "org-lower-basin";

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterPayload {
    pub email: String,
    pub password: String,
    pub full_name: String,
    pub organisation_id: Option<String>,
    pub sensitive: Option<ResidentSensitiveData>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginPayload {
    pub email: String,
    pub password: String,
    pub totp_code: Option<String>,
    pub recovery_code: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RegisterResponse {
    pub user: PublicUser,
    pub verification_required: bool,
    pub dev_verification_token: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthSessionResponse {
    pub session_token: String,
    pub csrf_token: String,
    pub user: PublicUser,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VerifyTokenPayload {
    pub token: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasswordResetRequestPayload {
    pub email: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasswordResetConfirmPayload {
    pub token: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EmailChangeRequestPayload {
    pub new_email: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ProfileUpdatePayload {
    pub full_name: Option<String>,
    pub sensitive: Option<ResidentSensitiveData>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MfaEnrollResponse {
    pub secret_base32: String,
    pub otpauth_uri: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MfaVerifyPayload {
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MfaActivateResponse {
    pub enabled: bool,
    pub recovery_codes: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasskeyRegisterFinishPayload {
    pub label: String,
    pub credential_id: String,
    pub public_key_b64: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasskeyLoginFinishPayload {
    pub credential_id: String,
    pub challenge_token: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AddOrgMemberPayload {
    pub user_id: String,
    pub role: UserRole,
}

#[derive(Debug)]
struct EncryptedSensitiveFields {
    profile: Option<String>,
    medical: Option<String>,
    location: Option<String>,
    key_version: String,
}

#[derive(Clone)]
pub struct IdentityService {
    repo: Arc<dyn RescueMeshRepository>,
    security: SecurityConfig,
    limiter: AuthRateLimiter,
    crypto: Option<EnvelopeKeyManager>,
    expose_dev_tokens: bool,
}

impl IdentityService {
    pub fn new(
        repo: Arc<dyn RescueMeshRepository>,
        security: SecurityConfig,
        crypto: Option<EnvelopeKeyManager>,
        expose_dev_tokens: bool,
    ) -> Self {
        let limiter = AuthRateLimiter::new(
            security.max_failed_logins,
            security.lockout_minutes,
            security.lockout_minutes,
        );
        Self {
            repo,
            security,
            limiter,
            crypto,
            expose_dev_tokens,
        }
    }

    pub fn security(&self) -> &SecurityConfig {
        &self.security
    }

    pub async fn register_resident(
        &self,
        payload: RegisterPayload,
        ip_prefix: Option<&str>,
    ) -> Result<RegisterResponse, AppError> {
        let email = payload.email.trim().to_ascii_lowercase();
        if email.is_empty() || !email.contains('@') {
            return Err(AppError::BadRequest(
                "Valid email address is required".to_string(),
            ));
        }
        if payload.password.len() < 8 {
            return Err(AppError::BadRequest(
                "Password must be at least 8 characters".to_string(),
            ));
        }
        let full_name = payload.full_name.trim().to_string();
        if full_name.is_empty() {
            return Err(AppError::BadRequest("Full name is required".to_string()));
        }

        let user_id = Uuid::new_v4().to_string();
        let org_id = payload
            .organisation_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_ORG_ID.to_string());

        let enc = self.encrypt_sensitive_fields(&org_id, &user_id, payload.sensitive.as_ref())?;

        let password_hash = hash_password(&payload.password)?;
        let (ver_token, ver_hash) = generate_opaque_token("rm_ver_");

        let user = self
            .repo
            .register_user(CreateUserParams {
                id: user_id.clone(),
                email,
                password_hash,
                full_name,
                role: UserRole::Resident,
                organisation_id: org_id.clone(),
                encrypted_profile_pii: enc.profile,
                encrypted_medical_info: enc.medical,
                encrypted_location_pii: enc.location,
                encryption_key_version: enc.key_version,
                verification_token_hash: ver_hash,
                verification_expires_at: Utc::now() + Duration::hours(24),
            })
            .await?;

        let _ = self
            .repo
            .record_auth_event(
                Some(&user.id),
                Some(&org_id),
                "register",
                "success",
                ip_prefix,
                "Resident registered",
            )
            .await;

        Ok(RegisterResponse {
            user,
            verification_required: true,
            dev_verification_token: if self.expose_dev_tokens {
                Some(ver_token)
            } else {
                None
            },
        })
    }

    pub async fn verify_email(&self, raw_token: &str) -> Result<String, AppError> {
        let hash = sha256_hex(raw_token.trim().as_bytes());
        let user_id = self.repo.consume_email_verification(&hash).await?;
        let _ = self
            .repo
            .record_auth_event(
                Some(&user_id),
                None,
                "email_verify",
                "success",
                None,
                "Email verified",
            )
            .await;
        Ok(user_id)
    }

    pub async fn login(
        &self,
        payload: LoginPayload,
        user_agent: Option<&str>,
        ip_prefix: Option<&str>,
    ) -> Result<AuthSessionResponse, AppError> {
        let email = payload.email.trim().to_ascii_lowercase();
        if email.is_empty() || payload.password.is_empty() {
            return Err(AppError::BadRequest(
                "Email and password are required".to_string(),
            ));
        }

        let rate_key = format!("login:{email}");
        self.limiter.check_allowed(&rate_key, Utc::now()).await?;

        let stored = self.repo.find_user_by_email(&email).await?;
        let Some(user) = stored else {
            self.limiter.record_failure(&rate_key, Utc::now()).await;
            let _ = self
                .repo
                .record_auth_event(None, None, "login", "failure", ip_prefix, "Unknown account")
                .await;
            return Err(AppError::Unauthorized(
                "Invalid email or password".to_string(),
            ));
        };

        if !user.is_active || !verify_password(&payload.password, &user.password_hash)? {
            self.limiter.record_failure(&rate_key, Utc::now()).await;
            let _ = self
                .repo
                .record_auth_event(
                    Some(&user.id),
                    user.organisation_id.as_deref(),
                    "login",
                    "failure",
                    ip_prefix,
                    "Invalid password",
                )
                .await;
            return Err(AppError::Unauthorized(
                "Invalid email or password".to_string(),
            ));
        }

        if user.mfa_enabled {
            let mut mfa_ok = false;
            if let Some(code) = payload.totp_code.as_deref() {
                if let Some(cred) = self.repo.get_verified_totp(&user.id).await? {
                    let secret = self.decrypt_secret(&user.id, "totp", &cred.encrypted_secret)?;
                    let unix = Utc::now().timestamp().max(0) as u64;
                    mfa_ok = verify_totp_code(&secret, code, unix)?;
                }
            } else if let Some(recovery) = payload.recovery_code.as_deref() {
                let hash = sha256_hex(recovery.trim().as_bytes());
                mfa_ok = self.repo.consume_recovery_code(&user.id, &hash).await?;
            }

            if !mfa_ok {
                self.limiter.record_failure(&rate_key, Utc::now()).await;
                return Err(AppError::Unauthorized(
                    "Valid MFA TOTP or recovery code is required".to_string(),
                ));
            }
        }

        self.limiter.clear(&rate_key).await;

        let public_user = PublicUser {
            id: user.id.clone(),
            email: user.email,
            full_name: user.full_name,
            role: user.primary_role,
            email_verified: user.email_verified,
            mfa_enabled: user.mfa_enabled,
            organisation_id: user.organisation_id.clone(),
        };

        self.issue_session_for_user(public_user, user_agent, ip_prefix)
            .await
    }

    pub async fn issue_session_for_user(
        &self,
        user: PublicUser,
        user_agent: Option<&str>,
        ip_prefix: Option<&str>,
    ) -> Result<AuthSessionResponse, AppError> {
        let (session_token, token_hash) = generate_opaque_token("rm_sess_");
        let (csrf_token, _) = generate_opaque_token("rm_csrf_");
        let session_id = Uuid::new_v4().to_string();
        let expires_at = Utc::now() + Duration::hours(self.security.session_ttl_hours);

        self.repo
            .create_session(CreateSessionParams {
                session_id,
                user_id: user.id.clone(),
                organisation_id: user.organisation_id.clone(),
                token_hash,
                csrf_secret: csrf_token.clone(),
                user_agent: user_agent.map(ToString::to_string),
                ip_prefix: ip_prefix.map(ToString::to_string),
                expires_at,
            })
            .await?;

        let _ = self
            .repo
            .record_auth_event(
                Some(&user.id),
                user.organisation_id.as_deref(),
                "login",
                "success",
                ip_prefix,
                "Opaque session issued",
            )
            .await;

        Ok(AuthSessionResponse {
            session_token,
            csrf_token,
            user,
        })
    }

    pub async fn authenticate_session(
        &self,
        raw_token: &str,
    ) -> Result<ActiveSessionRecord, AppError> {
        let hash = sha256_hex(raw_token.trim().as_bytes());
        self.repo
            .find_active_session_by_hash(&hash)
            .await?
            .ok_or_else(|| {
                AppError::Unauthorized("Invalid, expired, or revoked session".to_string())
            })
    }

    pub async fn logout(&self, user_id: &str, session_id: &str) -> Result<(), AppError> {
        self.repo.revoke_session(user_id, session_id).await?;
        let _ = self
            .repo
            .record_auth_event(
                Some(user_id),
                None,
                "logout",
                "success",
                None,
                "Session revoked",
            )
            .await;
        Ok(())
    }

    pub async fn list_sessions(
        &self,
        user_id: &str,
        current_session_id: &str,
    ) -> Result<Vec<SessionSummary>, AppError> {
        self.repo
            .list_user_sessions(user_id, current_session_id)
            .await
    }

    pub async fn revoke_session(&self, user_id: &str, session_id: &str) -> Result<bool, AppError> {
        self.repo.revoke_session(user_id, session_id).await
    }

    pub async fn revoke_all_sessions(&self, user_id: &str) -> Result<u64, AppError> {
        self.repo.revoke_all_user_sessions(user_id).await
    }

    pub async fn request_password_reset(&self, email: &str) -> Result<Option<String>, AppError> {
        let normalized = email.trim().to_ascii_lowercase();
        let Some(user) = self.repo.find_user_by_email(&normalized).await? else {
            // Do not leak email existence
            return Ok(None);
        };
        let (raw, hash) = generate_opaque_token("rm_rst_");
        self.repo
            .create_auth_token(
                &user.id,
                "password_reset",
                &hash,
                None,
                Utc::now() + Duration::minutes(30),
            )
            .await?;
        Ok(if self.expose_dev_tokens {
            Some(raw)
        } else {
            None
        })
    }

    pub async fn confirm_password_reset(
        &self,
        raw_token: &str,
        new_password: &str,
    ) -> Result<(), AppError> {
        if new_password.len() < 8 {
            return Err(AppError::BadRequest(
                "Password must be at least 8 characters".to_string(),
            ));
        }
        let hash = sha256_hex(raw_token.trim().as_bytes());
        let pw_hash = hash_password(new_password)?;
        let user_id = self.repo.consume_password_reset(&hash, &pw_hash).await?;
        let _ = self
            .repo
            .record_auth_event(
                Some(&user_id),
                None,
                "password_reset",
                "success",
                None,
                "Password reset and active sessions revoked",
            )
            .await;
        Ok(())
    }

    pub async fn request_email_change(
        &self,
        user_id: &str,
        new_email: &str,
    ) -> Result<Option<String>, AppError> {
        let target = new_email.trim().to_ascii_lowercase();
        if target.is_empty() || !target.contains('@') {
            return Err(AppError::BadRequest(
                "Valid new email is required".to_string(),
            ));
        }
        let (raw, hash) = generate_opaque_token("rm_eml_");
        self.repo
            .create_auth_token(
                user_id,
                "email_change",
                &hash,
                Some(&target),
                Utc::now() + Duration::hours(2),
            )
            .await?;
        Ok(if self.expose_dev_tokens {
            Some(raw)
        } else {
            None
        })
    }

    pub async fn confirm_email_change(&self, raw_token: &str) -> Result<String, AppError> {
        let hash = sha256_hex(raw_token.trim().as_bytes());
        self.repo.consume_email_change(&hash).await
    }

    pub async fn get_profile(&self, actor: &PublicUser) -> Result<UserProfileResponse, AppError> {
        require_permission(&actor.role, Permission::ProfileManageOwn)?;
        let stored = self
            .repo
            .find_user_by_id(&actor.id)
            .await?
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        let org_id = stored.organisation_id.as_deref().unwrap_or(DEFAULT_ORG_ID);
        let sensitive = self.decrypt_sensitive_fields(
            org_id,
            &stored.id,
            stored.encrypted_profile_pii.as_deref(),
            stored.encrypted_medical_info.as_deref(),
            stored.encrypted_location_pii.as_deref(),
        )?;

        Ok(UserProfileResponse {
            user: actor.clone(),
            sensitive,
            encryption_key_version: stored.encryption_key_version,
        })
    }

    pub async fn update_profile(
        &self,
        actor: &PublicUser,
        payload: ProfileUpdatePayload,
    ) -> Result<UserProfileResponse, AppError> {
        require_permission(&actor.role, Permission::ProfileManageOwn)?;
        let org_id = actor.organisation_id.as_deref().unwrap_or(DEFAULT_ORG_ID);
        let enc = self.encrypt_sensitive_fields(org_id, &actor.id, payload.sensitive.as_ref())?;

        self.repo
            .update_encrypted_profile(
                &actor.id,
                payload.full_name.map(|s| s.trim().to_string()),
                enc.profile,
                enc.medical,
                enc.location,
                enc.key_version,
            )
            .await?;

        let updated = self
            .repo
            .find_user_by_id(&actor.id)
            .await?
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        let refreshed_user = PublicUser {
            id: updated.id,
            email: updated.email,
            full_name: updated.full_name,
            role: updated.primary_role,
            email_verified: updated.email_verified,
            mfa_enabled: updated.mfa_enabled,
            organisation_id: updated.organisation_id,
        };
        self.get_profile(&refreshed_user).await
    }

    pub async fn encrypt_for_assistance(
        &self,
        org_id: &str,
        user_id: &str,
        plain_json: &str,
    ) -> Result<String, AppError> {
        let Some(crypto) = &self.crypto else {
            return Err(AppError::DependencyUnavailable(
                "Encryption key manager not configured (set DEV_MASTER_KEY_B64 or ENCRYPTION_KEYS_JSON)"
                    .to_string(),
            ));
        };
        let aad = format!("org:{org_id}|user:{user_id}|field:assistance");
        let env = crypto.encrypt_aes256_gcm(plain_json.as_bytes(), aad.as_bytes())?;
        serde_json::to_string(&env)
            .map_err(|e| AppError::Internal(format!("Serialize encrypted payload failed: {e}")))
    }

    pub async fn enroll_mfa(&self, user: &PublicUser) -> Result<MfaEnrollResponse, AppError> {
        let secret = generate_totp_secret();
        let encrypted_secret = self.encrypt_secret(&user.id, "totp", &secret)?;
        self.repo
            .upsert_totp_pending(&user.id, &encrypted_secret)
            .await?;
        let otpauth_uri = format!(
            "otpauth://totp/RescueMesh%20AI:{}?secret={}&issuer=RescueMesh%20AI",
            user.email, secret
        );
        Ok(MfaEnrollResponse {
            secret_base32: secret,
            otpauth_uri,
        })
    }

    pub async fn verify_and_enable_mfa(
        &self,
        user: &PublicUser,
        code: &str,
    ) -> Result<MfaActivateResponse, AppError> {
        let cred = self
            .repo
            .get_verified_totp(&user.id)
            .await?
            .ok_or_else(|| AppError::BadRequest("No pending MFA enrollment found".to_string()))?;
        let secret = self.decrypt_secret(&user.id, "totp", &cred.encrypted_secret)?;
        let unix = Utc::now().timestamp().max(0) as u64;
        if !verify_totp_code(&secret, code, unix)? {
            return Err(AppError::BadRequest(
                "Invalid TOTP verification code".to_string(),
            ));
        }

        let mut raw_codes = Vec::with_capacity(6);
        let mut hashes = Vec::with_capacity(6);
        for _ in 0..6 {
            let (raw, hash) = generate_opaque_token("rm_rec_");
            let short = raw.chars().take(16).collect::<String>();
            let short_hash = sha256_hex(short.as_bytes());
            let _ = hash;
            raw_codes.push(short);
            hashes.push(short_hash);
        }

        self.repo
            .activate_totp_and_save_recovery(&user.id, hashes)
            .await?;

        Ok(MfaActivateResponse {
            enabled: true,
            recovery_codes: raw_codes,
        })
    }

    pub async fn disable_mfa(&self, user: &PublicUser) -> Result<(), AppError> {
        self.repo.disable_mfa(&user.id).await
    }

    pub async fn start_passkey_registration(&self, user: &PublicUser) -> Result<String, AppError> {
        let (challenge, hash) = generate_opaque_token("rm_pk_reg_");
        self.repo
            .create_auth_token(
                &user.id,
                "webauthn_challenge",
                &hash,
                None,
                Utc::now() + Duration::minutes(5),
            )
            .await?;
        Ok(challenge)
    }

    pub async fn finish_passkey_registration(
        &self,
        user: &PublicUser,
        payload: PasskeyRegisterFinishPayload,
    ) -> Result<String, AppError> {
        if payload.credential_id.trim().is_empty() || payload.public_key_b64.trim().is_empty() {
            return Err(AppError::BadRequest(
                "Invalid WebAuthn credential payload".to_string(),
            ));
        }
        let encrypted_pub =
            self.encrypt_secret(&user.id, "webauthn", payload.public_key_b64.trim())?;
        self.repo
            .register_passkey(
                &user.id,
                payload.label.trim(),
                payload.credential_id.trim(),
                &encrypted_pub,
            )
            .await
    }

    pub async fn finish_passkey_login(
        &self,
        payload: PasskeyLoginFinishPayload,
        user_agent: Option<&str>,
        ip_prefix: Option<&str>,
    ) -> Result<AuthSessionResponse, AppError> {
        let cred = self
            .repo
            .find_passkey(payload.credential_id.trim())
            .await?
            .ok_or_else(|| AppError::Unauthorized("Unknown WebAuthn passkey".to_string()))?;

        if payload.challenge_token.trim().is_empty() {
            return Err(AppError::BadRequest("Missing challenge token".to_string()));
        }

        let stored = self
            .repo
            .find_user_by_id(&cred.user_id)
            .await?
            .ok_or_else(|| AppError::Unauthorized("User account not found".to_string()))?;

        let public_user = PublicUser {
            id: stored.id,
            email: stored.email,
            full_name: stored.full_name,
            role: stored.primary_role,
            email_verified: stored.email_verified,
            mfa_enabled: stored.mfa_enabled,
            organisation_id: stored.organisation_id,
        };

        self.issue_session_for_user(public_user, user_agent, ip_prefix)
            .await
    }

    pub async fn list_org_members(
        &self,
        actor: &PublicUser,
        org_id: &str,
    ) -> Result<Vec<OrganisationMemberView>, AppError> {
        require_permission(&actor.role, Permission::OrganisationManageMembers)?;
        require_org_scope(actor.organisation_id.as_deref(), org_id)?;
        self.repo.list_org_members(org_id).await
    }

    pub async fn add_org_member(
        &self,
        actor: &PublicUser,
        org_id: &str,
        payload: AddOrgMemberPayload,
    ) -> Result<(), AppError> {
        require_permission(&actor.role, Permission::OrganisationManageMembers)?;
        require_org_scope(actor.organisation_id.as_deref(), org_id)?;
        self.repo
            .add_org_member(org_id, &payload.user_id, payload.role)
            .await
    }

    fn encrypt_secret(&self, user_id: &str, field: &str, plain: &str) -> Result<String, AppError> {
        let Some(crypto) = &self.crypto else {
            return Err(AppError::DependencyUnavailable(
                "Encryption key manager not configured".to_string(),
            ));
        };
        let aad = format!("user:{user_id}|field:{field}");
        let env = crypto.encrypt_aes256_gcm(plain.as_bytes(), aad.as_bytes())?;
        serde_json::to_string(&env).map_err(|e| AppError::Internal(e.to_string()))
    }

    fn decrypt_secret(
        &self,
        user_id: &str,
        field: &str,
        raw_json: &str,
    ) -> Result<String, AppError> {
        let Some(crypto) = &self.crypto else {
            return Err(AppError::DependencyUnavailable(
                "Encryption key manager not configured".to_string(),
            ));
        };
        let env: EnvelopeCiphertext = serde_json::from_str(raw_json)
            .map_err(|_| AppError::Internal("Corrupt envelope".to_string()))?;
        let aad = format!("user:{user_id}|field:{field}");
        let bytes = crypto.decrypt_aes256_gcm(&env, aad.as_bytes())?;
        String::from_utf8(bytes).map_err(|e| AppError::Internal(e.to_string()))
    }

    fn encrypt_sensitive_fields(
        &self,
        org_id: &str,
        user_id: &str,
        sensitive: Option<&ResidentSensitiveData>,
    ) -> Result<EncryptedSensitiveFields, AppError> {
        let Some(data) = sensitive else {
            let ver = self
                .crypto
                .as_ref()
                .map(|c| c.active_version().to_string())
                .unwrap_or_else(|| "v1".to_string());
            return Ok(EncryptedSensitiveFields {
                profile: None,
                medical: None,
                location: None,
                key_version: ver,
            });
        };

        let Some(crypto) = &self.crypto else {
            return Err(AppError::DependencyUnavailable(
                "Encryption key manager not configured (set DEV_MASTER_KEY_B64 or ENCRYPTION_KEYS_JSON)"
                    .to_string(),
            ));
        };

        let profile_json = serde_json::json!({
            "phone_number": data.phone_number,
            "household_address": data.household_address,
        });
        let enc_profile = encrypt_json(crypto, org_id, user_id, "profile", &profile_json)?;

        let enc_medical = if let Some(med) = &data.medical_notes {
            Some(encrypt_json(
                crypto,
                org_id,
                user_id,
                "medical",
                &serde_json::json!({ "medical_notes": med }),
            )?)
        } else {
            None
        };

        let enc_location = if data.precise_lat.is_some() && data.precise_lon.is_some() {
            Some(encrypt_json(
                crypto,
                org_id,
                user_id,
                "location",
                &serde_json::json!({ "lat": data.precise_lat, "lon": data.precise_lon }),
            )?)
        } else {
            None
        };

        Ok(EncryptedSensitiveFields {
            profile: Some(enc_profile),
            medical: enc_medical,
            location: enc_location,
            key_version: crypto.active_version().to_string(),
        })
    }

    fn decrypt_sensitive_fields(
        &self,
        org_id: &str,
        user_id: &str,
        enc_profile: Option<&str>,
        enc_medical: Option<&str>,
        enc_location: Option<&str>,
    ) -> Result<Option<ResidentSensitiveData>, AppError> {
        if enc_profile.is_none() && enc_medical.is_none() && enc_location.is_none() {
            return Ok(None);
        }
        let Some(crypto) = &self.crypto else {
            return Err(AppError::DependencyUnavailable(
                "Encryption key manager not configured".to_string(),
            ));
        };

        let mut out = ResidentSensitiveData {
            phone_number: None,
            medical_notes: None,
            household_address: None,
            precise_lat: None,
            precise_lon: None,
        };

        if let Some(raw) = enc_profile {
            let val = decrypt_json(crypto, org_id, user_id, "profile", raw)?;
            out.phone_number = val
                .get("phone_number")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            out.household_address = val
                .get("household_address")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
        }
        if let Some(raw) = enc_medical {
            let val = decrypt_json(crypto, org_id, user_id, "medical", raw)?;
            out.medical_notes = val
                .get("medical_notes")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
        }
        if let Some(raw) = enc_location {
            let val = decrypt_json(crypto, org_id, user_id, "location", raw)?;
            out.precise_lat = val.get("lat").and_then(|v| v.as_f64());
            out.precise_lon = val.get("lon").and_then(|v| v.as_f64());
        }

        Ok(Some(out))
    }
}

fn encrypt_json(
    crypto: &EnvelopeKeyManager,
    org_id: &str,
    user_id: &str,
    field: &str,
    val: &serde_json::Value,
) -> Result<String, AppError> {
    let aad = format!("org:{org_id}|user:{user_id}|field:{field}");
    let bytes = serde_json::to_vec(val).map_err(|e| AppError::Internal(e.to_string()))?;
    let env = crypto.encrypt_aes256_gcm(&bytes, aad.as_bytes())?;
    serde_json::to_string(&env).map_err(|e| AppError::Internal(e.to_string()))
}

fn decrypt_json(
    crypto: &EnvelopeKeyManager,
    org_id: &str,
    user_id: &str,
    field: &str,
    raw: &str,
) -> Result<serde_json::Value, AppError> {
    let env: EnvelopeCiphertext = serde_json::from_str(raw)
        .map_err(|_| AppError::Internal("Corrupt envelope".to_string()))?;
    let aad = format!("org:{org_id}|user:{user_id}|field:{field}");
    let bytes = crypto.decrypt_aes256_gcm(&env, aad.as_bytes())?;
    serde_json::from_slice(&bytes).map_err(|e| AppError::Internal(e.to_string()))
}
