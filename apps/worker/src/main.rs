use rescuemesh_ai_gateway::{AiGatewayClient, AiGatewayConfig};
use rescuemesh_database::{OracleConfig, OracleRepository, RescueMeshRepository};
use rescuemesh_orchestration::{AgentOrchestrator, IngestionService};
use rescuemesh_telemetry::init_tracing;
use rescuemesh_weather::{ConnectorRuntimeConfig, IngestionTarget};
use std::env;
use std::time::Duration;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    init_tracing("rescuemesh_worker=info");

    let repo = OracleRepository::new(OracleConfig {
        user: non_empty("ORACLE_USER"),
        password: non_empty("ORACLE_PASSWORD"),
        connect_string: non_empty("ORACLE_CONNECT_STRING"),
        schema: non_empty("ORACLE_SCHEMA"),
        tns_admin: non_empty("TNS_ADMIN"),
        pool_max: 2,
    });

    let http = reqwest::Client::new();
    let orchestrator = AgentOrchestrator::new(AiGatewayClient::new(
        AiGatewayConfig::from_env(),
        http.clone(),
    ));
    let ingestion =
        IngestionService::with_default_connectors(http, ConnectorRuntimeConfig::default());

    let poll_seconds: u64 = env::var("WORKER_INTERVAL_SECONDS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(60);

    let default_org = non_empty("DEFAULT_ORG_ID").unwrap_or_else(|| "org-lower-basin".to_string());
    let monitor_lat: f64 = env::var("MONITOR_LAT")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(17.4065);
    let monitor_lon: f64 = env::var("MONITOR_LON")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(78.4772);

    tracing::info!(
        interval_seconds = poll_seconds,
        "RescueMesh AI worker started (live ingestion, durable job queue, outbox dispatch)"
    );
    let mut ticker = tokio::time::interval(Duration::from_secs(poll_seconds));
    let mut cycle: u64 = 0;

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                cycle += 1;
                let db_health = repo.ping().await;
                if !db_health.connected {
                    tracing::warn!(oracle_status = %db_health.status, "Oracle DB unavailable; skipping worker cycle");
                    continue;
                }

                // Periodically poll real public weather & hazard feeds (Open-Meteo, GDACS, NOAA/NWS, etc.).
                if cycle % 5 == 1 {
                    let target = IngestionTarget {
                        organisation_id: default_org.clone(),
                        disaster_event_id: Some("evt-inc-0841".to_string()),
                        sector: "Sector 7".to_string(),
                        latitude: monitor_lat,
                        longitude: monitor_lon,
                        usgs_site_id: non_empty("USGS_SITE_ID"),
                    };
                    match ingestion.ingest_target(&repo, &target).await {
                        Ok(batch) => tracing::info!(
                            records = batch.records.len(),
                            highest = %batch.highest_severity,
                            freshness_ok = batch.freshness_ok,
                            "Disaster intelligence ingestion cycle finished"
                        ),
                        Err(e) => tracing::warn!(error = %e, "Intelligence ingestion cycle failed"),
                    }
                }

                // Process durable Oracle-backed AGENT_JOBS queue.
                while let Ok(Some(result)) = orchestrator
                    .process_next_job(&repo, "rescuemesh-worker-1", Some(&ingestion))
                    .await
                {
                    tracing::info!(
                        run_id = %result.run.id,
                        status = %result.run.status,
                        proposals = result.created_proposals.len(),
                        "Processed durable agent job"
                    );
                }

                // Drain transactional OUTBOX_EVENTS into NOTIFICATIONS.
                match orchestrator.drain_outbox(&repo).await {
                    Ok(dispatched) if dispatched > 0 => {
                        tracing::info!(dispatched, "Dispatched transactional outbox events");
                    }
                    Err(e) => tracing::warn!(error = %e, "Outbox dispatch failed"),
                    _ => {}
                }
            }
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("Worker shutdown signal received");
                break;
            }
        }
    }
}

fn non_empty(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
