use axum::{
    body::Body,
    http::{header::CONTENT_TYPE, Method, Request, StatusCode},
};
use rescuemesh_api::{build_app, config::ApiConfig, state::AppState};
use rescuemesh_cryptography::EnvelopeKeyManager;
use rescuemesh_database::{test_repo::InMemoryTestRepository, CreateUserParams};
use rescuemesh_domain::UserRole;
use std::collections::HashMap;
use std::sync::Arc;
use tower::ServiceExt;

fn demo_test_state() -> AppState {
    let mut cfg = ApiConfig::from_env();
    cfg.demo.session_ttl_minutes = 30;
    cfg.demo.max_actions_per_session = 40;
    cfg.demo.rate_limit_per_min = 50;
    cfg.demo.max_concurrent_visitors = 50;
    cfg.demo.allow_live_ai = false;
    cfg.demo.password_seed = Some("DemoPass#2026!".to_string());

    let mut keys = HashMap::new();
    keys.insert("v1".to_string(), [0x55_u8; 32]);
    let crypto = EnvelopeKeyManager::from_key_map("v1".to_string(), keys).unwrap();
    AppState::with_repo(
        cfg,
        Arc::new(InMemoryTestRepository::default()),
        Some(crypto),
        true,
    )
}

async fn read_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn demo_one_click_roles_8_step_scenario_reset_and_rbac_enforced() {
    let state = demo_test_state();
    let prod_repo = Arc::clone(&state.repo);
    let app = build_app(state);

    // 1. Public demo status check shows deterministic AI & expected demo identities
    let status_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/demo/status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(status_resp.status(), StatusCode::OK);
    let status_json = read_json(status_resp).await;
    assert_eq!(status_json["ai_mode"], "deterministic_demo");
    assert_eq!(status_json["live_ai_allowed"], false);

    // 2. Start visitor session as Resident Demo
    let start_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/demo/session")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"role":"demo_resident"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(start_resp.status(), StatusCode::OK);
    let cookie_hdr = start_resp
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|s| s.starts_with("rm_session="))
        .unwrap()
        .to_string();
    assert!(cookie_hdr.contains("HttpOnly"));
    let start_json = read_json(start_resp).await;
    assert_eq!(start_json["user"]["email"], "resident@demo.rescuemesh.ai");
    assert_eq!(start_json["user"]["role"], "demo_resident");
    let res_token = start_json["session_token"].as_str().unwrap().to_string();
    let visitor_org = start_json["user"]["organisation_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(visitor_org.starts_with("demo-v-"));

    // Resident executes Steps 1..=4
    for step in 1..=4 {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/scenario/step")
                    .header("authorization", format!("Bearer {res_token}"))
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(r#"{{"step":{step}}}"#)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::OK,
            "Step {step} should succeed for DemoResident"
        );
    }

    // Cross-role check: Resident CANNOT execute Step 5 (Coordination) or Step 6 (Approval) or Admin endpoints
    let step5_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/demo/scenario/step")
                .header("authorization", format!("Bearer {res_token}"))
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"step":5}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(step5_403.status(), StatusCode::FORBIDDEN);

    let admin_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/admin/audit-logs")
                .header("authorization", format!("Bearer {res_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_403.status(), StatusCode::FORBIDDEN);

    // 3. Switch the SAME visitor sandbox to Coordinator Demo via cookie-backed POST
    let switch_coord = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/demo/session")
                .header("authorization", format!("Bearer {res_token}"))
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"role":"demo_coordinator"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(switch_coord.status(), StatusCode::OK);
    let coord_json = read_json(switch_coord).await;
    assert_eq!(
        coord_json["user"]["email"],
        "coordinator@demo.rescuemesh.ai"
    );
    assert_eq!(coord_json["user"]["organisation_id"], visitor_org);
    let coord_token = coord_json["session_token"].as_str().unwrap().to_string();

    // Coordinator completes Steps 5..=8
    for step in 5..=8 {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/scenario/step")
                    .header("authorization", format!("Bearer {coord_token}"))
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(r#"{{"step":{step}}}"#)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::OK,
            "Step {step} failed for DemoCoordinator"
        );
        if step == 8 {
            let final_json = read_json(resp).await;
            assert_eq!(final_json["current_step"], 8);
        }
    }

    // Coordinator STILL blocked from Admin audit logs (403)
    let coord_admin_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/admin/auth-events")
                .header("authorization", format!("Bearer {coord_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(coord_admin_403.status(), StatusCode::FORBIDDEN);

    // Production DB remained 100% untouched by all 8 demo steps!
    assert!(prod_repo
        .list_disaster_events("org-lower-basin")
        .await
        .unwrap()
        .is_empty());
    assert!(prod_repo
        .list_assistance_requests("org-lower-basin")
        .await
        .unwrap()
        .is_empty());
    assert!(prod_repo
        .list_verifications("org-lower-basin")
        .await
        .unwrap()
        .is_empty());

    // 4. Reset scenario restores step=0 cleanly
    let reset_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/demo/scenario/reset")
                .header("authorization", format!("Bearer {coord_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reset_resp.status(), StatusCode::OK);
    let reset_json = read_json(reset_resp).await;
    assert_eq!(reset_json["current_step"], 0);
}

#[tokio::test]
async fn demo_cross_visitor_isolation_production_blocking_and_expiration_cleanup() {
    let state = demo_test_state();
    // Seed a real production user + incident in production repo
    let prod_user_id = uuid::Uuid::new_v4().to_string();
    let pass_hash = rescuemesh_cryptography::hash_password("ProdPass#99!").unwrap();
    state
        .repo
        .register_user(CreateUserParams {
            id: prod_user_id.clone(),
            email: "prod-admin@agency.org".to_string(),
            password_hash: pass_hash,
            full_name: "Real Prod Admin".to_string(),
            role: UserRole::Administrator,
            organisation_id: "org-lower-basin".to_string(),
            encrypted_profile_pii: None,
            encrypted_medical_info: None,
            encrypted_location_pii: None,
            encryption_key_version: "v1".to_string(),
            verification_token_hash: rescuemesh_cryptography::sha256_hex(b"prod-ver"),
            verification_expires_at: chrono::Utc::now() + chrono::Duration::hours(2),
        })
        .await
        .unwrap();

    let state_ref = state.clone();
    let app = build_app(state);

    // Visitor A starts Admin Demo & creates a unique incident
    let vis_a = read_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/session")
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"role":"demo_administrator"}"#))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let token_a = vis_a["session_token"].as_str().unwrap().to_string();
    let vid_a = vis_a["visitor_id"].as_str().unwrap().to_string();
    let org_a = vis_a["user"]["organisation_id"]
        .as_str()
        .unwrap()
        .to_string();

    let create_inc_a = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/disaster-events")
                .header("authorization", format!("Bearer {token_a}"))
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"code":"VIS-A-99","title":"Visitor A Secret Flood","hazard_type":"flood","sector":"Sector A","severity":"Critical"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_inc_a.status(), StatusCode::CREATED);

    // Visitor B starts a separate session & CANNOT see Visitor A's incident or members
    let vis_b = read_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/session")
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"role":"demo_administrator"}"#))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let token_b = vis_b["session_token"].as_str().unwrap().to_string();
    let org_b = vis_b["user"]["organisation_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(org_a, org_b);

    let events_b = read_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/disaster-events")
                    .header("authorization", format!("Bearer {token_b}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let arr_b = events_b.as_array().unwrap();
    assert!(!arr_b.iter().any(|e| e["code"] == "VIS-A-99"));

    // Cross-tenant check: Visitor B cannot list Visitor A's members OR production org members
    let cross_vis_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/orgs/{org_a}/members"))
                .header("authorization", format!("Bearer {token_b}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_vis_403.status(), StatusCode::FORBIDDEN);

    let prod_org_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/orgs/org-lower-basin/members")
                .header("authorization", format!("Bearer {token_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prod_org_403.status(), StatusCode::FORBIDDEN);

    // Demo Admin CANNOT promote to production role, CANNOT trigger external ingestion, CANNOT enroll MFA
    let prod_promote_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/admin/users/demo-{vid_a}-res"))
                .header("authorization", format!("Bearer {token_a}"))
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"role":"administrator"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prod_promote_403.status(), StatusCode::FORBIDDEN);

    let ext_ingest_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/intelligence/ingest")
                .header("authorization", format!("Bearer {token_a}"))
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"sector":"Sector 7","latitude":17.4,"longitude":78.4}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ext_ingest_403.status(), StatusCode::FORBIDDEN);

    let mfa_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/mfa/enroll")
                .header("authorization", format!("Bearer {token_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mfa_403.status(), StatusCode::FORBIDDEN);

    // Session expiration & cleanup removes expired visitor sandbox completely
    state_ref
        .demo_service
        .force_expire_visitor_for_test(&vid_a)
        .await;
    let purged_count = state_ref.demo_service.cleanup_expired_visitors().await;
    assert_eq!(purged_count, 1);

    let expired_401 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header("authorization", format!("Bearer {token_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(expired_401.status(), StatusCode::UNAUTHORIZED);
    assert!(
        state_ref
            .demo_repo
            .list_disaster_events(&org_a)
            .await
            .unwrap()
            .is_empty(),
        "Expired visitor data must be purged from demo_repo"
    );

    // Demo password login works ONLY for demo accounts with seed password and yields demo role
    let pwd_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"email":"coordinator@demo.rescuemesh.ai","password":"DemoPass#2026!"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pwd_login.status(), StatusCode::OK);
    let pwd_json = read_json(pwd_login).await;
    assert_eq!(pwd_json["user"]["role"], "demo_coordinator");
}

#[tokio::test]
async fn demo_rate_limit_and_per_session_quota_enforced() {
    let mut cfg = ApiConfig::from_env();
    cfg.demo.max_actions_per_session = 2;
    cfg.demo.rate_limit_per_min = 3;
    let state = AppState::with_repo(cfg, Arc::new(InMemoryTestRepository::default()), None, true);
    let app = build_app(state);

    // 1st..3rd session issue from same IP succeed; 4th triggers 429 IP rate limit
    let mut first_token = String::new();
    for i in 0..3 {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/session")
                    .header("x-forwarded-for", "203.0.113.77")
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"role":"demo_resident","reset_visitor":true}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        if i == 0 {
            first_token = read_json(resp).await["session_token"]
                .as_str()
                .unwrap()
                .to_string();
        }
    }
    let ip_429 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/demo/session")
                .header("x-forwarded-for", "203.0.113.77")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"role":"demo_resident","reset_visitor":true}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ip_429.status(), StatusCode::TOO_MANY_REQUESTS);

    // Action quota = 2: Step 1 & Step 2 succeed, 3rd action triggers 429
    for step in [1, 2] {
        let ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/scenario/step")
                    .header("authorization", format!("Bearer {first_token}"))
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(r#"{{"step":{step}}}"#)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::OK);
    }
    let quota_429 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/demo/scenario/step")
                .header("authorization", format!("Bearer {first_token}"))
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"step":3}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(quota_429.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn demo_oracle_backed_auth_rbac_scenario_isolation_and_cleanup() {
    let mut cfg = ApiConfig::from_env();
    if !cfg.demo_oracle.is_configured() {
        eprintln!(
            "PENDING demo_oracle_backed_auth_rbac_scenario_isolation_and_cleanup: DEMO_ORACLE_* not set."
        );
        return;
    }
    cfg.demo.allow_live_ai = false;
    let state = AppState::new(cfg.clone());
    let demo_repo = Arc::clone(&state.demo_repo);
    let prod_repo = Arc::clone(&state.repo);
    let demo_svc = Arc::clone(&state.demo_service);

    let demo_health = demo_repo.ping().await;
    assert!(
        demo_health.connected,
        "Expected Demo Oracle DB ping to succeed: {:?}",
        demo_health
    );
    if cfg.oracle.is_configured() {
        let prod_health = prod_repo.ping().await;
        assert!(
            prod_health.connected,
            "Expected Production Oracle DB ping to still succeed alongside Demo wallet: {:?}",
            prod_health
        );
    }

    let app = build_app(state);

    // 1. Verify status endpoint reports dedicated Oracle Demo DB mode
    let status_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/demo/status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(status_resp.status(), StatusCode::OK);
    let status_json = read_json(status_resp).await;
    assert_eq!(status_json["backend_mode"], "oracle_demo_db");
    assert_eq!(status_json["dedicated_demo_oracle_configured"], true);
    assert_eq!(status_json["ai_mode"], "deterministic_demo");

    // 2. Start Resident Demo session for Visitor A
    let vis_a = read_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/session")
                    .header("x-forwarded-for", "198.51.100.10")
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"role":"demo_resident"}"#))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let token_a_res = vis_a["session_token"].as_str().unwrap().to_string();
    let vid_a = vis_a["visitor_id"].as_str().unwrap().to_string();
    let org_a = vis_a["user"]["organisation_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(vis_a["backend_mode"], "oracle_demo_db");

    // Seeded fixtures must exist in Oracle Demo DB for Visitor A's sandbox
    let events_a = demo_repo.list_disaster_events(&org_a).await.unwrap();
    assert!(!events_a.is_empty());

    // 3. Steps 1..4 execute cleanly against Oracle RESCUEMESHDEMO
    for step in 1..=4 {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/scenario/step")
                    .header("authorization", format!("Bearer {token_a_res}"))
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(r#"{{"step":{step}}}"#)))
                    .unwrap(),
            )
            .await
            .unwrap();
        let st = resp.status();
        let body = read_json(resp).await;
        assert_eq!(
            st,
            StatusCode::OK,
            "Step {step} failed in Oracle Demo: {body}"
        );
        assert_eq!(body["current_step"], step);
    }

    // Resident cannot trigger Step 5 (Coordination Agent) -> 403 Forbidden
    let rbac_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/demo/scenario/step")
                .header("authorization", format!("Bearer {token_a_res}"))
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"step":5}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rbac_403.status(), StatusCode::FORBIDDEN);

    // 4. Switch Visitor A to Coordinator & run Steps 5..8 on Oracle RESCUEMESHDEMO
    let coord_a = read_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/session")
                    .header("authorization", format!("Bearer {token_a_res}"))
                    .header("x-forwarded-for", "198.51.100.10")
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"role":"demo_coordinator"}"#))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(coord_a["visitor_id"], vid_a);
    let token_a_coord = coord_a["session_token"].as_str().unwrap().to_string();

    for step in 5..=8 {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/scenario/step")
                    .header("authorization", format!("Bearer {token_a_coord}"))
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(r#"{{"step":{step}}}"#)))
                    .unwrap(),
            )
            .await
            .unwrap();
        let st = resp.status();
        let body = read_json(resp).await;
        assert_eq!(
            st,
            StatusCode::OK,
            "Step {step} failed in Oracle Demo: {body}"
        );
        assert_eq!(body["current_step"], step);
    }

    // 5. Concurrent Visitor B starts Admin Demo & cannot access Visitor A or production org
    let vis_b = read_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/demo/session")
                    .header("x-forwarded-for", "198.51.100.11")
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"role":"demo_administrator"}"#))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let vid_b = vis_b["visitor_id"].as_str().unwrap().to_string();
    let org_b = vis_b["user"]["organisation_id"]
        .as_str()
        .unwrap()
        .to_string();
    let token_b_admin = vis_b["session_token"].as_str().unwrap().to_string();
    assert_ne!(org_a, org_b);

    let cross_vis_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/orgs/{org_a}/members"))
                .header("authorization", format!("Bearer {token_b_admin}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_vis_403.status(), StatusCode::FORBIDDEN);

    let prod_org_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/orgs/org-lower-basin/members")
                .header("authorization", format!("Bearer {token_b_admin}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prod_org_403.status(), StatusCode::FORBIDDEN);

    let ext_ingest_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/intelligence/ingest")
                .header("authorization", format!("Bearer {token_b_admin}"))
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"sector":"Sector 7","latitude":17.4,"longitude":78.4}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ext_ingest_403.status(), StatusCode::FORBIDDEN);

    // 6. Scenario Reset on Visitor A resets state cleanly in Oracle
    let reset_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/demo/scenario/reset")
                .header("authorization", format!("Bearer {token_a_coord}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reset_resp.status(), StatusCode::OK);
    assert_eq!(read_json(reset_resp).await["current_step"], 0);

    // 7. Expire and purge both Visitor A and Visitor B from RESCUEMESHDEMO Oracle DB
    demo_svc.force_expire_visitor_for_test(&vid_a).await;
    demo_svc.force_expire_visitor_for_test(&vid_b).await;
    let purged = demo_svc.cleanup_expired_visitors().await;
    assert_eq!(purged, 2);
    assert!(demo_repo
        .list_disaster_events(&org_a)
        .await
        .unwrap()
        .is_empty());
    assert!(demo_repo
        .list_disaster_events(&org_b)
        .await
        .unwrap()
        .is_empty());
}
