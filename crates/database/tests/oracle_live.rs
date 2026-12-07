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
        schema: std::env::var("ORACLE_TEST_SCHEMA").ok(),
        tns_admin: std::env::var("TNS_ADMIN").ok(),
        pool_max: 2,
    });

    let health = repo.ping().await;
    assert!(
        health.connected,
        "Expected Oracle DB ping to succeed: {:?}",
        health
    );

    let incidents = repo
        .list_incidents("org-lower-basin")
        .await
        .expect("list_incidents from live Oracle should succeed");
    assert!(
        !incidents.is_empty(),
        "Expected seeded DISASTER_EVENTS rows in org-lower-basin"
    );

    let shelters = repo
        .list_shelters("org-lower-basin")
        .await
        .expect("list_shelters from live Oracle should succeed");
    assert!(
        !shelters.is_empty(),
        "Expected seeded SHELTERS rows in org-lower-basin"
    );

    let sources = repo
        .list_evidence_sources("org-lower-basin")
        .await
        .expect("list_evidence_sources from live Oracle should succeed");
    assert!(
        sources.len() >= 6,
        "Expected 6 seeded EVIDENCE_SOURCES rows in org-lower-basin"
    );

    let teams = repo
        .list_teams("org-lower-basin")
        .await
        .expect("list_teams from live Oracle should succeed");
    assert!(
        !teams.is_empty(),
        "Expected seeded RESPONSE_TEAMS rows in org-lower-basin"
    );

    // Transaction verification: insert inside transaction, rollback, confirm absent
    let probe_id = uuid::Uuid::new_v4().to_string();
    let probe_id_clone = probe_id.clone();
    let count_after_rollback = repo
        .run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO AUDIT_LOGS (id, organisation_id, actor_id, actor_role, action_text, outcome) \
                 VALUES (:1, 'org-lower-basin', 'test-probe', 'administrator', 'Transaction rollback probe', 'success')",
                &[&probe_id_clone],
            )
            .map_err(|e| rescuemesh_domain::AppError::DependencyUnavailable(e.to_string()))?;
            conn.rollback()
                .map_err(|e| rescuemesh_domain::AppError::Internal(e.to_string()))?;

            let mut rows = conn
                .query(
                    "SELECT COUNT(*) FROM AUDIT_LOGS WHERE id = :1",
                    &[&probe_id_clone],
                )
                .map_err(|e| rescuemesh_domain::AppError::DependencyUnavailable(e.to_string()))?;
            let cnt: i64 = rows
                .next()
                .transpose()
                .map_err(|e| rescuemesh_domain::AppError::Internal(e.to_string()))?
                .and_then(|r| r.get(0).ok())
                .unwrap_or(-1);
            Ok(cnt)
        })
        .await
        .expect("Oracle transaction rollback probe succeeded");
    assert_eq!(count_after_rollback, 0);
}
