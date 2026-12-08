use axum::{
    body::Body,
    http::{header::CONTENT_TYPE, Method, Request, StatusCode},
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

#[tokio::test]
async fn disaster_ops_iot_sensors_orchestration_and_sse_auth_enforced() {
    let state = test_repo_state();
    let repo = Arc::clone(&state.repo);
    let app = build_app(state);

    // Unauthenticated SSE stream must return 401
    let unauth_sse = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/events/stream")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_sse.status(), StatusCode::UNAUTHORIZED);

    // Register resident & coordinator
    let res_reg = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/register")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"email":"res-ops@example.org","password":"StrongPass#99!","full_name":"Ops Resident","role":"resident"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_reg.status(), StatusCode::OK);
    let res_token = serde_json::from_slice::<serde_json::Value>(
        &axum::body::to_bytes(res_reg.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap()["dev_verification_token"]
        .as_str()
        .unwrap()
        .to_string();

    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/verify-email")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(format!(r#"{{"token":"{res_token}"}}"#)))
                .unwrap(),
        )
        .await
        .unwrap();

    let res_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"email":"res-ops@example.org","password":"StrongPass#99!"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let res_bearer = format!(
        "Bearer {}",
        serde_json::from_slice::<serde_json::Value>(
            &axum::body::to_bytes(res_login.into_body(), usize::MAX)
                .await
                .unwrap(),
        )
        .unwrap()["session_token"]
            .as_str()
            .unwrap()
    );

    // Resident CANNOT ingest IoT sensors (403)
    let forbidden_sensor = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/sensors/readings")
                .header("authorization", &res_bearer)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"sensor_code":"RG-1","sector":"Sector 7","metric_name":"water_level_m","metric_value":4.2,"unit":"m","observed_at_utc":"2026-12-07T15:00:00Z"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden_sensor.status(), StatusCode::FORBIDDEN);

    // Resident CAN save personal preparedness plan
    let plan_put = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/preparedness/plan")
                .header("authorization", &res_bearer)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"household_size":3,"checklist":[{"id":"c1","label":"Water 12L","completed":true,"category":"supplies"}]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(plan_put.status(), StatusCode::OK);

    // Provision coordinator directly via repository + login
    let coord_hash = rescuemesh_cryptography::hash_password("StrongPass#99!").unwrap();
    repo.register_user(rescuemesh_database::CreateUserParams {
        id: uuid::Uuid::new_v4().to_string(),
        email: "coord-ops@example.org".to_string(),
        password_hash: coord_hash,
        full_name: "Ops Coord".to_string(),
        role: rescuemesh_domain::UserRole::Coordinator,
        organisation_id: "org-lower-basin".to_string(),
        encrypted_profile_pii: None,
        encrypted_medical_info: None,
        encrypted_location_pii: None,
        encryption_key_version: "v1".to_string(),
        verification_token_hash: rescuemesh_cryptography::sha256_hex(b"coord-verif"),
        verification_expires_at: chrono::Utc::now() + chrono::Duration::hours(24),
    })
    .await
    .unwrap();
    let coord_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"email":"coord-ops@example.org","password":"StrongPass#99!"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let coord_bearer = format!(
        "Bearer {}",
        serde_json::from_slice::<serde_json::Value>(
            &axum::body::to_bytes(coord_login.into_body(), usize::MAX)
                .await
                .unwrap(),
        )
        .unwrap()["session_token"]
            .as_str()
            .unwrap()
    );

    // Coordinator creates sensor reading, disaster event, team, and runs synchronous agent pipeline
    let sensor_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/sensors/readings")
                .header("authorization", &coord_bearer)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"sensor_code":"RG-402","sector":"Sector 7","metric_name":"water_level_m","metric_value":4.8,"unit":"m","observed_at_utc":"2026-12-07T15:00:00Z"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sensor_ok.status(), StatusCode::CREATED);

    let team_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/teams")
                .header("authorization", &coord_bearer)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"team_code":"SW-B4","team_name":"Swift-Water B4","capability":"flood_rescue","readiness_status":"ready"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(team_ok.status(), StatusCode::CREATED);

    let run_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/agent-runs?sync=true")
                .header("authorization", &coord_bearer)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"sector":"Sector 7","idempotency_key":"http-run-1","trigger_live_ingestion":false}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(run_resp.status(), StatusCode::OK);
    let run_json = serde_json::from_slice::<serde_json::Value>(
        &axum::body::to_bytes(run_resp.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(run_json["run"]["status"], "awaiting_human_approval");

    // Fetch created proposal, approve it, and run Verification Agent
    let props_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/agents/proposals")
                .header("authorization", &coord_bearer)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let props_arr = serde_json::from_slice::<Vec<serde_json::Value>>(
        &axum::body::to_bytes(props_resp.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(!props_arr.is_empty());
    let task_id = props_arr[0]["id"].as_str().unwrap().to_string();

    let approve_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/agents/proposals/{task_id}/approve"))
                .header("authorization", &coord_bearer)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approve_resp.status(), StatusCode::OK);

    // Seed an evidence record so verification sees evidence attribution
    repo.upsert_evidence_records(&[rescuemesh_domain::NormalizedEvidenceRecord {
        id: "ev-http-1".to_string(),
        organisation_id: "org-lower-basin".to_string(),
        disaster_event_id: None,
        source_id: "src-open-meteo".to_string(),
        source_code: "OPEN_METEO".to_string(),
        source_url: "https://api.open-meteo.com/v1/forecast".to_string(),
        observed_at: chrono::Utc::now().to_rfc3339(),
        ingested_at: chrono::Utc::now().to_rfc3339(),
        geographic_scope: "Sector 7".to_string(),
        measurement_units: "m".to_string(),
        quality_state: rescuemesh_domain::EvidenceQualityState::Valid,
        verification_status: rescuemesh_domain::EvidenceVerificationStatus::Verified,
        content_checksum: "hash".to_string(),
        confidence_pct: 92.0,
        summary: "Fresh observation".to_string(),
        normalized_payload_json: serde_json::json!({ "severity": "High" }),
        freshness_seconds: 5,
    }])
    .await
    .unwrap();

    let verify_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/verifications")
                .header("authorization", &coord_bearer)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(format!(
                    r#"{{"task_id":"{task_id}","completion_notes":"Field unit deployed and sector stabilized","evidence_ids":["ev-http-1"]}}"#
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(verify_resp.status(), StatusCode::OK);
    let verify_json = serde_json::from_slice::<serde_json::Value>(
        &axum::body::to_bytes(verify_resp.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(verify_json["record"]["outcome"], "verified");
}

#[tokio::test]
async fn resident_history_and_admin_rbac_and_org_isolation() {
    let state = test_repo_state();
    let repo = Arc::clone(&state.repo);
    let app = build_app(state);

    let pass_hash = rescuemesh_cryptography::hash_password("StrongPass#99!").unwrap();
    let res_a_id = uuid::Uuid::new_v4().to_string();
    let res_b_id = uuid::Uuid::new_v4().to_string();
    let coord_id = uuid::Uuid::new_v4().to_string();
    let admin_id = uuid::Uuid::new_v4().to_string();
    let other_org_user_id = uuid::Uuid::new_v4().to_string();

    for (id, email, name, role, org_id) in [
        (
            res_a_id.clone(),
            "res-a@example.org",
            "Resident Alpha",
            rescuemesh_domain::UserRole::Resident,
            "org-lower-basin",
        ),
        (
            res_b_id.clone(),
            "res-b@example.org",
            "Resident Beta",
            rescuemesh_domain::UserRole::Resident,
            "org-lower-basin",
        ),
        (
            coord_id.clone(),
            "coord-a@example.org",
            "Coord Alpha",
            rescuemesh_domain::UserRole::Coordinator,
            "org-lower-basin",
        ),
        (
            admin_id.clone(),
            "admin-a@example.org",
            "Admin Alpha",
            rescuemesh_domain::UserRole::Administrator,
            "org-lower-basin",
        ),
        (
            other_org_user_id.clone(),
            "other-res@example.org",
            "Other Org Resident",
            rescuemesh_domain::UserRole::Resident,
            "org-upper-valley",
        ),
    ] {
        repo.register_user(rescuemesh_database::CreateUserParams {
            id,
            email: email.to_string(),
            password_hash: pass_hash.clone(),
            full_name: name.to_string(),
            role,
            organisation_id: org_id.to_string(),
            encrypted_profile_pii: None,
            encrypted_medical_info: None,
            encrypted_location_pii: None,
            encryption_key_version: "v1".to_string(),
            verification_token_hash: rescuemesh_cryptography::sha256_hex(email.as_bytes()),
            verification_expires_at: chrono::Utc::now() + chrono::Duration::hours(24),
        })
        .await
        .unwrap();
    }

    async fn login_bearer(app: &axum::Router, email: &str) -> String {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/login")
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(
                        r#"{{"email":"{email}","password":"StrongPass#99!"}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        format!("Bearer {}", json["session_token"].as_str().unwrap())
    }

    let res_a_bearer = login_bearer(&app, "res-a@example.org").await;
    let res_b_bearer = login_bearer(&app, "res-b@example.org").await;
    let coord_bearer = login_bearer(&app, "coord-a@example.org").await;
    let admin_bearer = login_bearer(&app, "admin-a@example.org").await;

    // Resident A submits assistance and fetches own history; Resident B cannot see A's request
    let submit_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/residents/assistance")
                .header("authorization", &res_a_bearer)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"assistance_type":"Evacuation transport","household_notes":"Two elders on 2nd floor"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(submit_resp.status(), StatusCode::OK);

    let res_a_hist = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/residents/assistance")
                .header("authorization", &res_a_bearer)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_a_hist.status(), StatusCode::OK);
    let a_items: Vec<serde_json::Value> = serde_json::from_slice(
        &axum::body::to_bytes(res_a_hist.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(a_items.len(), 1);
    assert_eq!(a_items[0]["assistance_type"], "Evacuation transport");

    let res_b_hist = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/residents/assistance")
                .header("authorization", &res_b_bearer)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_b_hist.status(), StatusCode::OK);
    let b_items: Vec<serde_json::Value> = serde_json::from_slice(
        &axum::body::to_bytes(res_b_hist.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(b_items.is_empty());

    // Resident & Coordinator get 403 on admin endpoints
    for bearer in [&res_a_bearer, &coord_bearer] {
        let ev_403 = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/admin/auth-events")
                    .header("authorization", bearer)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ev_403.status(), StatusCode::FORBIDDEN);

        let patch_403 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PATCH)
                    .uri(format!("/api/v1/admin/users/{res_a_id}"))
                    .header("authorization", bearer)
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"role":"coordinator"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(patch_403.status(), StatusCode::FORBIDDEN);
    }

    // Administrator can read auth-events and update member in same org, but NOT cross-org user
    let admin_events = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/admin/auth-events")
                .header("authorization", &admin_bearer)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_events.status(), StatusCode::OK);

    let promote_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/admin/users/{res_a_id}"))
                .header("authorization", &admin_bearer)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"role":"coordinator","is_active":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(promote_ok.status(), StatusCode::OK);
    let updated_member: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(promote_ok.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(updated_member["org_role"], "coordinator");

    let cross_org_patch = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/admin/users/{other_org_user_id}"))
                .header("authorization", &admin_bearer)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"role":"coordinator"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_org_patch.status(), StatusCode::NOT_FOUND);
}
