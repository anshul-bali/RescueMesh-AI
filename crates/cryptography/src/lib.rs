use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, Mac};
use rescuemesh_domain::AppError;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use subtle::ConstantTimeEq;
use uuid::Uuid;

type HmacSha1 = Hmac<Sha1>;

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

/// Generate a high-entropy opaque token (32 bytes = 256 bits) and its SHA-256 hex digest.
/// Only the SHA-256 hash is persisted in Oracle Database.
pub fn generate_opaque_token(prefix: &str) -> (String, String) {
    let mut bytes = [0_u8; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    let raw = format!("{prefix}{}", URL_SAFE_NO_PAD.encode(bytes));
    let digest = sha256_hex(raw.as_bytes());
    (raw, digest)
}

pub fn sha256_hex(input: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input);
    let out = hasher.finalize();
    out.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

fn random_bytes_12() -> [u8; 12] {
    let mut nonce = [0_u8; 12];
    nonce[..12].copy_from_slice(&Uuid::new_v4().as_bytes()[..12]);
    nonce
}

fn random_bytes_32() -> [u8; 32] {
    let mut key = [0_u8; 32];
    key[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    key[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    key
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EnvelopeCiphertext {
    pub key_version: String,
    pub wrapped_dek_b64: String,
    pub dek_nonce_b64: String,
    pub data_nonce_b64: String,
    pub ciphertext_b64: String,
}

/// Envelope key manager supporting versioned keys and rotation.
/// Production deployments map `KeyRing` to OCI Vault / KMS wrap & unwrap APIs;
/// development environments load keys from `ENCRYPTION_KEYS_JSON` or `DEV_MASTER_KEY_B64` (never hardcoded).
#[derive(Clone)]
pub struct EnvelopeKeyManager {
    active_version: String,
    keys: HashMap<String, [u8; 32]>,
}

impl std::fmt::Debug for EnvelopeKeyManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnvelopeKeyManager")
            .field("active_version", &self.active_version)
            .field("loaded_versions", &self.keys.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl EnvelopeKeyManager {
    pub fn from_env() -> Result<Option<Self>, AppError> {
        let active_version = std::env::var("ENCRYPTION_ACTIVE_KEY_VERSION")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "v1".to_string());

        let mut keys = HashMap::new();
        if let Ok(raw_map) = std::env::var("ENCRYPTION_KEYS_JSON") {
            if !raw_map.trim().is_empty() {
                let parsed: HashMap<String, String> =
                    serde_json::from_str(&raw_map).map_err(|e| {
                        AppError::Internal(format!("Invalid ENCRYPTION_KEYS_JSON: {e}"))
                    })?;
                for (ver, b64) in parsed {
                    keys.insert(ver, decode_32_byte_key(&b64)?);
                }
            }
        }

        if let Ok(single_b64) = std::env::var("DEV_MASTER_KEY_B64") {
            if !single_b64.trim().is_empty() && !keys.contains_key(&active_version) {
                keys.insert(active_version.clone(), decode_32_byte_key(&single_b64)?);
            }
        }

        if keys.is_empty() {
            return Ok(None);
        }

        if !keys.contains_key(&active_version) {
            return Err(AppError::Internal(format!(
                "Active encryption key version '{active_version}' is missing from key ring"
            )));
        }

        Ok(Some(Self {
            active_version,
            keys,
        }))
    }

    pub fn from_key_map(
        active_version: String,
        raw_keys: HashMap<String, [u8; 32]>,
    ) -> Result<Self, AppError> {
        if !raw_keys.contains_key(&active_version) {
            return Err(AppError::Internal(format!(
                "Active version '{active_version}' not found in key map"
            )));
        }
        Ok(Self {
            active_version,
            keys: raw_keys,
        })
    }

    pub fn active_version(&self) -> &str {
        &self.active_version
    }

    pub fn encrypt_aes256_gcm(
        &self,
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<EnvelopeCiphertext, AppError> {
        let kek_bytes = self
            .keys
            .get(&self.active_version)
            .ok_or_else(|| AppError::Internal("Active KEK unavailable".to_string()))?;

        // Generate a per-record 256-bit Data Encryption Key (DEK)
        let dek = random_bytes_32();
        let data_nonce_bytes = random_bytes_12();
        let dek_nonce_bytes = random_bytes_12();

        let data_cipher = Aes256Gcm::new_from_slice(&dek)
            .map_err(|e| AppError::Internal(format!("DEK cipher init failed: {e}")))?;
        let ciphertext = data_cipher
            .encrypt(
                Nonce::from_slice(&data_nonce_bytes),
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| AppError::Internal("AES-256-GCM encryption failed".to_string()))?;

        let kek_cipher = Aes256Gcm::new_from_slice(kek_bytes)
            .map_err(|e| AppError::Internal(format!("KEK cipher init failed: {e}")))?;
        let wrapped_dek = kek_cipher
            .encrypt(
                Nonce::from_slice(&dek_nonce_bytes),
                Payload {
                    msg: &dek,
                    aad: self.active_version.as_bytes(),
                },
            )
            .map_err(|_| AppError::Internal("DEK wrapping failed".to_string()))?;

        Ok(EnvelopeCiphertext {
            key_version: self.active_version.clone(),
            wrapped_dek_b64: URL_SAFE_NO_PAD.encode(wrapped_dek),
            dek_nonce_b64: URL_SAFE_NO_PAD.encode(dek_nonce_bytes),
            data_nonce_b64: URL_SAFE_NO_PAD.encode(data_nonce_bytes),
            ciphertext_b64: URL_SAFE_NO_PAD.encode(ciphertext),
        })
    }

    pub fn decrypt_aes256_gcm(
        &self,
        env: &EnvelopeCiphertext,
        aad: &[u8],
    ) -> Result<Vec<u8>, AppError> {
        let kek_bytes = self.keys.get(&env.key_version).ok_or_else(|| {
            AppError::Internal(format!(
                "Unknown encryption key version '{}'",
                env.key_version
            ))
        })?;

        let wrapped_dek = URL_SAFE_NO_PAD
            .decode(&env.wrapped_dek_b64)
            .map_err(|_| AppError::BadRequest("Tampered wrapped DEK encoding".to_string()))?;
        let dek_nonce = URL_SAFE_NO_PAD
            .decode(&env.dek_nonce_b64)
            .map_err(|_| AppError::BadRequest("Tampered DEK nonce encoding".to_string()))?;
        let data_nonce = URL_SAFE_NO_PAD
            .decode(&env.data_nonce_b64)
            .map_err(|_| AppError::BadRequest("Tampered data nonce encoding".to_string()))?;
        let ciphertext = URL_SAFE_NO_PAD
            .decode(&env.ciphertext_b64)
            .map_err(|_| AppError::BadRequest("Tampered ciphertext encoding".to_string()))?;

        if dek_nonce.len() != 12 || data_nonce.len() != 12 {
            return Err(AppError::Unauthorized(
                "Invalid AES-GCM nonce length".to_string(),
            ));
        }

        let kek_cipher = Aes256Gcm::new_from_slice(kek_bytes)
            .map_err(|e| AppError::Internal(format!("KEK init failed: {e}")))?;
        let dek_bytes = kek_cipher
            .decrypt(
                Nonce::from_slice(&dek_nonce),
                Payload {
                    msg: &wrapped_dek,
                    aad: env.key_version.as_bytes(),
                },
            )
            .map_err(|_| {
                AppError::Unauthorized("Envelope DEK authentication failed".to_string())
            })?;

        let data_cipher = Aes256Gcm::new_from_slice(&dek_bytes)
            .map_err(|_| AppError::Unauthorized("Invalid decrypted DEK".to_string()))?;
        data_cipher
            .decrypt(
                Nonce::from_slice(&data_nonce),
                Payload {
                    msg: &ciphertext,
                    aad,
                },
            )
            .map_err(|_| {
                AppError::Unauthorized(
                    "Ciphertext integrity or AAD verification failed".to_string(),
                )
            })
    }

    pub fn rotate_envelope(
        &self,
        env: &EnvelopeCiphertext,
        aad: &[u8],
    ) -> Result<EnvelopeCiphertext, AppError> {
        let plaintext = self.decrypt_aes256_gcm(env, aad)?;
        self.encrypt_aes256_gcm(&plaintext, aad)
    }
}

fn decode_32_byte_key(b64: &str) -> Result<[u8; 32], AppError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(b64.trim())
        .or_else(|_| base64::engine::general_purpose::STANDARD.decode(b64.trim()))
        .map_err(|e| AppError::Internal(format!("Invalid base64 master key: {e}")))?;
    if bytes.len() != 32 {
        return Err(AppError::Internal(format!(
            "Master key must be 32 bytes (256 bits), got {}",
            bytes.len()
        )));
    }
    let mut out = [0_u8; 32];
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// Generate a Base32-encoded TOTP secret (160 bits)
pub fn generate_totp_secret() -> String {
    let mut raw = [0_u8; 20];
    raw[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    raw[16..20].copy_from_slice(&Uuid::new_v4().as_bytes()[..4]);
    BASE32_NOPAD.encode(&raw)
}

/// RFC 6238 TOTP verification allowing +/- 1 time step (30s window)
pub fn verify_totp_code(secret_b32: &str, code: &str, unix_secs: u64) -> Result<bool, AppError> {
    let trimmed = code.trim().replace(' ', "");
    if trimmed.len() != 6 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Ok(false);
    }
    let secret = BASE32_NOPAD
        .decode(secret_b32.trim().to_ascii_uppercase().as_bytes())
        .map_err(|_| AppError::Internal("Invalid stored TOTP base32 secret".to_string()))?;

    let step = unix_secs / 30;
    for offset in [-1_i64, 0, 1] {
        let candidate_step = (step as i64 + offset).max(0) as u64;
        let expected = hotp_6(&secret, candidate_step)?;
        if constant_time_eq(&expected, &trimmed) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn hotp_6(secret: &[u8], counter: u64) -> Result<String, AppError> {
    let mut mac = <HmacSha1 as Mac>::new_from_slice(secret)
        .map_err(|e| AppError::Internal(format!("HMAC key init failed: {e}")))?;
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = (digest[19] & 0x0f) as usize;
    let bin_code = ((u32::from(digest[offset]) & 0x7f) << 24)
        | (u32::from(digest[offset + 1]) << 16)
        | (u32::from(digest[offset + 2]) << 8)
        | u32::from(digest[offset + 3]);
    Ok(format!("{:06}", bin_code % 1_000_000))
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

    #[test]
    fn envelope_encryption_roundtrip_tamper_detection_and_rotation() {
        let mut keys = HashMap::new();
        keys.insert("v1".to_string(), [0x11_u8; 32]);
        keys.insert("v2".to_string(), [0x22_u8; 32]);

        let mgr_v1 = EnvelopeKeyManager::from_key_map("v1".to_string(), keys.clone()).unwrap();
        let aad = b"org:lower-basin|user:u-1|field:medical";
        let secret_msg = br#"{"medication":"insulin","mobility":"wheelchair"}"#;

        let encrypted_1 = mgr_v1.encrypt_aes256_gcm(secret_msg, aad).unwrap();
        let encrypted_2 = mgr_v1.encrypt_aes256_gcm(secret_msg, aad).unwrap();
        assert_ne!(encrypted_1.data_nonce_b64, encrypted_2.data_nonce_b64);
        assert_ne!(encrypted_1.ciphertext_b64, encrypted_2.ciphertext_b64);

        let decrypted = mgr_v1.decrypt_aes256_gcm(&encrypted_1, aad).unwrap();
        assert_eq!(decrypted, secret_msg);

        // Wrong AAD must fail (prevents cross-user / cross-org ciphertext transplant)
        assert!(mgr_v1
            .decrypt_aes256_gcm(&encrypted_1, b"org:other|user:u-2")
            .is_err());

        // Ciphertext tampering must fail AEAD verification
        let mut tampered = encrypted_1.clone();
        let mut bytes = URL_SAFE_NO_PAD.decode(&tampered.ciphertext_b64).unwrap();
        bytes[0] ^= 0xff;
        tampered.ciphertext_b64 = URL_SAFE_NO_PAD.encode(bytes);
        assert!(mgr_v1.decrypt_aes256_gcm(&tampered, aad).is_err());

        // Key rotation v1 -> v2
        let mgr_v2 = EnvelopeKeyManager::from_key_map("v2".to_string(), keys).unwrap();
        let rotated = mgr_v2.rotate_envelope(&encrypted_1, aad).unwrap();
        assert_eq!(rotated.key_version, "v2");
        assert_eq!(
            mgr_v2.decrypt_aes256_gcm(&rotated, aad).unwrap(),
            secret_msg
        );
    }

    #[test]
    fn totp_generation_and_verification() {
        let secret = generate_totp_secret();
        let decoded = BASE32_NOPAD.decode(secret.as_bytes()).unwrap();
        let ts = 1_765_000_000_u64;
        let code = hotp_6(&decoded, ts / 30).unwrap();
        assert!(verify_totp_code(&secret, &code, ts).unwrap());
        assert!(!verify_totp_code(&secret, "000000", ts).unwrap());
    }
}
