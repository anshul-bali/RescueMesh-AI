use rescuemesh_ai_gateway::{AiGatewayClient, AiGatewayConfig};
use rescuemesh_database::{OracleConfig, OracleRepository, RescueMeshRepository};
use rescuemesh_domain::StartAgentRunPayload;
use rescuemesh_orchestration::{AgentOrchestrator, IngestionService};
use rescuemesh_weather::{ConnectorRuntimeConfig, IngestionTarget};

#[tokio::test]
async fn live_ingestion_ai_gateway_and_oracle_orchestration_e2e() {
    let (Some(u), Some(p), Some(d)) = (
        std::env::var("ORACLE_TEST_USER").ok(),
        std::env::var("ORACLE_TEST_PASSWORD").ok(),
        std::env::var("ORACLE_TEST_DSN").ok(),
    ) else {
        eprintln!("SKIPPED live E2E test: Oracle credentials unset");
        return;
    };

    let ai_cfg = AiGatewayConfig::from_env();
    if ai_cfg.configured_providers().is_empty() {
        eprintln!("SKIPPED live E2E test: no AI provider keys set");
        return;
    }

    let repo = OracleRepository::new(OracleConfig {
        user: Some(u),
        password: Some(p),
        connect_string: Some(d),
        schema: std::env::var("ORACLE_TEST_SCHEMA").ok(),
        tns_admin: std::env::var("TNS_ADMIN").ok(),
        pool_max: 4,
    });

    let http = reqwest::Client::new();
    let gw = AiGatewayClient::new(ai_cfg, http.clone());
    let orch = AgentOrchestrator::new(gw);
    let ingestion =
        IngestionService::with_default_connectors(http, ConnectorRuntimeConfig::default());

    let org = "org-lower-basin";
    let batch = ingestion
        .ingest_target(
            &repo,
            &IngestionTarget {
                organisation_id: org.to_string(),
                disaster_event_id: Some("evt-inc-0841".to_string()),
                sector: "Sector 7".to_string(),
                latitude: 17.4065,
                longitude: 78.4772,
                usgs_site_id: None,
            },
        )
        .await
        .expect("live ingestion must succeed or record upstream state");
    assert!(
        !batch.records.is_empty(),
        "Expected live weather/hazard connectors to return normalized records"
    );

    let idem = format!("live-e2e-{}", uuid::Uuid::new_v4());
    let (run, _, created) = orch
        .enqueue_workflow(
            &repo,
            org,
            &StartAgentRunPayload {
                disaster_event_id: Some("evt-inc-0841".to_string()),
                sector: "Sector 7".to_string(),
                latitude: Some(17.4065),
                longitude: Some(78.4772),
                idempotency_key: Some(idem),
                trigger_live_ingestion: Some(false),
            },
        )
        .await
        .expect("enqueue workflow");
    assert!(created);

    let result = orch
        .process_next_job(&repo, "live-e2e-worker", None)
        .await
        .expect("process job")
        .expect("job processed");

    let (detail, events, provider_logs) = repo
        .get_agent_run_detail(org, &run.id)
        .await
        .expect("fetch persisted run detail");

    assert_eq!(detail.status, "awaiting_human_approval");
    assert_eq!(events.len(), 3);
    assert!(!result.preparedness.is_official_evacuation_order);
    assert!(result.coordination.requires_human_approval);
    assert!(
        provider_logs.iter().any(|l| l.status == "success"),
        "Expected at least one live AI provider log with status=success, got: {:?}",
        provider_logs
    );
    println!(
        "LIVE E2E OK: ingested={} records, events={}, provider_logs={}",
        batch.records.len(),
        events.len(),
        provider_logs
            .iter()
            .map(|l| format!("{}:{}({})", l.provider, l.model_name, l.status))
            .collect::<Vec<_>>()
            .join(", ")
    );
}
