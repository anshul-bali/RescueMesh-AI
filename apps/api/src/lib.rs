pub mod config;
pub mod demo;
pub mod demo_routes;
pub mod error;
pub mod openapi;
pub mod ops_routes;
pub mod routes;
pub mod state;

use axum::{
    http::{
        header::{AUTHORIZATION, CONTENT_TYPE},
        HeaderName, HeaderValue, Method,
    },
    Router,
};
use state::AppState;
use tower_http::{
    cors::CorsLayer,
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

    let x_csrf = HeaderName::from_static("x-csrf-token");
    let layer = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE, x_csrf])
        .allow_credentials(true);

    if header_origins.is_empty() {
        layer.allow_origin(HeaderValue::from_static("http://localhost:5173"))
    } else {
        layer.allow_origin(header_origins)
    }
}
