use axum::{
    body::Body,
    http::{header::CONTENT_TYPE, Request, StatusCode},
};
use rescuemesh_api::{build_app, config::ApiConfig, state::AppState};
use rescuemesh_cryptography::EnvelopeKeyManager;
use rescuemesh_database::test_repo::InMemoryTestRepository;
use std::collections::HashMap;
use std::sync::Arc;
use tower::ServiceExt;

fn unconfigured_oracle_state() -> AppState {
    std::env::remove_var("ORACLE_USER");
    std::env::remove_var("ORACLE_PASSWORD");
    AppState::new(ApiConfig::from_env())
}

fn test_repo_state() -> AppState {
    let mut keys = HashMap::new();
    keys.insert("v1".to_string(), [0x55_u8; 32]);
    let crypto = EnvelopeKeyManager::from_key_map("v1".to_string(), keys).expect("crypto");
    AppState::with_repo(
        ApiConfig::from_env(),
        Arc::new(InMemoryTestRepository::default()),
        Some(crypto),
        true,
    )
}

#[tokio::test]
async fn health_live_returns_ok_and_request_id() {
    let app = build_app(unconfigured_oracle_state());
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
    let app = build_app(unconfigured_oracle_state());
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
    let app = build_app(unconfigured_oracle_state());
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

#[tokio::test]
async fn http_register_login_cookie_csrf_and_rbac_enforcement() {
    let app = build_app(test_repo_state());

    let reg_body = serde_json::json!({
        "email": "resident1@example.com",
        "password": "Password#2026!",
        "full_name": "Resident One",
        "sensitive": {
            "phone_number": "+1-555-0100",
            "medical_notes": "None",
            "household_address": "10 Basin Rd",
            "precise_lat": 17.4,
            "precise_lon": 78.4
        }
    })
    .to_string();

    let reg_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/register")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(reg_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_resp.status(), StatusCode::OK);

    let login_body = serde_json::json!({
        "email": "resident1@example.com",
        "password": "Password#2026!"
    })
    .to_string();

    let login_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(login_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_resp.status(), StatusCode::OK);

    let set_cookies: Vec<String> = login_resp
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap().to_string())
        .collect();
    assert!(set_cookies
        .iter()
        .any(|c| c.starts_with("rm_session=") && c.contains("HttpOnly")));
    assert!(set_cookies.iter().any(|c| c.starts_with("rm_csrf=")));

    let sess_kv = set_cookies
        .iter()
        .find(|c| c.starts_with("rm_session="))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let csrf_val = set_cookies
        .iter()
        .find(|c| c.starts_with("rm_csrf="))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .split_once('=')
        .unwrap()
        .1
        .to_string();

    // Resident cannot access coordinator endpoint (/api/v1/incidents) -> 403 Forbidden
    let forbidden_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/incidents")
                .header("cookie", &sess_kv)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden_resp.status(), StatusCode::FORBIDDEN);

    // Cookie POST without X-CSRF-Token must be rejected (403)
    let no_csrf_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/residents/assistance")
                .header("cookie", &sess_kv)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"assistance_type":"Transport","household_notes":"2 adults"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_csrf_resp.status(), StatusCode::FORBIDDEN);

    // Cookie POST with valid X-CSRF-Token succeeds (200)
    let ok_assist_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/residents/assistance")
                .header("cookie", &sess_kv)
                .header("x-csrf-token", &csrf_val)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"assistance_type":"Transport","household_notes":"2 adults"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_assist_resp.status(), StatusCode::OK);
}
