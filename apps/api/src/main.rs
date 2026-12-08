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
    let demo_health = state.demo_repo.ping().await;
    tracing::info!(
        oracle_connected = db_health.connected,
        oracle_status = %db_health.status,
        demo_backend = %state.demo_service.backend_mode(),
        demo_ai_mode = %state.demo_service.ai_mode(),
        demo_status = %demo_health.status,
        "RescueMesh AI API starting"
    );

    let cleanup_demo = std::sync::Arc::clone(&state.demo_service);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            interval.tick().await;
            let purged = cleanup_demo.cleanup_expired_visitors().await;
            if purged > 0 {
                tracing::info!(purged, "Cleaned up expired demo visitor sandboxes");
            }
        }
    });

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
