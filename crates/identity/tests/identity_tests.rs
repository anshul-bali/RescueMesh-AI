use chrono::{Duration, Utc};
use rescuemesh_cryptography::{generate_opaque_token, hotp_6, sha256_hex, EnvelopeKeyManager};
use rescuemesh_database::{
    test_repo::InMemoryTestRepository, CreateUserParams, RescueMeshRepository,
};
use rescuemesh_domain::{AppError, Permission, ResidentSensitiveData, UserRole};
use rescuemesh_identity::{
    AddOrgMemberPayload, IdentityService, LoginPayload, PasskeyLoginFinishPayload,
    PasskeyRegisterFinishPayload, ProfileUpdatePayload, RegisterPayload,
};
use rescuemesh_security::{require_org_scope, require_permission, SecurityConfig};
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

fn test_service(repo: Arc<dyn RescueMeshRepository>) -> IdentityService {
    let mut keys = HashMap::new();
    keys.insert("v1".to_string(), [0x42_u8; 32]);
    let crypto = EnvelopeKeyManager::from_key_map("v1".to_string(), keys).expect("key manager");
    IdentityService::new(
        repo,
        SecurityConfig {
            session_ttl_hours: 24,
            cookie_secure: false,
            max_failed_logins: 3,
            lockout_minutes: 15,
            turnstile_secret_key: None,
        },
        Some(crypto),
        true,
    )
}

#[tokio::test]
async fn registration_verification_encrypted_profile_and_email_change() {
    let repo = Arc::new(InMemoryTestRepository::default());
    let svc = test_service(repo);

    let reg = svc
        .register_resident(
            RegisterPayload {
                email: "maya@example.com".to_string(),
                password: "StrongPassword#2026".to_string(),
                full_name: "Maya Lin".to_string(),
                organisation_id: Some("org-lower-basin".to_string()),
                sensitive: Some(ResidentSensitiveData {
                    phone_number: Some("+1-555-0199".to_string()),
                    medical_notes: Some("Asthma inhaler".to_string()),
                    household_address: Some("418 Riverview Terrace".to_string()),
                    precise_lat: Some(17.4065),
                    precise_lon: Some(78.4772),
                }),
            },
            Some("127.0.0"),
        )
        .await
        .expect("registration");

    assert!(!reg.user.email_verified);
    assert_eq!(reg.user.role, UserRole::Resident);
    let ver_tok = reg.dev_verification_token.expect("dev token");
    svc.verify_email(&ver_tok).await.expect("email verified");

    let session = svc
        .login(
            LoginPayload {
                email: "maya@example.com".to_string(),
                password: "StrongPassword#2026".to_string(),
                totp_code: None,
                recovery_code: None,
            },
            Some("TestAgent/1.0"),
            Some("127.0.0"),
        )
        .await
        .expect("login");

    assert!(session.user.email_verified);
    let profile = svc.get_profile(&session.user).await.expect("profile");
    let sens = profile.sensitive.expect("decrypted sensitive data");
    assert_eq!(sens.medical_notes.as_deref(), Some("Asthma inhaler"));
    assert_eq!(sens.precise_lat, Some(17.4065));

    // Update profile & change email
    let updated = svc
        .update_profile(
            &session.user,
            ProfileUpdatePayload {
                full_name: Some("Maya Lin-Updated".to_string()),
                sensitive: None,
            },
        )
        .await
        .expect("profile update");
    assert_eq!(updated.user.full_name, "Maya Lin-Updated");

    let change_tok = svc
        .request_email_change(&session.user.id, "maya.new@example.com")
        .await
        .expect("email change req")
        .expect("dev token");
    let changed = svc
        .confirm_email_change(&change_tok)
        .await
        .expect("email changed");
    assert_eq!(changed, "maya.new@example.com");
}

#[tokio::test]
async fn session_lifecycle_and_revocation() {
    let repo = Arc::new(InMemoryTestRepository::default());
    let svc = test_service(repo);

    svc.register_resident(
        RegisterPayload {
            email: "sess@example.com".to_string(),
            password: "StrongPassword#2026".to_string(),
            full_name: "Session User".to_string(),
            organisation_id: None,
            sensitive: None,
        },
        None,
    )
    .await
    .unwrap();

    let s1 = svc
        .login(
            LoginPayload {
                email: "sess@example.com".to_string(),
                password: "StrongPassword#2026".to_string(),
                totp_code: None,
                recovery_code: None,
            },
            None,
            None,
        )
        .await
        .unwrap();

    let active = svc.authenticate_session(&s1.session_token).await.unwrap();
    let list = svc
        .list_sessions(&active.user.id, &active.session_id)
        .await
        .unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].current);

    svc.logout(&active.user.id, &active.session_id)
        .await
        .unwrap();
    assert!(svc.authenticate_session(&s1.session_token).await.is_err());
}

#[tokio::test]
async fn lockout_password_reset_and_expiration() {
    let repo = Arc::new(InMemoryTestRepository::default());
    let svc = test_service(repo.clone());

    let reg = svc
        .register_resident(
            RegisterPayload {
                email: "lock@example.com".to_string(),
                password: "InitialPassword#1".to_string(),
                full_name: "Lock Test".to_string(),
                organisation_id: None,
                sensitive: None,
            },
            None,
        )
        .await
        .unwrap();

    // 3 failed logins trigger account lockout (HTTP 429)
    for _ in 0..3 {
        let err = svc
            .login(
                LoginPayload {
                    email: "lock@example.com".to_string(),
                    password: "WrongPassword".to_string(),
                    totp_code: None,
                    recovery_code: None,
                },
                None,
                None,
            )
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Unauthorized(_)));
    }

    let locked = svc
        .login(
            LoginPayload {
                email: "lock@example.com".to_string(),
                password: "InitialPassword#1".to_string(),
                totp_code: None,
                recovery_code: None,
            },
            None,
            None,
        )
        .await
        .unwrap_err();
    assert!(matches!(locked, AppError::RateLimited(_)));

    // Expired reset token must be rejected
    let (expired_raw, expired_hash) = generate_opaque_token("rm_rst_");
    repo.create_auth_token(
        &reg.user.id,
        "password_reset",
        &expired_hash,
        None,
        Utc::now() - Duration::minutes(1),
    )
    .await
    .unwrap();
    assert!(svc
        .confirm_password_reset(&expired_raw, "NewPassword#2026")
        .await
        .is_err());

    // Valid reset token updates password
    let reset_tok = svc
        .request_password_reset("lock@example.com")
        .await
        .unwrap()
        .unwrap();
    svc.confirm_password_reset(&reset_tok, "NewPassword#2026")
        .await
        .unwrap();
}

#[tokio::test]
async fn mfa_passkeys_role_and_organisation_isolation() {
    let repo = Arc::new(InMemoryTestRepository::default());
    let svc = test_service(repo.clone());

    let reg = svc
        .register_resident(
            RegisterPayload {
                email: "mfa@example.com".to_string(),
                password: "StrongPassword#2026".to_string(),
                full_name: "MFA User".to_string(),
                organisation_id: Some("org-alpha".to_string()),
                sensitive: None,
            },
            None,
        )
        .await
        .unwrap();

    // Resident cannot access coordinator or admin operations or cross-org data
    assert!(require_permission(&reg.user.role, Permission::ProposalsDecide).is_err());
    assert!(require_permission(&reg.user.role, Permission::AuditRead).is_err());
    assert!(require_org_scope(reg.user.organisation_id.as_deref(), "org-beta").is_err());

    // Admin in org-alpha cannot manage org-beta
    let admin_alpha_id = Uuid::new_v4().to_string();
    let admin_user = repo
        .register_user(CreateUserParams {
            id: admin_alpha_id,
            email: "admin@alpha.example".to_string(),
            password_hash: "hash".to_string(),
            full_name: "Alpha Admin".to_string(),
            role: UserRole::Administrator,
            organisation_id: "org-alpha".to_string(),
            encrypted_profile_pii: None,
            encrypted_medical_info: None,
            encrypted_location_pii: None,
            encryption_key_version: "v1".to_string(),
            verification_token_hash: sha256_hex(b"v"),
            verification_expires_at: Utc::now() + Duration::hours(1),
        })
        .await
        .unwrap();
    assert!(svc.list_org_members(&admin_user, "org-alpha").await.is_ok());
    assert!(matches!(
        svc.list_org_members(&admin_user, "org-beta").await,
        Err(AppError::Forbidden(_))
    ));
    assert!(svc
        .add_org_member(
            &admin_user,
            "org-alpha",
            AddOrgMemberPayload {
                user_id: reg.user.id.clone(),
                role: UserRole::Coordinator,
            }
        )
        .await
        .is_ok());

    // Enroll and verify MFA TOTP + recovery code
    let enroll = svc.enroll_mfa(&reg.user).await.unwrap();
    let secret_bytes = data_encoding::BASE32_NOPAD
        .decode(enroll.secret_base32.as_bytes())
        .unwrap();
    let totp = hotp_6(&secret_bytes, (Utc::now().timestamp() as u64) / 30).unwrap();
    let activated = svc.verify_and_enable_mfa(&reg.user, &totp).await.unwrap();
    assert!(activated.enabled);
    assert_eq!(activated.recovery_codes.len(), 6);

    // Login without TOTP fails when MFA is enabled; login with recovery code succeeds once
    assert!(svc
        .login(
            LoginPayload {
                email: "mfa@example.com".to_string(),
                password: "StrongPassword#2026".to_string(),
                totp_code: None,
                recovery_code: None,
            },
            None,
            None,
        )
        .await
        .is_err());

    let recovery = activated.recovery_codes[0].clone();
    assert!(svc
        .login(
            LoginPayload {
                email: "mfa@example.com".to_string(),
                password: "StrongPassword#2026".to_string(),
                totp_code: None,
                recovery_code: Some(recovery.clone()),
            },
            None,
            None,
        )
        .await
        .is_ok());

    // Reusing the same single-use recovery code fails
    assert!(svc
        .login(
            LoginPayload {
                email: "mfa@example.com".to_string(),
                password: "StrongPassword#2026".to_string(),
                totp_code: None,
                recovery_code: Some(recovery),
            },
            None,
            None,
        )
        .await
        .is_err());

    // Optional passkey registration & login
    let pk_challenge = svc.start_passkey_registration(&reg.user).await.unwrap();
    svc.finish_passkey_registration(
        &reg.user,
        PasskeyRegisterFinishPayload {
            label: "YubiKey 5".to_string(),
            credential_id: "cred-123".to_string(),
            public_key_b64: "pk-pub-key".to_string(),
        },
    )
    .await
    .unwrap();
    let pk_sess = svc
        .finish_passkey_login(
            PasskeyLoginFinishPayload {
                credential_id: "cred-123".to_string(),
                challenge_token: pk_challenge,
            },
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(pk_sess.user.id, reg.user.id);
}
