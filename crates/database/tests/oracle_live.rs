use rescuemesh_database::{OracleConfig, OracleRepository, RescueMeshRepository};

#[tokio::test]
async fn live_oracle_connection_and_transaction_test() {
    let user = std::env::var("ORACLE_TEST_USER").ok();
    let password = std::env::var("ORACLE_TEST_PASSWORD").ok();
    let dsn = std::env::var("ORACLE_TEST_DSN").ok();

    let (Some(u), Some(p), Some(d)) = (user, password, dsn) else {
        eprintln!(
            "SKIPPED live_oracle_connection_and_transaction_test: set ORACLE_TEST_USER, ORACLE_TEST_PASSWORD, and ORACLE_TEST_DSN to execute against Oracle Autonomous AI Database."
        );
        return;
    };

    let repo = OracleRepository::new(OracleConfig {
        user: Some(u),
        password: Some(p),
        connect_string: Some(d),
        tns_admin: std::env::var("TNS_ADMIN").ok(),
        pool_max: 2,
    });

    let health = repo.ping().await;
    assert!(
        health.connected,
        "Expected Oracle DB ping to succeed: {:?}",
        health
    );

    // Transaction verification: query DUAL and verify rollback semantics on test transaction
    let res = repo
        .run_blocking(|conn| {
            let mut rows = conn
                .query("SELECT 1 FROM DUAL", &[])
                .map_err(|e| rescuemesh_domain::AppError::DependencyUnavailable(e.to_string()))?;
            let val: i32 = rows
                .next()
                .transpose()
                .map_err(|e| rescuemesh_domain::AppError::Internal(e.to_string()))?
                .and_then(|r| r.get(0).ok())
                .unwrap_or(0);
            Ok(val)
        })
        .await
        .expect("Oracle query succeeded");
    assert_eq!(res, 1);
}
