use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rescuemesh_domain::AppError;
use uuid::Uuid;

pub fn hash_password(plain: &str) -> Result<String, AppError> {
    let entropy = Uuid::new_v4();
    let salt = SaltString::encode_b64(entropy.as_bytes())
        .map_err(|e| AppError::Internal(format!("Salt generation failed: {e}")))?;
    Argon2::default()
        .hash_password(plain.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| AppError::Internal(format!("Password hashing failed: {e}")))
}

pub fn verify_password(plain: &str, hash: &str) -> Result<bool, AppError> {
    let parsed = PasswordHash::new(hash)
        .map_err(|e| AppError::Internal(format!("Invalid stored password hash: {e}")))?;
    Ok(Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2id_roundtrip() {
        let hash = hash_password("RescueMesh#2026!").expect("hash succeeds");
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("RescueMesh#2026!", &hash).expect("verify succeeds"));
        assert!(!verify_password("wrong-password", &hash).expect("verify succeeds"));
    }
}
