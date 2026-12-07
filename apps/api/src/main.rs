use rescuemesh_api::{build_app, config::ApiConfig, state::AppState};
use rescuemesh_telemetry::init_tracing;
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    init_tracing("rescuemesh_api=info,tower_http=info");

    let cfg = ApiConfig::from_env();
    let addr: SocketAddr = format!("{}:{}", cfg.host, cfg.port)
        .parse()
        .expect("Valid API_HOST:API_PORT socket address");

    let state = AppState::new(cfg);
    let db_health = state.repo.ping().await;
    tracing::info!(
        oracle_connected = db_health.connected,
        oracle_status = %db_health.status,
        "RescueMesh AI API starting"
    );

    let app = build_app(state);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind API TCP listener");
    tracing::info!("Listening on http://{addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("Axum server exited with error");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Shutdown signal received, draining connections");
}
