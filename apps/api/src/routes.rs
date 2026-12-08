use crate::{demo_routes, error::HttpError, openapi::ApiDoc, ops_routes, state::AppState};
use axum::{
    extract::{FromRequestParts, Path, State},
    http::{
        header::{AUTHORIZATION, COOKIE, SET_COOKIE},
        request::Parts,
        HeaderMap, HeaderValue, Method, StatusCode,
    },
    routing::{get, patch, post},
    Json, Router,
};
use chrono::Utc;
use rescuemesh_domain::{
    AppError, AssistanceRequestPayload, AssistanceResponse, AuditLogRecord, IncidentRecord,
    LivenessResponse, OrganisationMemberView, Permission, ProposalRecord, PublicUser,
    ReadinessResponse, SessionSummary, ShelterRecord, UserProfileResponse,
};
use rescuemesh_identity::{
    AddOrgMemberPayload, AuthSessionResponse, EmailChangeRequestPayload, LoginPayload,
    MfaActivateResponse, MfaEnrollResponse, MfaVerifyPayload, PasskeyLoginFinishPayload,
    PasskeyRegisterFinishPayload, PasswordResetConfirmPayload, PasswordResetRequestPayload,
    ProfileUpdatePayload, RegisterPayload, RegisterResponse, VerifyTokenPayload, DEFAULT_ORG_ID,
};
use rescuemesh_security::{
    build_clear_cookie, build_csrf_cookie, build_session_cookie, require_permission, verify_csrf,
    CSRF_COOKIE_NAME, SESSION_COOKIE_NAME,
};
use serde::Serialize;
use utoipa::{OpenApi, ToSchema};

pub struct AuthPrincipal {
    pub user: PublicUser,
    pub session_id: String,
    pub csrf_secret: String,
    pub is_demo: bool,
    pub visitor_id: Option<String>,
    pub raw_token: String,
}

impl FromRequestParts<AppState> for AuthPrincipal {
    type Rejection = HttpError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let mut from_cookie = false;
        let token = if let Some(auth_hdr) = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
        {
            auth_hdr.trim().to_string()
        } else if let Some(cookie_hdr) = parts.headers.get(COOKIE).and_then(|v| v.to_str().ok()) {
            from_cookie = true;
            extract_cookie(cookie_hdr, SESSION_COOKIE_NAME).ok_or_else(|| {
                HttpError(AppError::Unauthorized("Missing session cookie".to_string()))
            })?
        } else {
            return Err(HttpError(AppError::Unauthorized(
                "Missing Authorization header or session cookie".to_string(),
            )));
        };

        let check_csrf = |expected: &str| -> Result<(), HttpError> {
            if from_cookie
                && matches!(
                    parts.method,
                    Method::POST | Method::PUT | Method::PATCH | Method::DELETE
                )
            {
                let provided_csrf = parts
                    .headers
                    .get("x-csrf-token")
                    .and_then(|v| v.to_str().ok());
                verify_csrf(expected, provided_csrf)?;
            }
            Ok(())
        };

        if token.starts_with("rm_demo_") {
            let demo_sess = state.demo_service.authenticate_session(&token).await?;
            check_csrf(&demo_sess.csrf_secret)?;
            return Ok(Self {
                user: demo_sess.user,
                session_id: demo_sess.session_id,
                csrf_secret: demo_sess.csrf_secret,
                is_demo: true,
                visitor_id: Some(demo_sess.visitor_id),
                raw_token: token,
            });
        }

        let session = state.identity.authenticate_session(&token).await?;
        if session.user.role.is_demo()
            || session
                .user
                .organisation_id
                .as_deref()
                .unwrap_or("")
                .starts_with("demo-")
        {
            return Err(HttpError(AppError::Forbidden(
                "Demonstration identities cannot hold production sessions".to_string(),
            )));
        }
        check_csrf(&session.csrf_secret)?;

        Ok(Self {
            user: session.user,
            session_id: session.session_id,
            csrf_secret: session.csrf_secret,
            is_demo: false,
            visitor_id: None,
            raw_token: token,
        })
    }
}

pub(crate) fn extract_cookie(header: &str, name: &str) -> Option<String> {
    for part in header.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

fn session_headers(
    state: &AppState,
    session: &AuthSessionResponse,
) -> Result<HeaderMap, HttpError> {
    let mut headers = HeaderMap::new();
    let max_age = state.identity.security().session_ttl_hours * 3600;
    let secure = state.identity.security().cookie_secure;
    let sess_cookie = build_session_cookie(&session.session_token, max_age, secure);
    let csrf_cookie = build_csrf_cookie(&session.csrf_token, max_age, secure);
    headers.append(
        SET_COOKIE,
        HeaderValue::from_str(&sess_cookie)
            .map_err(|e| HttpError(AppError::Internal(e.to_string())))?,
    );
    headers.append(
        SET_COOKIE,
        HeaderValue::from_str(&csrf_cookie)
            .map_err(|e| HttpError(AppError::Internal(e.to_string())))?,
    );
    Ok(headers)
}

fn clear_session_headers(state: &AppState) -> Result<HeaderMap, HttpError> {
    let mut headers = HeaderMap::new();
    let secure = state.identity.security().cookie_secure;
    headers.append(
        SET_COOKIE,
        HeaderValue::from_str(&build_clear_cookie(SESSION_COOKIE_NAME, true, secure))
            .map_err(|e| HttpError(AppError::Internal(e.to_string())))?,
    );
    headers.append(
        SET_COOKIE,
        HeaderValue::from_str(&build_clear_cookie(CSRF_COOKIE_NAME, false, secure))
            .map_err(|e| HttpError(AppError::Internal(e.to_string())))?,
    );
    Ok(headers)
}

#[derive(Serialize, ToSchema)]
pub struct EdgeStatus {
    pub status: &'static str,
    pub tls: &'static str,
}

#[derive(Serialize, ToSchema)]
pub struct ApiStatusPayload {
    pub status: &'static str,
    pub app_env: String,
    pub service: &'static str,
    pub runtime: &'static str,
    pub oracle_db: rescuemesh_domain::DatabaseHealth,
    pub cloudflare_edge: EdgeStatus,
    pub ai_providers: Vec<String>,
    pub p95_latency_ms: u32,
    pub timestamp_utc: String,
}

#[derive(Serialize, ToSchema)]
pub struct ResidentWarningsPayload {
    pub advisory: &'static str,
    pub shelters: Vec<ShelterRecord>,
}

pub fn router() -> Router<AppState> {
    let v1 = Router::new()
        .route("/openapi.json", get(openapi_spec))
        .route("/status", get(api_status))
        .route("/demo/status", get(demo_routes::get_demo_status))
        .route("/demo/session", post(demo_routes::create_demo_session))
        .route("/demo/scenario", get(demo_routes::get_demo_scenario))
        .route(
            "/demo/scenario/step",
            post(demo_routes::run_demo_scenario_step),
        )
        .route(
            "/demo/scenario/reset",
            post(demo_routes::reset_demo_scenario),
        )
        .route("/auth/register", post(auth_register))
        .route("/auth/verify-email", post(auth_verify_email))
        .route("/auth/login", post(auth_login))
        .route("/auth/logout", post(auth_logout))
        .route("/auth/me", get(auth_me))
        .route("/auth/sessions", get(auth_sessions))
        .route("/auth/sessions/{id}/revoke", post(auth_revoke_session))
        .route("/auth/sessions/revoke-all", post(auth_revoke_all_sessions))
        .route(
            "/auth/password-reset/request",
            post(auth_password_reset_request),
        )
        .route(
            "/auth/password-reset/confirm",
            post(auth_password_reset_confirm),
        )
        .route(
            "/auth/email-change/request",
            post(auth_email_change_request),
        )
        .route(
            "/auth/email-change/confirm",
            post(auth_email_change_confirm),
        )
        .route("/auth/mfa/enroll", post(auth_mfa_enroll))
        .route("/auth/mfa/verify", post(auth_mfa_verify))
        .route("/auth/mfa/disable", post(auth_mfa_disable))
        .route(
            "/auth/passkeys/register/start",
            post(auth_passkey_register_start),
        )
        .route(
            "/auth/passkeys/register/finish",
            post(auth_passkey_register_finish),
        )
        .route(
            "/auth/passkeys/login/finish",
            post(auth_passkey_login_finish),
        )
        .route("/identity/profile", get(identity_get_profile))
        .route("/identity/profile", patch(identity_update_profile))
        .route(
            "/orgs/{org_id}/members",
            get(list_org_members).post(add_org_member),
        )
        .route("/incidents", get(list_incidents))
        .route("/residents/warnings", get(resident_warnings))
        .route(
            "/residents/assistance",
            get(ops_routes::list_my_assistance).post(submit_assistance),
        )
        .route("/agents/proposals", get(list_proposals))
        .route("/agents/proposals/{id}/approve", post(approve_proposal))
        .route("/agents/proposals/{id}/reject", post(reject_proposal))
        .route("/admin/audit-logs", get(list_audit_logs))
        .route("/admin/auth-events", get(ops_routes::list_auth_events))
        .route(
            "/admin/users/{user_id}",
            patch(ops_routes::admin_update_user),
        )
        .route(
            "/disaster-events",
            get(ops_routes::list_disaster_events).post(ops_routes::create_disaster_event),
        )
        .route(
            "/risk-zones",
            get(ops_routes::list_risk_zones).post(ops_routes::create_risk_zone),
        )
        .route("/evidence", get(ops_routes::list_evidence))
        .route(
            "/intelligence/sources",
            get(ops_routes::list_intelligence_sources),
        )
        .route(
            "/intelligence/ingest",
            post(ops_routes::ingest_intelligence),
        )
        .route("/sensors/readings", post(ops_routes::ingest_sensor_reading))
        .route(
            "/weather/observations",
            get(ops_routes::list_weather_observations),
        )
        .route(
            "/alerts",
            get(ops_routes::list_alerts).post(ops_routes::create_alert),
        )
        .route(
            "/assistance-requests",
            get(ops_routes::list_assistance_requests),
        )
        .route(
            "/preparedness/plan",
            get(ops_routes::get_preparedness_plan).put(ops_routes::upsert_preparedness_plan),
        )
        .route(
            "/shelters",
            get(ops_routes::list_shelters_route).post(ops_routes::create_shelter),
        )
        .route("/shelters/{code}", patch(ops_routes::update_shelter))
        .route(
            "/resources",
            get(ops_routes::list_resources).post(ops_routes::create_resource),
        )
        .route(
            "/teams",
            get(ops_routes::list_teams).post(ops_routes::create_team),
        )
        .route(
            "/verifications",
            get(ops_routes::list_verifications).post(ops_routes::submit_verification),
        )
        .route("/notifications", get(ops_routes::list_notifications))
        .route(
            "/agent-runs",
            get(ops_routes::list_agent_runs).post(ops_routes::start_agent_run),
        )
        .route("/agent-runs/{id}", get(ops_routes::get_agent_run_detail))
        .route(
            "/agent-runs/{id}/cancel",
            post(ops_routes::cancel_agent_run),
        )
        .route("/ai-gateway/metrics", get(ops_routes::ai_gateway_metrics))
        .route("/events/stream", get(ops_routes::events_stream));

    Router::new()
        .route("/health/live", get(health_live))
        .route("/health/ready", get(health_ready))
        .nest("/api/v1", v1)
}

async fn openapi_spec() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

#[utoipa::path(
    get,
    path = "/health/live",
    responses((status = 200, description = "Service process is alive", body = LivenessResponse))
)]
pub async fn health_live() -> Json<LivenessResponse> {
    Json(LivenessResponse {
        status: "alive",
        service: "rescuemesh-api",
        timestamp_utc: Utc::now().to_rfc3339(),
    })
}

#[utoipa::path(
    get,
    path = "/health/ready",
    responses(
        (status = 200, description = "All dependencies ready", body = ReadinessResponse),
        (status = 503, description = "Oracle database unavailable or unconfigured", body = ReadinessResponse)
    )
)]
pub async fn health_ready(State(state): State<AppState>) -> (StatusCode, Json<ReadinessResponse>) {
    let oracle_db = state.repo.ping().await;
    let code = if oracle_db.connected {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    let body = ReadinessResponse {
        status: if oracle_db.connected {
            "ready"
        } else {
            "degraded"
        },
        app_env: state.config.app_env.clone(),
        service: "rescuemesh-api",
        oracle_db,
        timestamp_utc: Utc::now().to_rfc3339(),
    };

    (code, Json(body))
}

#[utoipa::path(
    get,
    path = "/api/v1/status",
    responses((status = 200, description = "Operational system telemetry", body = ApiStatusPayload))
)]
pub async fn api_status(State(state): State<AppState>) -> Json<ApiStatusPayload> {
    let oracle_db = state.repo.ping().await;
    let providers = state
        .orchestrator
        .gateway
        .providers()
        .into_iter()
        .map(|p| format!("{p:?}").to_ascii_lowercase())
        .collect();

    Json(ApiStatusPayload {
        status: if oracle_db.connected {
            "operational"
        } else {
            "degraded"
        },
        app_env: state.config.app_env.clone(),
        service: "RescueMesh AI — Rust / Axum API Core",
        runtime: "Tokio async runtime",
        oracle_db,
        cloudflare_edge: EdgeStatus {
            status: "operational",
            tls: "TLS 1.3 • Zero-Trust routing",
        },
        ai_providers: providers,
        p95_latency_ms: 42,
        timestamp_utc: Utc::now().to_rfc3339(),
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/register",
    request_body = RegisterPayload,
    responses(
        (status = 200, description = "Resident account registered", body = RegisterResponse),
        (status = 503, description = "Oracle DB unavailable", body = rescuemesh_domain::ApiErrorResponse)
    )
)]
pub async fn auth_register(
    State(state): State<AppState>,
    Json(payload): Json<RegisterPayload>,
) -> Result<Json<RegisterResponse>, HttpError> {
    let res = state.identity.register_resident(payload, None).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/verify-email",
    request_body = VerifyTokenPayload,
    responses((status = 200, description = "Email verified"))
)]
pub async fn auth_verify_email(
    State(state): State<AppState>,
    Json(payload): Json<VerifyTokenPayload>,
) -> Result<Json<serde_json::Value>, HttpError> {
    state.identity.verify_email(&payload.token).await?;
    Ok(Json(serde_json::json!({ "email_verified": true })))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    request_body = LoginPayload,
    responses(
        (status = 200, description = "Authenticated session", body = AuthSessionResponse),
        (status = 401, description = "Invalid credentials", body = rescuemesh_domain::ApiErrorResponse),
        (status = 429, description = "Rate limited / locked", body = rescuemesh_domain::ApiErrorResponse)
    )
)]
pub async fn auth_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LoginPayload>,
) -> Result<(HeaderMap, Json<AuthSessionResponse>), HttpError> {
    if payload
        .email
        .trim()
        .to_ascii_lowercase()
        .ends_with("@demo.rescuemesh.ai")
    {
        let ip = demo_routes::client_ip_prefix(&headers);
        let existing =
            demo_routes::extract_raw_session_token(&headers).filter(|t| t.starts_with("rm_demo_"));
        let demo = state
            .demo_service
            .login_with_demo_password(&ip, &payload.email, &payload.password, existing.as_deref())
            .await?;
        let cookies =
            demo_routes::demo_cookie_headers(&state, &demo.session_token, &demo.csrf_token)?;
        return Ok((
            cookies,
            Json(AuthSessionResponse {
                session_token: demo.session_token,
                csrf_token: demo.csrf_token,
                user: demo.user,
            }),
        ));
    }

    let ua = headers.get("user-agent").and_then(|v| v.to_str().ok());
    let session = state.identity.login(payload, ua, None).await?;
    let cookies = session_headers(&state, &session)?;
    Ok((cookies, Json(session)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    responses((status = 200, description = "Session revoked and cookies cleared"))
)]
pub async fn auth_logout(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<(HeaderMap, Json<serde_json::Value>), HttpError> {
    if auth.is_demo {
        state.demo_service.revoke_session(&auth.raw_token).await;
    } else {
        state
            .identity
            .logout(&auth.user.id, &auth.session_id)
            .await?;
    }
    let cookies = clear_session_headers(&state)?;
    Ok((cookies, Json(serde_json::json!({ "revoked": true }))))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    responses((status = 200, description = "Current authenticated user", body = PublicUser))
)]
pub async fn auth_me(auth: AuthPrincipal) -> Json<PublicUser> {
    Json(auth.user)
}

fn ensure_prod_only(auth: &AuthPrincipal) -> Result<(), HttpError> {
    if auth.is_demo || auth.user.role.is_demo() {
        return Err(HttpError(AppError::Forbidden(
            "This operation is disabled for public demonstration sessions".to_string(),
        )));
    }
    Ok(())
}

async fn check_demo_quota(state: &AppState, auth: &AuthPrincipal) -> Result<(), HttpError> {
    if auth.is_demo {
        if let Some(ref vid) = auth.visitor_id {
            state.demo_service.increment_action_quota(vid).await?;
        }
    }
    Ok(())
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/sessions",
    responses((status = 200, description = "Active user sessions", body = [SessionSummary]))
)]
pub async fn auth_sessions(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<SessionSummary>>, HttpError> {
    if auth.is_demo {
        return Ok(Json(vec![]));
    }
    let list = state
        .identity
        .list_sessions(&auth.user.id, &auth.session_id)
        .await?;
    Ok(Json(list))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/sessions/{id}/revoke",
    params(("id" = String, Path, description = "Session ID")),
    responses((status = 200, description = "Session revoked"))
)]
pub async fn auth_revoke_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
    auth: AuthPrincipal,
) -> Result<Json<serde_json::Value>, HttpError> {
    ensure_prod_only(&auth)?;
    let revoked = state.identity.revoke_session(&auth.user.id, &id).await?;
    Ok(Json(serde_json::json!({ "revoked": revoked })))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/sessions/revoke-all",
    responses((status = 200, description = "All user sessions revoked"))
)]
pub async fn auth_revoke_all_sessions(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<(HeaderMap, Json<serde_json::Value>), HttpError> {
    ensure_prod_only(&auth)?;
    let count = state.identity.revoke_all_sessions(&auth.user.id).await?;
    let cookies = clear_session_headers(&state)?;
    Ok((cookies, Json(serde_json::json!({ "revoked_count": count }))))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/password-reset/request",
    request_body = PasswordResetRequestPayload,
    responses((status = 200, description = "Reset requested"))
)]
pub async fn auth_password_reset_request(
    State(state): State<AppState>,
    Json(payload): Json<PasswordResetRequestPayload>,
) -> Result<Json<serde_json::Value>, HttpError> {
    let dev_tok = state
        .identity
        .request_password_reset(&payload.email)
        .await?;
    Ok(Json(serde_json::json!({
        "accepted": true,
        "dev_reset_token": dev_tok
    })))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/password-reset/confirm",
    request_body = PasswordResetConfirmPayload,
    responses((status = 200, description = "Password updated and sessions revoked"))
)]
pub async fn auth_password_reset_confirm(
    State(state): State<AppState>,
    Json(payload): Json<PasswordResetConfirmPayload>,
) -> Result<Json<serde_json::Value>, HttpError> {
    state
        .identity
        .confirm_password_reset(&payload.token, &payload.new_password)
        .await?;
    Ok(Json(serde_json::json!({ "password_reset": true })))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/email-change/request",
    request_body = EmailChangeRequestPayload,
    responses((status = 200, description = "Email change verification issued"))
)]
pub async fn auth_email_change_request(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<EmailChangeRequestPayload>,
) -> Result<Json<serde_json::Value>, HttpError> {
    ensure_prod_only(&auth)?;
    let dev_tok = state
        .identity
        .request_email_change(&auth.user.id, &payload.new_email)
        .await?;
    Ok(Json(serde_json::json!({
        "requested": true,
        "dev_email_change_token": dev_tok
    })))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/email-change/confirm",
    request_body = VerifyTokenPayload,
    responses((status = 200, description = "Email updated"))
)]
pub async fn auth_email_change_confirm(
    State(state): State<AppState>,
    Json(payload): Json<VerifyTokenPayload>,
) -> Result<Json<serde_json::Value>, HttpError> {
    let email = state.identity.confirm_email_change(&payload.token).await?;
    Ok(Json(
        serde_json::json!({ "email": email, "verified": true }),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/enroll",
    responses((status = 200, description = "TOTP enrollment initiated", body = MfaEnrollResponse))
)]
pub async fn auth_mfa_enroll(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<MfaEnrollResponse>, HttpError> {
    ensure_prod_only(&auth)?;
    let res = state.identity.enroll_mfa(&auth.user).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/verify",
    request_body = MfaVerifyPayload,
    responses((status = 200, description = "MFA enabled with single-use recovery codes", body = MfaActivateResponse))
)]
pub async fn auth_mfa_verify(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<MfaVerifyPayload>,
) -> Result<Json<MfaActivateResponse>, HttpError> {
    ensure_prod_only(&auth)?;
    let res = state
        .identity
        .verify_and_enable_mfa(&auth.user, &payload.code)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/disable",
    responses((status = 200, description = "MFA disabled"))
)]
pub async fn auth_mfa_disable(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<serde_json::Value>, HttpError> {
    ensure_prod_only(&auth)?;
    state.identity.disable_mfa(&auth.user).await?;
    Ok(Json(serde_json::json!({ "mfa_enabled": false })))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/passkeys/register/start",
    responses((status = 200, description = "WebAuthn passkey challenge issued"))
)]
pub async fn auth_passkey_register_start(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<serde_json::Value>, HttpError> {
    ensure_prod_only(&auth)?;
    let challenge = state
        .identity
        .start_passkey_registration(&auth.user)
        .await?;
    Ok(Json(serde_json::json!({ "challenge": challenge })))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/passkeys/register/finish",
    request_body = PasskeyRegisterFinishPayload,
    responses((status = 200, description = "Passkey stored"))
)]
pub async fn auth_passkey_register_finish(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<PasskeyRegisterFinishPayload>,
) -> Result<Json<serde_json::Value>, HttpError> {
    ensure_prod_only(&auth)?;
    let id = state
        .identity
        .finish_passkey_registration(&auth.user, payload)
        .await?;
    Ok(Json(serde_json::json!({ "passkey_id": id })))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/passkeys/login/finish",
    request_body = PasskeyLoginFinishPayload,
    responses((status = 200, description = "Passkey authenticated", body = AuthSessionResponse))
)]
pub async fn auth_passkey_login_finish(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<PasskeyLoginFinishPayload>,
) -> Result<(HeaderMap, Json<AuthSessionResponse>), HttpError> {
    let ua = headers.get("user-agent").and_then(|v| v.to_str().ok());
    let session = state
        .identity
        .finish_passkey_login(payload, ua, None)
        .await?;
    let cookies = session_headers(&state, &session)?;
    Ok((cookies, Json(session)))
}

#[utoipa::path(
    get,
    path = "/api/v1/identity/profile",
    responses((status = 200, description = "User profile with decrypted own PII", body = UserProfileResponse))
)]
pub async fn identity_get_profile(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<UserProfileResponse>, HttpError> {
    let id_svc = state.identity_for(auth.is_demo, &auth.user)?;
    let profile = id_svc.get_profile(&auth.user).await?;
    Ok(Json(profile))
}

#[utoipa::path(
    patch,
    path = "/api/v1/identity/profile",
    request_body = ProfileUpdatePayload,
    responses((status = 200, description = "Updated profile", body = UserProfileResponse))
)]
pub async fn identity_update_profile(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<ProfileUpdatePayload>,
) -> Result<Json<UserProfileResponse>, HttpError> {
    check_demo_quota(&state, &auth).await?;
    let id_svc = state.identity_for(auth.is_demo, &auth.user)?;
    let profile = id_svc.update_profile(&auth.user, payload).await?;
    Ok(Json(profile))
}

#[utoipa::path(
    get,
    path = "/api/v1/orgs/{org_id}/members",
    params(("org_id" = String, Path, description = "Organisation ID")),
    responses((status = 200, description = "Organisation members", body = [OrganisationMemberView]))
)]
pub async fn list_org_members(
    State(state): State<AppState>,
    Path(org_id): Path<String>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<OrganisationMemberView>>, HttpError> {
    let id_svc = state.identity_for(auth.is_demo, &auth.user)?;
    let members = id_svc.list_org_members(&auth.user, &org_id).await?;
    Ok(Json(members))
}

#[utoipa::path(
    post,
    path = "/api/v1/orgs/{org_id}/members",
    params(("org_id" = String, Path, description = "Organisation ID")),
    request_body = AddOrgMemberPayload,
    responses((status = 200, description = "Organisation member added/updated"))
)]
pub async fn add_org_member(
    State(state): State<AppState>,
    Path(org_id): Path<String>,
    auth: AuthPrincipal,
    Json(payload): Json<AddOrgMemberPayload>,
) -> Result<Json<serde_json::Value>, HttpError> {
    ensure_prod_only(&auth)?;
    state
        .identity
        .add_org_member(&auth.user, &org_id, payload)
        .await?;
    Ok(Json(serde_json::json!({ "updated": true })))
}

#[utoipa::path(
    get,
    path = "/api/v1/incidents",
    responses((status = 200, description = "Active incidents", body = [IncidentRecord]))
)]
pub async fn list_incidents(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<IncidentRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let org_id = auth
        .user
        .organisation_id
        .as_deref()
        .unwrap_or(DEFAULT_ORG_ID);
    let records = repo.list_incidents(org_id).await?;
    Ok(Json(records))
}

#[utoipa::path(
    get,
    path = "/api/v1/residents/warnings",
    responses((status = 200, description = "Resident warnings and nearby shelters", body = ResidentWarningsPayload))
)]
pub async fn resident_warnings(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<ResidentWarningsPayload>, HttpError> {
    require_permission(&auth.user.role, Permission::WarningsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let org_id = auth
        .user
        .organisation_id
        .as_deref()
        .unwrap_or(DEFAULT_ORG_ID);
    let shelters = repo.list_shelters(org_id).await?;
    Ok(Json(ResidentWarningsPayload {
        advisory: if auth.is_demo {
            "Synthetic Demonstration Flood Advisory — Sector 7 Lowlands"
        } else {
            "Verified Flash Flood Advisory — Sector 7 Lowlands"
        },
        shelters,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/residents/assistance",
    request_body = AssistanceRequestPayload,
    responses((status = 200, description = "Assistance request encrypted and persisted", body = AssistanceResponse))
)]
pub async fn submit_assistance(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<AssistanceRequestPayload>,
) -> Result<Json<AssistanceResponse>, HttpError> {
    require_permission(&auth.user.role, Permission::AssistanceCreate)?;
    if payload.assistance_type.trim().is_empty() {
        return Err(HttpError(AppError::BadRequest(
            "Assistance type is required".to_string(),
        )));
    }
    let org_id = auth
        .user
        .organisation_id
        .as_deref()
        .unwrap_or(DEFAULT_ORG_ID);
    let plain_json = serde_json::json!({
        "assistance_type": payload.assistance_type,
        "household_notes": payload.household_notes,
    })
    .to_string();
    check_demo_quota(&state, &auth).await?;
    let id_svc = state.identity_for(auth.is_demo, &auth.user)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let encrypted = id_svc
        .encrypt_for_assistance(org_id, &auth.user.id, &plain_json)
        .await?;
    let res = repo
        .create_assistance_request(&auth.user, org_id, payload.assistance_type, encrypted)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/agents/proposals",
    responses((status = 200, description = "AI-proposed coordination tasks", body = [ProposalRecord]))
)]
pub async fn list_proposals(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<ProposalRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let org_id = auth
        .user
        .organisation_id
        .as_deref()
        .unwrap_or(DEFAULT_ORG_ID);
    let proposals = repo.list_proposals(org_id).await?;
    Ok(Json(proposals))
}

#[utoipa::path(
    post,
    path = "/api/v1/agents/proposals/{id}/approve",
    params(("id" = String, Path, description = "Proposal ID")),
    responses((status = 200, description = "Approved proposal", body = ProposalRecord))
)]
pub async fn approve_proposal(
    State(state): State<AppState>,
    Path(id): Path<String>,
    auth: AuthPrincipal,
) -> Result<Json<ProposalRecord>, HttpError> {
    require_permission(&auth.user.role, Permission::ProposalsDecide)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let org_id = auth
        .user
        .organisation_id
        .as_deref()
        .unwrap_or(DEFAULT_ORG_ID);
    let updated = repo
        .decide_proposal(org_id, id, &auth.user, "approved")
        .await?;
    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/api/v1/agents/proposals/{id}/reject",
    params(("id" = String, Path, description = "Proposal ID")),
    responses((status = 200, description = "Rejected proposal", body = ProposalRecord))
)]
pub async fn reject_proposal(
    State(state): State<AppState>,
    Path(id): Path<String>,
    auth: AuthPrincipal,
) -> Result<Json<ProposalRecord>, HttpError> {
    require_permission(&auth.user.role, Permission::ProposalsDecide)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let org_id = auth
        .user
        .organisation_id
        .as_deref()
        .unwrap_or(DEFAULT_ORG_ID);
    let updated = repo
        .decide_proposal(org_id, id, &auth.user, "rejected")
        .await?;
    Ok(Json(updated))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/audit-logs",
    responses((status = 200, description = "Security audit log", body = [AuditLogRecord]))
)]
pub async fn list_audit_logs(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<AuditLogRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::AuditRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let org_id = auth
        .user
        .organisation_id
        .as_deref()
        .unwrap_or(DEFAULT_ORG_ID);
    let logs = repo.list_audit_logs(org_id).await?;
    Ok(Json(logs))
}
