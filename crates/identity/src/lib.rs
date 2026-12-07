use rescuemesh_cryptography::{hash_password, verify_password};
use rescuemesh_database::OracleRepository;
use rescuemesh_domain::{AppError, PublicUser, UserRole};
use rescuemesh_security::{issue_access_token, verify_access_token, SecurityConfig};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterPayload {
    pub email: String,
    pub password: String,
    pub full_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginPayload {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthSessionResponse {
    pub token: String,
    pub user: PublicUser,
}

#[derive(Clone)]
pub struct IdentityService {
    repo: OracleRepository,
    security: SecurityConfig,
}

impl IdentityService {
    pub fn new(repo: OracleRepository, security: SecurityConfig) -> Self {
        Self { repo, security }
    }

    pub async fn register_resident(
        &self,
        payload: RegisterPayload,
    ) -> Result<AuthSessionResponse, AppError> {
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

        let password_hash = hash_password(&payload.password)?;
        let user = PublicUser {
            id: Uuid::new_v4().to_string(),
            email: email.clone(),
            full_name: full_name.clone(),
            role: UserRole::Resident,
        };

        let (token, jti, expires_at) = issue_access_token(
            &user.id,
            &email,
            &full_name,
            user.role.clone(),
            &self.security,
        )?;

        self.repo
            .create_user_with_session(user.clone(), password_hash, jti, expires_at)
            .await?;

        Ok(AuthSessionResponse { token, user })
    }

    pub async fn login(&self, payload: LoginPayload) -> Result<AuthSessionResponse, AppError> {
        let email = payload.email.trim().to_ascii_lowercase();
        if email.is_empty() || payload.password.is_empty() {
            return Err(AppError::BadRequest(
                "Email and password are required".to_string(),
            ));
        }

        let stored = self
            .repo
            .find_user_by_email(email)
            .await?
            .ok_or_else(|| AppError::Unauthorized("Invalid email or password".to_string()))?;

        if !stored.is_active || !verify_password(&payload.password, &stored.password_hash)? {
            return Err(AppError::Unauthorized(
                "Invalid email or password".to_string(),
            ));
        }

        let (token, jti, expires_at) = issue_access_token(
            &stored.id,
            &stored.email,
            &stored.full_name,
            stored.role.clone(),
            &self.security,
        )?;

        self.repo
            .create_session(stored.id.clone(), jti, expires_at)
            .await?;

        Ok(AuthSessionResponse {
            token,
            user: PublicUser {
                id: stored.id,
                email: stored.email,
                full_name: stored.full_name,
                role: stored.role,
            },
        })
    }

    pub async fn authenticate_bearer(&self, token: &str) -> Result<(PublicUser, String), AppError> {
        let claims = verify_access_token(token, &self.security.jwt_secret)?;
        let active = self.repo.is_session_active(claims.jti.clone()).await?;
        if !active {
            return Err(AppError::Unauthorized(
                "Session expired or revoked".to_string(),
            ));
        }
        Ok((
            PublicUser {
                id: claims.sub,
                email: claims.email,
                full_name: claims.full_name,
                role: claims.role,
            },
            claims.jti,
        ))
    }

    pub async fn logout(&self, jti: String) -> Result<(), AppError> {
        self.repo.revoke_session(jti).await
    }
}
