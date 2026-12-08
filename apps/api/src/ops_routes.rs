use crate::{error::HttpError, routes::AuthPrincipal, state::AppState};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::sse::{Event, KeepAlive, Sse},
    Json,
};
use rescuemesh_ai_gateway::ProviderHealthMetric;
use rescuemesh_domain::{
    AdminUpdateUserPayload, AgentEventRecord, AgentRunSummary, AiProviderLogRecord, AppError,
    AssistanceRequestSummary, AuthEventRecord, CreateAlertPayload, CreateDisasterEventPayload,
    CreateResourcePayload, CreateResponseTeamPayload, CreateRiskZonePayload, CreateShelterPayload,
    DisasterEventDetail, EmergencyAlertRecord, EmergencyResourceRecord, IngestionProviderStatus,
    IotSensorIngestPayload, NormalizedEvidenceRecord, NotificationRecord, OrganisationMemberView,
    Permission, PreparednessPlanRecord, ResponseTeamRecord, RiskZoneRecord, SensorReadingRecord,
    ShelterRecord, StartAgentRunPayload, UpdateShelterPayload, UpsertPreparednessPlanPayload,
    VerificationAgentOutput, VerificationRecordView, WeatherObservationRecord,
};
use rescuemesh_identity::DEFAULT_ORG_ID;
use rescuemesh_security::require_permission;
use rescuemesh_weather::IngestionTarget;
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::Stream;
use tokio_stream::StreamExt;
use utoipa::ToSchema;

fn org_of(auth: &AuthPrincipal) -> &str {
    auth.user
        .organisation_id
        .as_deref()
        .unwrap_or(DEFAULT_ORG_ID)
}

async fn check_demo_quota(state: &AppState, auth: &AuthPrincipal) -> Result<(), HttpError> {
    if auth.is_demo {
        if let Some(ref vid) = auth.visitor_id {
            state.demo_service.increment_action_quota(vid).await?;
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct IngestRequestPayload {
    pub sector: String,
    pub latitude: f64,
    pub longitude: f64,
    pub disaster_event_id: Option<String>,
    pub usgs_site_id: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IngestResponsePayload {
    pub ingested_count: usize,
    pub highest_severity: String,
    pub freshness_ok: bool,
    pub conflicting_sources: Vec<String>,
    pub stale_sources: Vec<String>,
    pub unavailable_sources: Vec<String>,
    pub records: Vec<NormalizedEvidenceRecord>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AgentRunDetailResponse {
    pub run: AgentRunSummary,
    pub events: Vec<AgentEventRecord>,
    pub provider_logs: Vec<AiProviderLogRecord>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EnqueueRunResponse {
    pub run: AgentRunSummary,
    pub created: bool,
}

#[derive(Debug, Deserialize)]
pub struct StartRunQuery {
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VerifyTaskPayload {
    pub task_id: String,
    pub completion_notes: String,
    pub evidence_ids: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VerifyTaskResponse {
    pub agent_output: VerificationAgentOutput,
    pub record: VerificationRecordView,
}

#[utoipa::path(
    get,
    path = "/api/v1/disaster-events",
    responses((status = 200, description = "Disaster events list", body = [DisasterEventDetail]))
)]
pub async fn list_disaster_events(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<DisasterEventDetail>>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_disaster_events(org_of(&auth)).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/disaster-events",
    request_body = CreateDisasterEventPayload,
    responses((status = 201, description = "Disaster event created", body = DisasterEventDetail))
)]
pub async fn create_disaster_event(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<CreateDisasterEventPayload>,
) -> Result<(StatusCode, Json<DisasterEventDetail>), HttpError> {
    require_permission(&auth.user.role, Permission::OperationsManage)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let rec = repo.create_disaster_event(org_of(&auth), &payload).await?;
    Ok((StatusCode::CREATED, Json(rec)))
}

#[utoipa::path(
    get,
    path = "/api/v1/risk-zones",
    responses((status = 200, description = "Risk zones", body = [RiskZoneRecord]))
)]
pub async fn list_risk_zones(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<RiskZoneRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::WarningsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_risk_zones(org_of(&auth)).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/risk-zones",
    request_body = CreateRiskZonePayload,
    responses((status = 201, description = "Risk zone created", body = RiskZoneRecord))
)]
pub async fn create_risk_zone(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<CreateRiskZonePayload>,
) -> Result<(StatusCode, Json<RiskZoneRecord>), HttpError> {
    require_permission(&auth.user.role, Permission::OperationsManage)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let rec = repo.create_risk_zone(org_of(&auth), &payload).await?;
    Ok((StatusCode::CREATED, Json(rec)))
}

#[utoipa::path(
    get,
    path = "/api/v1/evidence",
    responses((status = 200, description = "Normalised disaster evidence records", body = [NormalizedEvidenceRecord]))
)]
pub async fn list_evidence(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<NormalizedEvidenceRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_evidence_records(org_of(&auth), 50).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/intelligence/sources",
    responses((status = 200, description = "Configured disaster intelligence source status and freshness", body = [IngestionProviderStatus]))
)]
pub async fn list_intelligence_sources(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<IngestionProviderStatus>>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_evidence_sources(org_of(&auth)).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/intelligence/ingest",
    request_body = IngestRequestPayload,
    responses((status = 200, description = "Triggered live ingestion cycle", body = IngestResponsePayload))
)]
pub async fn ingest_intelligence(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<IngestRequestPayload>,
) -> Result<Json<IngestResponsePayload>, HttpError> {
    require_permission(&auth.user.role, Permission::IntelligenceIngest)?;
    if auth.is_demo || auth.user.role.is_demo() {
        return Err(HttpError(AppError::Forbidden(
            "External live upstream ingestion is disabled in public demo sessions; use the synthetic Explore Demo scenario.".to_string(),
        )));
    }
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let org_id = org_of(&auth).to_string();
    let target = IngestionTarget {
        organisation_id: org_id,
        disaster_event_id: payload.disaster_event_id,
        sector: payload.sector,
        latitude: payload.latitude,
        longitude: payload.longitude,
        usgs_site_id: payload.usgs_site_id,
    };
    let batch = state
        .ingestion
        .ingest_target(repo.as_ref(), &target)
        .await?;
    Ok(Json(IngestResponsePayload {
        ingested_count: batch.records.len(),
        highest_severity: batch.highest_severity,
        freshness_ok: batch.freshness_ok,
        conflicting_sources: batch.conflicting_sources,
        stale_sources: batch.stale_sources,
        unavailable_sources: batch.unavailable_sources,
        records: batch.records,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/sensors/readings",
    request_body = IotSensorIngestPayload,
    responses((status = 201, description = "Authenticated IoT sensor reading persisted", body = SensorReadingRecord))
)]
pub async fn ingest_sensor_reading(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<IotSensorIngestPayload>,
) -> Result<(StatusCode, Json<SensorReadingRecord>), HttpError> {
    require_permission(&auth.user.role, Permission::SensorsIngest)?;
    check_demo_quota(&state, &auth).await?;
    if payload.sensor_code.trim().is_empty() || payload.metric_name.trim().is_empty() {
        return Err(HttpError(AppError::BadRequest(
            "sensor_code and metric_name are required".to_string(),
        )));
    }
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let rec = repo.insert_sensor_reading(org_of(&auth), &payload).await?;
    Ok((StatusCode::CREATED, Json(rec)))
}

#[utoipa::path(
    get,
    path = "/api/v1/weather/observations",
    responses((status = 200, description = "Weather observations", body = [WeatherObservationRecord]))
)]
pub async fn list_weather_observations(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<WeatherObservationRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::WarningsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(
        repo.list_weather_observations(org_of(&auth), 50).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/alerts",
    responses((status = 200, description = "Platform advisory alerts", body = [EmergencyAlertRecord]))
)]
pub async fn list_alerts(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<EmergencyAlertRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::WarningsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_alerts(org_of(&auth)).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/alerts",
    request_body = CreateAlertPayload,
    responses((status = 201, description = "Advisory alert issued", body = EmergencyAlertRecord))
)]
pub async fn create_alert(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<CreateAlertPayload>,
) -> Result<(StatusCode, Json<EmergencyAlertRecord>), HttpError> {
    require_permission(&auth.user.role, Permission::OperationsManage)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let org_id = org_of(&auth);
    let rec = repo.create_alert(org_id, &auth.user.id, &payload).await?;
    let _ = repo
        .enqueue_outbox_event(
            Some(org_id),
            "alert.issued",
            &serde_json::json!({
                "alert_id": rec.id,
                "title": rec.title,
                "severity": rec.severity,
            }),
        )
        .await;
    Ok((StatusCode::CREATED, Json(rec)))
}

#[utoipa::path(
    get,
    path = "/api/v1/assistance-requests",
    responses((status = 200, description = "Assistance requests metadata summary", body = [AssistanceRequestSummary]))
)]
pub async fn list_assistance_requests(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<AssistanceRequestSummary>>, HttpError> {
    require_permission(&auth.user.role, Permission::OperationsManage)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_assistance_requests(org_of(&auth)).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/preparedness/plan",
    responses((status = 200, description = "Resident preparedness plan", body = Option<PreparednessPlanRecord>))
)]
pub async fn get_preparedness_plan(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Option<PreparednessPlanRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::PreparednessManageOwn)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(
        repo.get_preparedness_plan(org_of(&auth), &auth.user.id)
            .await?,
    ))
}

#[utoipa::path(
    put,
    path = "/api/v1/preparedness/plan",
    request_body = UpsertPreparednessPlanPayload,
    responses((status = 200, description = "Updated preparedness plan", body = PreparednessPlanRecord))
)]
pub async fn upsert_preparedness_plan(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<UpsertPreparednessPlanPayload>,
) -> Result<Json<PreparednessPlanRecord>, HttpError> {
    require_permission(&auth.user.role, Permission::PreparednessManageOwn)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let rec = repo
        .upsert_preparedness_plan(org_of(&auth), &auth.user.id, &payload)
        .await?;
    Ok(Json(rec))
}

#[utoipa::path(
    get,
    path = "/api/v1/shelters",
    responses((status = 200, description = "Emergency shelters", body = [ShelterRecord]))
)]
pub async fn list_shelters_route(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<ShelterRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::WarningsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_shelters(org_of(&auth)).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/shelters",
    request_body = CreateShelterPayload,
    responses((status = 201, description = "Shelter created", body = ShelterRecord))
)]
pub async fn create_shelter(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<CreateShelterPayload>,
) -> Result<(StatusCode, Json<ShelterRecord>), HttpError> {
    require_permission(&auth.user.role, Permission::OperationsManage)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let rec = repo.create_shelter(org_of(&auth), &payload).await?;
    Ok((StatusCode::CREATED, Json(rec)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/shelters/{code}",
    params(("code" = String, Path, description = "Shelter code")),
    request_body = UpdateShelterPayload,
    responses((status = 200, description = "Shelter updated", body = ShelterRecord))
)]
pub async fn update_shelter(
    State(state): State<AppState>,
    Path(code): Path<String>,
    auth: AuthPrincipal,
    Json(payload): Json<UpdateShelterPayload>,
) -> Result<Json<ShelterRecord>, HttpError> {
    require_permission(&auth.user.role, Permission::OperationsManage)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(
        repo.update_shelter(org_of(&auth), &code, &payload).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/resources",
    responses((status = 200, description = "Emergency resources", body = [EmergencyResourceRecord]))
)]
pub async fn list_resources(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<EmergencyResourceRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_resources(org_of(&auth)).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/resources",
    request_body = CreateResourcePayload,
    responses((status = 201, description = "Emergency resource created", body = EmergencyResourceRecord))
)]
pub async fn create_resource(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<CreateResourcePayload>,
) -> Result<(StatusCode, Json<EmergencyResourceRecord>), HttpError> {
    require_permission(&auth.user.role, Permission::OperationsManage)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let rec = repo.create_resource(org_of(&auth), &payload).await?;
    Ok((StatusCode::CREATED, Json(rec)))
}

#[utoipa::path(
    get,
    path = "/api/v1/teams",
    responses((status = 200, description = "Response teams", body = [ResponseTeamRecord]))
)]
pub async fn list_teams(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<ResponseTeamRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_teams(org_of(&auth)).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/teams",
    request_body = CreateResponseTeamPayload,
    responses((status = 201, description = "Response team created", body = ResponseTeamRecord))
)]
pub async fn create_team(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<CreateResponseTeamPayload>,
) -> Result<(StatusCode, Json<ResponseTeamRecord>), HttpError> {
    require_permission(&auth.user.role, Permission::OperationsManage)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let rec = repo.create_team(org_of(&auth), &payload).await?;
    Ok((StatusCode::CREATED, Json(rec)))
}

#[utoipa::path(
    get,
    path = "/api/v1/verifications",
    responses((status = 200, description = "Verification records", body = [VerificationRecordView]))
)]
pub async fn list_verifications(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<VerificationRecordView>>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_verifications(org_of(&auth)).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/verifications",
    request_body = VerifyTaskPayload,
    responses((status = 200, description = "Task completion evaluated by Verification Agent", body = VerifyTaskResponse))
)]
pub async fn submit_verification(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Json(payload): Json<VerifyTaskPayload>,
) -> Result<Json<VerifyTaskResponse>, HttpError> {
    require_permission(&auth.user.role, Permission::VerificationDecide)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let orch = state.orchestrator_for(auth.is_demo, &auth.user)?;
    let (agent_output, record) = orch
        .verify_task_completion(
            repo.as_ref(),
            org_of(&auth),
            &payload.task_id,
            &payload.completion_notes,
            payload.evidence_ids,
        )
        .await?;
    Ok(Json(VerifyTaskResponse {
        agent_output,
        record,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/notifications",
    responses((status = 200, description = "User & org notifications", body = [NotificationRecord]))
)]
pub async fn list_notifications(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<NotificationRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::NotificationsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(
        repo.list_notifications(org_of(&auth), Some(&auth.user.id))
            .await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/agent-runs",
    responses((status = 200, description = "Multi-agent orchestration runs", body = [AgentRunSummary]))
)]
pub async fn list_agent_runs(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<AgentRunSummary>>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_agent_runs(org_of(&auth)).await?))
}

#[utoipa::path(
    post,
    path = "/api/v1/agent-runs",
    request_body = StartAgentRunPayload,
    responses((status = 200, description = "Agent workflow queued idempotently", body = EnqueueRunResponse))
)]
pub async fn start_agent_run(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    Query(query): Query<StartRunQuery>,
    Json(mut payload): Json<StartAgentRunPayload>,
) -> Result<Json<EnqueueRunResponse>, HttpError> {
    require_permission(&auth.user.role, Permission::AgentRunManage)?;
    check_demo_quota(&state, &auth).await?;
    if auth.is_demo {
        payload.trigger_live_ingestion = Some(false);
    }
    let repo = Arc::clone(state.repo_for(auth.is_demo, &auth.user)?);
    let orch = Arc::clone(state.orchestrator_for(auth.is_demo, &auth.user)?);
    let ingestion_opt = if auth.is_demo {
        None
    } else {
        Some(Arc::clone(&state.ingestion))
    };

    let org_id = org_of(&auth).to_string();
    let (mut run, _, created) = orch
        .enqueue_workflow(repo.as_ref(), &org_id, &payload)
        .await?;

    if created {
        if query.sync.unwrap_or(false) {
            if let Ok(Some(res)) = orch
                .process_next_job(repo.as_ref(), "api-sync", ingestion_opt.as_deref())
                .await
            {
                run = res.run;
            }
        } else {
            tokio::spawn(async move {
                let _ = orch
                    .process_next_job(repo.as_ref(), "api-async", ingestion_opt.as_deref())
                    .await;
            });
        }
    }

    Ok(Json(EnqueueRunResponse { run, created }))
}

#[utoipa::path(
    get,
    path = "/api/v1/agent-runs/{id}",
    params(("id" = String, Path, description = "Agent run ID")),
    responses((status = 200, description = "Agent run detail with structured step summaries and provider logs", body = AgentRunDetailResponse))
)]
pub async fn get_agent_run_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
    auth: AuthPrincipal,
) -> Result<Json<AgentRunDetailResponse>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let (run, events, provider_logs) = repo.get_agent_run_detail(org_of(&auth), &id).await?;
    Ok(Json(AgentRunDetailResponse {
        run,
        events,
        provider_logs,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/agent-runs/{id}/cancel",
    params(("id" = String, Path, description = "Agent run ID")),
    responses((status = 200, description = "Agent workflow cancelled", body = AgentRunSummary))
)]
pub async fn cancel_agent_run(
    State(state): State<AppState>,
    Path(id): Path<String>,
    auth: AuthPrincipal,
) -> Result<Json<AgentRunSummary>, HttpError> {
    require_permission(&auth.user.role, Permission::AgentRunManage)?;
    check_demo_quota(&state, &auth).await?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let orch = state.orchestrator_for(auth.is_demo, &auth.user)?;
    let summary = orch
        .cancel_workflow(repo.as_ref(), org_of(&auth), &id, &auth.user.id)
        .await?;
    Ok(Json(summary))
}

pub async fn ai_gateway_metrics(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<ProviderHealthMetric>>, HttpError> {
    require_permission(&auth.user.role, Permission::IncidentsRead)?;
    let orch = state.orchestrator_for(auth.is_demo, &auth.user)?;
    Ok(Json(orch.gateway.metrics_snapshot().await))
}

#[utoipa::path(
    get,
    path = "/api/v1/events/stream",
    responses((status = 200, description = "Authorised Server-Sent Events stream scoped by user organisation"))
)]
pub async fn events_stream(
    State(state): State<AppState>,
    auth: AuthPrincipal,
    headers: HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, HttpError> {
    require_permission(&auth.user.role, Permission::WarningsRead)?;
    let user_org = org_of(&auth).to_string();
    let last_id = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let orch = state.orchestrator_for(auth.is_demo, &auth.user)?;
    let rx = orch.subscribe();
    let initial = Event::default()
        .id(last_id.unwrap_or_else(|| "init".to_string()))
        .event("connected")
        .data(
            serde_json::json!({
                "organisation_id": user_org,
                "role": auth.user.role.as_str(),
            })
            .to_string(),
        );

    let live_stream = BroadcastStream::new(rx).filter_map(move |item| match item {
        Ok(ev) if ev.organisation_id == user_org => {
            let data = serde_json::to_string(&ev).unwrap_or_else(|_| "{}".to_string());
            Some(Ok(Event::default()
                .id(ev.event_id)
                .event(ev.topic)
                .data(data)))
        }
        _ => None,
    });

    let stream = tokio_stream::once(Ok(initial)).chain(live_stream);

    Ok(Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/residents/assistance",
    responses((status = 200, description = "Own assistance request history", body = [AssistanceRequestSummary]))
)]
pub async fn list_my_assistance(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<AssistanceRequestSummary>>, HttpError> {
    require_permission(&auth.user.role, Permission::AssistanceCreate)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(
        repo.list_user_assistance_requests(org_of(&auth), &auth.user.id)
            .await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/auth-events",
    responses((status = 200, description = "Authentication & security monitoring events", body = [AuthEventRecord]))
)]
pub async fn list_auth_events(
    State(state): State<AppState>,
    auth: AuthPrincipal,
) -> Result<Json<Vec<AuthEventRecord>>, HttpError> {
    require_permission(&auth.user.role, Permission::AuditRead)?;
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    Ok(Json(repo.list_auth_events(org_of(&auth)).await?))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/users/{user_id}",
    params(("user_id" = String, Path, description = "Target user ID")),
    request_body = AdminUpdateUserPayload,
    responses((status = 200, description = "Updated organisation member role/status", body = OrganisationMemberView))
)]
pub async fn admin_update_user(
    State(state): State<AppState>,
    Path(user_id): Path<String>,
    auth: AuthPrincipal,
    Json(payload): Json<AdminUpdateUserPayload>,
) -> Result<Json<OrganisationMemberView>, HttpError> {
    require_permission(&auth.user.role, Permission::OrganisationManageMembers)?;
    check_demo_quota(&state, &auth).await?;
    if auth.is_demo {
        if let Some(ref role) = payload.role {
            if !role.is_demo() {
                return Err(HttpError(AppError::Forbidden(
                    "Demo admin cannot promote accounts to production roles".to_string(),
                )));
            }
        }
    }
    let repo = state.repo_for(auth.is_demo, &auth.user)?;
    let updated = repo
        .admin_update_user(org_of(&auth), &user_id, &auth.user, &payload)
        .await?;
    Ok(Json(updated))
}
