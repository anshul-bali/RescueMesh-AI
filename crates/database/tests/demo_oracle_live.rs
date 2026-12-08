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
}
