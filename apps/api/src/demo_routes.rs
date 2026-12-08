use crate::{
    error::HttpError,
    routes::{extract_cookie, AuthPrincipal},
    state::AppState,
};
use axum::{
    extract::State,
    http::{
        header::{AUTHORIZATION, COOKIE, SET_COOKIE},
        HeaderMap, HeaderValue,
    },
    Json,
};
use rescuemesh_domain::{
    AppError, DemoEnvironmentStatus, DemoScenarioState, DemoScenarioStepRequest,
    DemoSessionRequest, DemoSessionResponse,
};
use rescuemesh_security::{build_csrf_cookie, build_session_cookie, SESSION_COOKIE_NAME};

pub fn client_ip_prefix(headers: &HeaderMap) -> String {
    let raw = headers
        .get("cf-connecting-ip")
        .or_else(|| headers.get("x-forwarded-for"))
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .unwrap_or("127.0.0.1");
    raw.chars().take(48).collect()
}

pub fn extract_raw_session_token(headers: &HeaderMap) -> Option<String> {
    if let Some(auth) = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
    {
        return Some(auth.trim().to_string());
    }
    headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|c| extract_cookie(c, SESSION_COOKIE_NAME))
}

pub fn demo_cookie_headers(
    state: &AppState,
    token: &str,
    csrf: &str,
) -> Result<HeaderMap, HttpError> {
    let mut headers = HeaderMap::new();
    let max_age = state.config.demo.session_ttl_minutes * 60;
    let secure = state.config.security.cookie_secure;
    headers.append(
        SET_COOKIE,
        HeaderValue::from_str(&build_session_cookie(token, max_age, secure))
            .map_err(|e| HttpError(AppError::Internal(e.to_string())))?,
    );
    headers.append(
        SET_COOKIE,
        HeaderValue::from_str(&build_csrf_cookie(csrf, max_age, secure))
            .map_err(|e| HttpError(AppError::Internal(e.to_string())))?,
    );
    Ok(headers)
}

#[utoipa::path(
    get,
    path = "/api/v1/demo/status",
    responses((status = 200, description = "Public demonstration environment metadata and identities", body = DemoEnvironmentStatus))
)]
pub async fn get_demo_status(State(state): State<AppState>) -> Json<DemoEnvironmentStatus> {
    Json(state.demo_service.status().await)
}

#[utoipa::path(
    post,
    path = "/api/v1/demo/session",
    request_body = DemoSessionRequest,
    responses(
        (status = 200, description = "Issued short-lived isolated demo session", body = DemoSessionResponse),
        (status = 429, description = "Rate limit or capacity exceeded", body = rescuemesh_domain::ApiErrorResponse)
    )
)]
pub async fn create_demo_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<DemoSessionRequest>,
) -> Result<(HeaderMap, Json<DemoSessionResponse>), HttpError> {
    let ip = client_ip_prefix(&headers);
    let existing = extract_raw_session_token(&headers).filter(|t| t.starts_with("rm_demo_"));
    let res = state
        .demo_service
        .create_or_switch_session(
            &ip,
            existing.as_deref(),
            &payload.role,
            payload.reset_visitor.unwrap_or(false),
        )
        .await?;
    let cookies = demo_cookie_headers(&state, &res.session_token, &res.csrf_token)?;
    Ok((cookies, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/demo/scenario",
    responses((status = 200, description = "Visitor-isolated 8-step scenario state", body = DemoScenarioState))
)]
pub async fn get_demo_scenario(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Json<DemoScenarioState> {
    let existing = extract_raw_session_token(&headers).filter(|t| t.starts_with("rm_demo_"));
    let active = if let Some(tok) = existing {
        state.demo_service.authenticate_session(&tok).await.ok()
    } else {
        None
    };
    Json(state.demo_service.scenario_state(active.as_ref()).await)
}

#[utoipa::path(
    post,
    path = "/api/v1/demo/scenario/step",
    request_body = DemoScenarioStepRequest,
    responses(
        (status = 200, description = "Executed synthetic scenario step", body = DemoScenarioState),
        (status = 403, description = "Role permission or isolation check failed", body = rescuemesh_domain::ApiErrorResponse)
    )
)]
pub async fn run_demo_scenario_step(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<DemoScenarioStepRequest>,
) -> Result<Json<DemoScenarioState>, HttpError> {
    if !auth.is_demo || !auth.user.role.is_demo() {
        return Err(HttpError(AppError::Forbidden(
            "Scenario execution requires an active demonstration session".to_string(),
        )));
    }
    let active = state
        .demo_service
        .authenticate_session(&auth.raw_token)
        .await?;
    let next_state = state
        .demo_service
        .execute_scenario_step(&active, payload.step)
        .await?;
    Ok(Json(next_state))
}

#[utoipa::path(
    post,
    path = "/api/v1/demo/scenario/reset",
    responses((status = 200, description = "Reset visitor demonstration sandbox", body = DemoScenarioState))
)]
pub async fn reset_demo_scenario(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<DemoScenarioState>, HttpError> {
    if !auth.is_demo || !auth.user.role.is_demo() {
        return Err(HttpError(AppError::Forbidden(
            "Scenario reset requires an active demonstration session".to_string(),
        )));
    }
    let active = state
        .demo_service
        .authenticate_session(&auth.raw_token)
        .await?;
    let reset = state.demo_service.reset_scenario(&active).await?;
    Ok(Json(reset))
}
