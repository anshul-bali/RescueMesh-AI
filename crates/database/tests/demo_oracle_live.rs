use rescuemesh_database::{OracleConfig, OracleRepository, RescueMeshRepository};

/// Verifies dedicated Demo Oracle Autonomous Database connectivity & isolation
/// when `DEMO_ORACLE_USER`, `DEMO_ORACLE_PASSWORD`, and `DEMO_ORACLE_DSN` are configured.
/// Prints `PENDING` cleanly when the separate demonstration database is not yet provisioned.
#[tokio::test]
async fn dedicated_demo_oracle_database_isolation_test() {
    let user = std::env::var("DEMO_ORACLE_USER").ok();
    let password = std::env::var("DEMO_ORACLE_PASSWORD").ok();
    let dsn = std::env::var("DEMO_ORACLE_DSN").ok();

    let (Some(u), Some(p), Some(d)) = (user, password, dsn) else {
        eprintln!(
            "PENDING dedicated_demo_oracle_database_isolation_test: separate Demo Oracle Database is not provisioned yet (set DEMO_ORACLE_USER, DEMO_ORACLE_PASSWORD, and DEMO_ORACLE_DSN to execute live demo DB checks)."
        );
        return;
    };

    // Guard against accidentally pointing Demo DB test at production credentials
    let prod_user = std::env::var("ORACLE_TEST_USER").ok();
    let prod_dsn = std::env::var("ORACLE_TEST_DSN").ok();
    if prod_user.as_deref() == Some(u.as_str()) && prod_dsn.as_deref() == Some(d.as_str()) {
        panic!("DEMO_ORACLE_* must point to a separate database/schema from production ORACLE_*");
    }

    let repo = OracleRepository::new(OracleConfig {
        user: Some(u),
        password: Some(p),
        connect_string: Some(d),
        schema: std::env::var("DEMO_ORACLE_SCHEMA").ok(),
        tns_admin: std::env::var("DEMO_TNS_ADMIN").ok(),
        pool_max: 2,
    });

    let health = repo.ping().await;
    assert!(
        health.connected,
        "Expected Demo Oracle DB ping to succeed: {:?}",
        health
    );

    let events = repo
        .list_disaster_events("org-demo-template")
        .await
        .expect("list_disaster_events from dedicated Demo Oracle DB");
    assert!(
        !events.is_empty(),
        "Expected seeded synthetic DISASTER_EVENTS inside Demo Oracle DB"
    );
    let sources = repo
        .list_evidence_sources("org-demo-template")
        .await
        .expect("list_evidence_sources from Demo Oracle DB");
    assert!(
        !sources.is_empty(),
        "Expected seeded synthetic EVIDENCE_SOURCES inside Demo Oracle DB"
    );

    // Verify per-visitor multi-sandbox isolation (two sandboxes can hold resident@demo.rescuemesh.ai concurrently)
    let org_a = format!(
        "demo-v-testa-{}",
        &uuid::Uuid::new_v4().simple().to_string()[..6]
    );
    let org_b = format!(
        "demo-v-testb-{}",
        &uuid::Uuid::new_v4().simple().to_string()[..6]
    );
    repo.ensure_organisation(
        &org_a,
        &org_a,
        "Demo Sandbox A",
        "synthetic_visitor_sandbox",
    )
    .await
    .expect("create visitor sandbox A");
    repo.ensure_organisation(
        &org_b,
        &org_b,
        "Demo Sandbox B",
        "synthetic_visitor_sandbox",
    )
    .await
    .expect("create visitor sandbox B");

    let clean = || async {
        let _ = repo.purge_organisation(&org_a).await;
        let _ = repo.purge_organisation(&org_b).await;
    };

    let user_a = repo
        .register_user(rescuemesh_database::CreateUserParams {
            id: format!("{org_a}-res"),
            email: "resident@demo.rescuemesh.ai".to_string(),
            password_hash: "!DEMO_TEST!".to_string(),
            full_name: "Maya Lin (Sandbox A)".to_string(),
            role: rescuemesh_domain::UserRole::DemoResident,
            organisation_id: org_a.clone(),
            encrypted_profile_pii: None,
            encrypted_medical_info: None,
            encrypted_location_pii: None,
            encryption_key_version: "v1".to_string(),
            verification_token_hash: format!("hash-a-{}", uuid::Uuid::new_v4().simple()),
            verification_expires_at: chrono::Utc::now() + chrono::Duration::hours(1),
        })
        .await
        .expect("register resident@demo.rescuemesh.ai in sandbox A");
    let user_b = repo
        .register_user(rescuemesh_database::CreateUserParams {
            id: format!("{org_b}-res"),
            email: "resident@demo.rescuemesh.ai".to_string(),
            password_hash: "!DEMO_TEST!".to_string(),
            full_name: "Maya Lin (Sandbox B)".to_string(),
            role: rescuemesh_domain::UserRole::DemoResident,
            organisation_id: org_b.clone(),
            encrypted_profile_pii: None,
            encrypted_medical_info: None,
            encrypted_location_pii: None,
            encryption_key_version: "v1".to_string(),
            verification_token_hash: format!("hash-b-{}", uuid::Uuid::new_v4().simple()),
            verification_expires_at: chrono::Utc::now() + chrono::Duration::hours(1),
        })
        .await
        .expect("register resident@demo.rescuemesh.ai concurrently in sandbox B");

    // Verify sandbox A write is invisible to sandbox B
    let evt_a = repo
        .create_disaster_event(
            &org_a,
            &rescuemesh_domain::CreateDisasterEventPayload {
                code: "TEST-A-01".to_string(),
                title: "Sandbox A Flood".to_string(),
                hazard_type: "flood".to_string(),
                sector: "Sector 7".to_string(),
                severity: "High".to_string(),
                status: Some("active".to_string()),
                is_synthetic: Some(true),
            },
        )
        .await
        .expect("create event in sandbox A");
    assert_eq!(evt_a.organisation_id, org_a);
    assert!(
        repo.list_disaster_events(&org_b)
            .await
            .expect("list sandbox B events")
            .is_empty(),
        "Sandbox B must not see Sandbox A events"
    );

    // Non-demo purge must be forbidden
    assert!(repo.purge_organisation("org-lower-basin").await.is_err());

    // Cleanup sandboxes cleanly
    clean().await;
    assert_ne!(user_a.id, user_b.id);
    assert!(repo
        .list_disaster_events(&org_a)
        .await
        .expect("post-purge check")
        .is_empty());
}
