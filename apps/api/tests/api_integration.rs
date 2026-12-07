use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use rescuemesh_api::{build_app, config::ApiConfig, state::AppState};
use tower::ServiceExt;

fn test_state() -> AppState {
    std::env::remove_var("ORACLE_USER");
    std::env::remove_var("ORACLE_PASSWORD");
    AppState::new(ApiConfig::from_env())
}

#[tokio::test]
async fn health_live_returns_ok_and_request_id() {
    let app = build_app(test_state());
    let response = app
        .oneshot(
            Request::builder()
                .uri("/health/live")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.headers().contains_key("x-request-id"));
}

#[tokio::test]
async fn health_ready_reports_unavailable_without_oracle_credentials() {
    let app = build_app(test_state());
    let response = app
        .oneshot(
            Request::builder()
                .uri("/health/ready")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn openapi_spec_and_protected_route_return_structured_json() {
    let app = build_app(test_state());
    let openapi_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/openapi.json")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(openapi_resp.status(), StatusCode::OK);

    let auth_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/incidents")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(auth_resp.status(), StatusCode::UNAUTHORIZED);
}
