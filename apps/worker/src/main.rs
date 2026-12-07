use rescuemesh_ai_gateway::{AiGatewayClient, AiGatewayConfig};
use rescuemesh_database::{OracleConfig, OracleRepository, RescueMeshRepository};
use rescuemesh_orchestration::AgentOrchestrator;
use rescuemesh_telemetry::init_tracing;
use rescuemesh_weather::HydroWeatherReading;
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

    let orchestrator = AgentOrchestrator::new(AiGatewayClient::new(
        AiGatewayConfig {
            gemini_api_key: non_empty("GEMINI_API_KEY"),
            groq_api_key: non_empty("GROQ_API_KEY"),
            openrouter_api_key: non_empty("OPENROUTER_API_KEY"),
        },
        reqwest::Client::new(),
    ));

    let poll_seconds: u64 = env::var("WORKER_INTERVAL_SECONDS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(60);

    tracing::info!(
        interval_seconds = poll_seconds,
        "RescueMesh AI worker started"
    );
    let mut ticker = tokio::time::interval(Duration::from_secs(poll_seconds));

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                let db_health = repo.ping().await;
                let sample = HydroWeatherReading {
                    station_id: "RG-402".to_string(),
                    sector: "Sector 7".to_string(),
                    water_level_m: 4.82,
                    rainfall_mm_hr: 38.0,
                    wind_kmh: 34.0,
                    observed_utc: "2026-12-07T02:10:00Z".to_string(),
                };
                let pipeline = orchestrator.evaluate_reading("INC-0841", &sample);
                tracing::info!(
                    oracle_status = %db_health.status,
                    severity = %pipeline.evidence.severity,
                    verification_passed = pipeline.verification.passed,
                    "Worker cycle completed"
                );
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
