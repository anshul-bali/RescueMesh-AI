pub mod config;
pub mod error;
pub mod openapi;
pub mod routes;
pub mod state;

use axum::{
    http::{HeaderName, HeaderValue, Method},
    Router,
};
use state::AppState;
use tower_http::{
    cors::{Any, CorsLayer},
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::TraceLayer,
};

pub fn build_app(state: AppState) -> Router {
    let x_request_id = HeaderName::from_static("x-request-id");
    let cors = build_cors(&state.config.allowed_origins);

    routes::router()
        .with_state(state)
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(x_request_id.clone()))
        .layer(SetRequestIdLayer::new(x_request_id, MakeRequestUuid))
}

fn build_cors(origins: &[String]) -> CorsLayer {
    let header_origins: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|origin| HeaderValue::from_str(origin).ok())
        .collect();

    let layer = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(Any);

    if header_origins.is_empty() {
        layer.allow_origin(Any)
    } else {
        layer.allow_origin(header_origins)
    }
}
