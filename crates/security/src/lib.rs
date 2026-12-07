use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use rescuemesh_domain::{AppError, UserRole};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct SecurityConfig {
    pub jwt_secret: String,
    pub jwt_expiry_minutes: i64,
    pub refresh_expiry_days: i64,
    pub turnstile_secret_key: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AccessTokenClaims {
    pub sub: String,
    pub email: String,
    pub full_name: String,
    pub role: UserRole,
    pub jti: String,
    pub iat: usize,
    pub exp: usize,
}

pub fn issue_access_token(
    user_id: &str,
    email: &str,
    full_name: &str,
    role: UserRole,
    cfg: &SecurityConfig,
) -> Result<(String, String, DateTime<Utc>), AppError> {
    let now = Utc::now();
    let expires_at = now + Duration::minutes(cfg.jwt_expiry_minutes);
    let jti = Uuid::new_v4().to_string();

    let claims = AccessTokenClaims {
        sub: user_id.to_string(),
        email: email.to_string(),
        full_name: full_name.to_string(),
        role,
        jti: jti.clone(),
        iat: now.timestamp() as usize,
        exp: expires_at.timestamp() as usize,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(cfg.jwt_secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("JWT signing failed: {e}")))?;

    Ok((token, jti, expires_at))
}

pub fn verify_access_token(token: &str, secret: &str) -> Result<AccessTokenClaims, AppError> {
    decode::<AccessTokenClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|e| AppError::Unauthorized(format!("Invalid access token: {e}")))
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
