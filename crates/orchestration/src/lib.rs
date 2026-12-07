use chrono::{Duration, Utc};
use rescuemesh_ai_gateway::{AiGatewayClient, AiInvocationLog};
use rescuemesh_coordination::CoordinationAgent;
use rescuemesh_database::RescueMeshRepository;
use rescuemesh_domain::{
    AgentJobRecord, AgentRunState, AgentRunSummary, AppError, CoordinationAgentOutput,
    EvidenceAgentOutput, LiveStreamEvent, NormalizedEvidenceRecord, PreparednessAgentOutput,
    ProposalRecord, StartAgentRunPayload, VerificationAgentOutput, VerificationRecordView,
};
use rescuemesh_evidence::{reconcile_observations, EvidenceAgent, ReconciledEvidenceBatch};
use rescuemesh_preparedness::PreparednessAgent;
use rescuemesh_verification::{TaskVerificationInput, VerificationAgent};
use rescuemesh_weather::{
    ConnectorRuntimeConfig, DisasterSourceConnector, GdacsConnector, IngestionTarget,
    NoaaNwsConnector, OpenMeteoConnector, OsmOverpassConnector, SourceCooldownRegistry,
    UsgsWaterConnector,
};
use serde::Serialize;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::broadcast;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize)]
pub struct PipelineRunResult {
    pub run: AgentRunSummary,
    pub evidence: EvidenceAgentOutput,
    pub preparedness: PreparednessAgentOutput,
    pub coordination: CoordinationAgentOutput,
    pub created_proposals: Vec<ProposalRecord>,
}

#[derive(Clone)]
pub struct IngestionService {
    connectors: Vec<Arc<dyn DisasterSourceConnector>>,
}

impl IngestionService {
    pub fn with_default_connectors(http: reqwest::Client, cfg: ConnectorRuntimeConfig) -> Self {
        let cooldowns = SourceCooldownRegistry::default();
        let connectors: Vec<Arc<dyn DisasterSourceConnector>> = vec![
            Arc::new(OpenMeteoConnector::new(
                http.clone(),
                cfg.clone(),
                cooldowns.clone(),
            )),
            Arc::new(GdacsConnector::new(
                http.clone(),
                cfg.clone(),
                cooldowns.clone(),
            )),
            Arc::new(NoaaNwsConnector::new(
                http.clone(),
                cfg.clone(),
                cooldowns.clone(),
            )),
            Arc::new(UsgsWaterConnector::new(
                http.clone(),
                cfg.clone(),
                cooldowns.clone(),
            )),
            Arc::new(OsmOverpassConnector::new(http, cfg, cooldowns)),
        ];
        Self { connectors }
    }

    pub async fn ingest_target(
        &self,
        repo: &dyn RescueMeshRepository,
        target: &IngestionTarget,
    ) -> Result<ReconciledEvidenceBatch, AppError> {
        let mut futs = Vec::with_capacity(self.connectors.len());
        for c in &self.connectors {
            let conn = Arc::clone(c);
            let t = target.clone();
            futs.push(tokio::spawn(async move { conn.fetch(&t).await }));
        }

        let mut raw_records: Vec<NormalizedEvidenceRecord> = Vec::new();
        for join_res in futs {
            if let Ok(outcome) = join_res.await {
                raw_records.extend(outcome.records);
            }
        }

        let batch = reconcile_observations(raw_records);
        repo.upsert_evidence_records(&batch.records).await?;
        Ok(batch)
    }
}

#[derive(Clone)]
pub struct AgentOrchestrator {
    pub gateway: AiGatewayClient,
    pub stream_tx: broadcast::Sender<LiveStreamEvent>,
}

impl AgentOrchestrator {
    pub fn new(gateway: AiGatewayClient) -> Self {
        let (stream_tx, _) = broadcast::channel(256);
        Self { gateway, stream_tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<LiveStreamEvent> {
        self.stream_tx.subscribe()
    }

    fn emit(&self, org_id: &str, topic: &str, payload: serde_json::Value) {
        let _ = self.stream_tx.send(LiveStreamEvent {
            event_id: Uuid::new_v4().to_string(),
            organisation_id: org_id.to_string(),
            topic: topic.to_string(),
            payload,
            emitted_at: Utc::now().to_rfc3339(),
        });
    }

    /// Idempotently queues a durable multi-agent run & database-backed job.
    pub async fn enqueue_workflow(
        &self,
        repo: &dyn RescueMeshRepository,
        org_id: &str,
        payload: &StartAgentRunPayload,
    ) -> Result<(AgentRunSummary, AgentJobRecord, bool), AppError> {
        let idem = payload
            .idempotency_key
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("auto-{}", Uuid::new_v4()));

        let job_payload = serde_json::json!({
            "sector": payload.sector,
            "disaster_event_id": payload.disaster_event_id,
            "latitude": payload.latitude.unwrap_or(17.4065),
            "longitude": payload.longitude.unwrap_or(78.4772),
            "trigger_live_ingestion": payload.trigger_live_ingestion.unwrap_or(false),
        });

        let (run, job, created) = repo
            .enqueue_agent_run_and_job(
                org_id,
                payload.disaster_event_id.as_deref(),
                &idem,
                "four_agent_pipeline",
                &job_payload,
                180,
            )
            .await?;

        if created {
            self.emit(
                org_id,
                "agent.run.queued",
                serde_json::json!({
                    "run_id": run.id,
                    "trace_id": run.trace_id,
                    "sector": payload.sector,
                }),
            );
        }
        Ok((run, job, created))
    }

    pub async fn cancel_workflow(
        &self,
        repo: &dyn RescueMeshRepository,
        org_id: &str,
        run_id: &str,
        actor_id: &str,
    ) -> Result<AgentRunSummary, AppError> {
        let summary = repo.cancel_agent_run(org_id, run_id, actor_id).await?;
        self.emit(
            org_id,
            "agent.run.cancelled",
            serde_json::json!({ "run_id": summary.id }),
        );
        Ok(summary)
    }

    async fn persist_ai_logs(
        &self,
        repo: &dyn RescueMeshRepository,
        run_id: &str,
        logs: &[AiInvocationLog],
    ) {
        for log in logs {
            if let Err(err) = repo
                .record_ai_provider_log(
                    run_id,
                    &log.provider,
                    &log.model_name,
                    log.latency_ms,
                    log.retry_count,
                    log.prompt_tokens,
                    log.completion_tokens,
                    &log.status,
                    log.error_message.as_deref(),
                )
                .await
            {
                tracing::warn!(error = %err, run_id = %run_id, "Failed to persist AI provider log");
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn record_stage_completion(
        &self,
        repo: &dyn RescueMeshRepository,
        run_id: &str,
        agent_name: &str,
        step_order: i32,
        model_label: &str,
        output_summary: &serde_json::Value,
        confidence_pct: f64,
    ) {
        let mut enriched = output_summary.clone();
        if let Some(obj) = enriched.as_object_mut() {
            obj.insert(
                "model_used".to_string(),
                serde_json::Value::String(model_label.to_string()),
            );
        }
        if let Err(err) = repo
            .record_agent_event(
                run_id,
                agent_name,
                step_order,
                "completed",
                &enriched,
                confidence_pct,
            )
            .await
        {
            tracing::warn!(
                error = %err,
                run_id = %run_id,
                agent = agent_name,
                "Failed to persist AGENT_EVENTS record"
            );
        }
    }

    /// Executes the next durable job in Oracle's AGENT_JOBS queue through Evidence -> Preparedness -> Coordination -> Human Gate.
    pub async fn process_next_job(
        &self,
        repo: &dyn RescueMeshRepository,
        worker_id: &str,
        ingestion: Option<&IngestionService>,
    ) -> Result<Option<PipelineRunResult>, AppError> {
        let Some(job) = repo.claim_next_agent_job(worker_id).await? else {
            return Ok(None);
        };

        let t0 = Instant::now();
        let org_id = job.organisation_id.clone();
        let run_id = job.agent_run_id.clone();
        let sector = job
            .payload_json
            .get("sector")
            .and_then(|v| v.as_str())
            .unwrap_or("Sector 7")
            .to_string();
        let disaster_event_id = job
            .payload_json
            .get("disaster_event_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        let lat = job
            .payload_json
            .get("latitude")
            .and_then(|v| v.as_f64())
            .unwrap_or(17.4065);
        let lon = job
            .payload_json
            .get("longitude")
            .and_then(|v| v.as_f64())
            .unwrap_or(78.4772);
        let trigger_live = job
            .payload_json
            .get("trigger_live_ingestion")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if trigger_live {
            if let Some(ing) = ingestion {
                let target = IngestionTarget {
                    organisation_id: org_id.clone(),
                    disaster_event_id: disaster_event_id.clone(),
                    sector: sector.clone(),
                    latitude: lat,
                    longitude: lon,
                    usgs_site_id: None,
                };
                if let Err(err) = ing.ingest_target(repo, &target).await {
                    tracing::warn!(error = %err, "Live ingestion step failed before agent run");
                }
            }
        }

        // Check cancellation before starting stage 1.
        if let Ok((run_curr, _, _)) = repo.get_agent_run_detail(&org_id, &run_id).await {
            if run_curr.status == AgentRunState::Cancelled.as_str() {
                return Ok(None);
            }
        }

        // Stage 1: Evidence Agent
        let _ = repo
            .update_agent_run_state(
                &run_id,
                AgentRunState::RunningEvidence.as_str(),
                "evidence_agent",
                t0.elapsed().as_millis() as i64,
                None,
                false,
            )
            .await;

        let evidence_records = repo
            .list_evidence_records(&org_id, 25)
            .await
            .unwrap_or_default();
        let (evidence_out, ev_logs, ev_model) =
            EvidenceAgent::run(&self.gateway, &sector, evidence_records).await;
        self.persist_ai_logs(repo, &run_id, &ev_logs).await;
        let ev_json = serde_json::to_value(&evidence_out).unwrap_or_default();
        self.record_stage_completion(
            repo,
            &run_id,
            "Evidence Agent",
            1,
            &ev_model,
            &ev_json,
            evidence_out.confidence_pct,
        )
        .await;
        if let Err(e) = repo
            .record_agent_artifact(&run_id, "evidence_summary", &ev_json)
            .await
        {
            tracing::warn!(error = %e, run_id = %run_id, "Failed to persist evidence artifact");
        }
        self.emit(&org_id, "agent.evidence.completed", ev_json);

        // Stage 2: Preparedness Agent
        let _ = repo
            .update_agent_run_state(
                &run_id,
                AgentRunState::RunningPreparedness.as_str(),
                "preparedness_agent",
                t0.elapsed().as_millis() as i64,
                None,
                false,
            )
            .await;
        let shelters = repo.list_shelters(&org_id).await.unwrap_or_default();
        let (prep_out, prep_logs, prep_model) =
            PreparednessAgent::run(&self.gateway, &evidence_out, &shelters).await;
        self.persist_ai_logs(repo, &run_id, &prep_logs).await;
        let prep_json = serde_json::to_value(&prep_out).unwrap_or_default();
        self.record_stage_completion(
            repo,
            &run_id,
            "Preparedness Agent",
            2,
            &prep_model,
            &prep_json,
            evidence_out.confidence_pct,
        )
        .await;
        if let Err(e) = repo
            .record_agent_artifact(&run_id, "preparedness_guidance", &prep_json)
            .await
        {
            tracing::warn!(error = %e, run_id = %run_id, "Failed to persist preparedness artifact");
        }
        self.emit(&org_id, "agent.preparedness.completed", prep_json);

        // Stage 3: Coordination Agent -> Human Approval Checkpoint
        let _ = repo
            .update_agent_run_state(
                &run_id,
                AgentRunState::RunningCoordination.as_str(),
                "coordination_agent",
                t0.elapsed().as_millis() as i64,
                None,
                false,
            )
            .await;

        let assist = repo
            .list_assistance_requests(&org_id)
            .await
            .unwrap_or_default();
        let teams = repo.list_teams(&org_id).await.unwrap_or_default();
        let resources = repo.list_resources(&org_id).await.unwrap_or_default();
        let (coord_out, coord_logs, coord_model) =
            CoordinationAgent::run(&self.gateway, &evidence_out, &assist, &teams, &resources).await;
        self.persist_ai_logs(repo, &run_id, &coord_logs).await;
        let coord_json = serde_json::to_value(&coord_out).unwrap_or_default();
        self.record_stage_completion(
            repo,
            &run_id,
            "Coordination Agent",
            3,
            &coord_model,
            &coord_json,
            evidence_out.confidence_pct,
        )
        .await;

        let mut created_proposals = Vec::new();
        for draft in &coord_out.proposed_tasks {
            let team_id = draft
                .recommended_team_code
                .as_ref()
                .and_then(|code| teams.iter().find(|t| &t.team_code == code))
                .map(|t| t.id.as_str());
            if let Ok(prop) = repo
                .create_proposed_task(
                    &org_id,
                    disaster_event_id.as_deref(),
                    team_id,
                    &draft.title,
                    &draft.description,
                    &draft.priority,
                )
                .await
            {
                created_proposals.push(prop);
            }
        }

        // Enqueue transactional outbox event notifying coordinators about pending human approval.
        let _ = repo
            .enqueue_outbox_event(
                Some(&org_id),
                "coordination.proposal.awaiting_approval",
                &serde_json::json!({
                    "run_id": run_id,
                    "sector": sector,
                    "proposal_ids": created_proposals.iter().map(|p| &p.id).collect::<Vec<_>>(),
                    "requires_human_approval": true,
                }),
            )
            .await;

        let latency = t0.elapsed().as_millis() as i64;
        let _ = repo
            .update_agent_run_state(
                &run_id,
                AgentRunState::AwaitingHumanApproval.as_str(),
                "awaiting_human_approval",
                latency,
                None,
                true,
            )
            .await;
        let _ = repo
            .complete_or_retry_agent_job(&job.id, "awaiting_approval", Utc::now(), None)
            .await;

        let (run_final, _, _) = repo.get_agent_run_detail(&org_id, &run_id).await?;
        self.emit(
            &org_id,
            "agent.run.awaiting_approval",
            serde_json::json!({
                "run_id": run_final.id,
                "proposal_count": created_proposals.len(),
            }),
        );

        Ok(Some(PipelineRunResult {
            run: run_final,
            evidence: evidence_out,
            preparedness: prep_out,
            coordination: coord_out,
            created_proposals,
        }))
    }

    /// Stage 4: Verification Agent checks human approval + evidence criteria before recording Verified/Unresolved/Failed.
    pub async fn verify_task_completion(
        &self,
        repo: &dyn RescueMeshRepository,
        org_id: &str,
        task_id: &str,
        completion_notes: &str,
        supplied_evidence_ids: Vec<String>,
    ) -> Result<(VerificationAgentOutput, VerificationRecordView), AppError> {
        let approval_recorded = repo.has_task_approval(org_id, task_id).await?;
        let recent_evidence = repo
            .list_evidence_records(org_id, 15)
            .await
            .unwrap_or_default();
        let batch = reconcile_observations(recent_evidence);
        let ev_summary = EvidenceAgentOutput {
            sector: "Lower Basin".to_string(),
            severity: batch.highest_severity.clone(),
            confidence_pct: batch.confidence_pct,
            source_ids: batch.records.iter().map(|r| r.id.clone()).collect(),
            conflicting_sources: batch.conflicting_sources,
            stale_sources: batch.stale_sources,
            unavailable_sources: batch.unavailable_sources,
            freshness_ok: batch.freshness_ok,
            decision_summary: "Verification evidence context".to_string(),
        };

        let teams = repo.list_teams(org_id).await.unwrap_or_default();
        let has_conflicts =
            teams.iter().all(|t| t.readiness_status != "ready") && !teams.is_empty();

        let (verif_out, _logs, _model) = VerificationAgent::run(
            &self.gateway,
            &ev_summary,
            &TaskVerificationInput {
                task_id: task_id.to_string(),
                human_approval_recorded: approval_recorded,
                completion_notes: completion_notes.to_string(),
                supplied_evidence_ids,
                has_resource_conflicts: has_conflicts,
            },
        )
        .await;

        let rec = repo
            .record_verification(
                org_id,
                Some(task_id),
                "Verification Agent",
                verif_out.outcome,
                verif_out.confidence_pct,
                &verif_out.decision_summary,
                &verif_out.follow_up_recommendations,
            )
            .await?;

        let _ = repo
            .enqueue_outbox_event(
                Some(org_id),
                "verification.recorded",
                &serde_json::json!({
                    "task_id": task_id,
                    "outcome": verif_out.outcome.as_str(),
                    "passed": verif_out.passed,
                }),
            )
            .await;

        self.emit(
            org_id,
            "verification.recorded",
            serde_json::to_value(&rec).unwrap_or_default(),
        );
        Ok((verif_out, rec))
    }

    pub async fn handle_job_failure_retry(
        &self,
        repo: &dyn RescueMeshRepository,
        job: &AgentJobRecord,
        reason: &str,
    ) -> Result<(), AppError> {
        if job.attempts >= job.max_attempts {
            repo.complete_or_retry_agent_job(&job.id, "dead_letter", Utc::now(), Some(reason))
                .await?;
            repo.update_agent_run_state(
                &job.agent_run_id,
                AgentRunState::DeadLettered.as_str(),
                "dead_letter",
                0,
                Some(reason),
                true,
            )
            .await?;
        } else {
            let backoff = Duration::seconds(15 * i64::from(job.attempts.max(1)));
            repo.complete_or_retry_agent_job(&job.id, "queued", Utc::now() + backoff, None)
                .await?;
        }
        Ok(())
    }

    /// Drains pending OUTBOX_EVENTS into user-facing NOTIFICATIONS and SSE broadcasts.
    pub async fn drain_outbox(&self, repo: &dyn RescueMeshRepository) -> Result<usize, AppError> {
        let events = repo.claim_and_dispatch_outbox().await?;
        let count = events.len();
        for ev in events {
            if let Some(ref org_id) = ev.organisation_id {
                let sev = ev
                    .payload_json
                    .get("severity")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Advisory");
                let summary = format!("[{}] {}", ev.event_topic, ev.payload_json);
                let _ = repo
                    .create_notification(org_id, None, "push", sev, &summary)
                    .await;
                self.emit(org_id, &ev.event_topic, ev.payload_json);
            }
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rescuemesh_ai_gateway::AiGatewayConfig;
    use rescuemesh_database::test_repo::InMemoryTestRepository;
    use rescuemesh_domain::{
        EvidenceQualityState, EvidenceVerificationStatus, PublicUser, UserRole, VerificationOutcome,
    };

    #[tokio::test]
    async fn persistent_orchestration_pipeline_idempotency_approval_and_verification() {
        let repo = InMemoryTestRepository::default();
        let gw = AiGatewayClient::new(AiGatewayConfig::default(), reqwest::Client::new());
        let orch = AgentOrchestrator::new(gw);
        let org = "org-lower-basin";

        // Seed validated evidence
        repo.upsert_evidence_records(&[NormalizedEvidenceRecord {
            id: "ev-test-1".to_string(),
            organisation_id: org.to_string(),
            disaster_event_id: Some("evt-inc-0841".to_string()),
            source_id: "src-open-meteo".to_string(),
            source_code: "OPEN_METEO".to_string(),
            source_url: "https://api.open-meteo.com/v1/forecast".to_string(),
            observed_at: Utc::now().to_rfc3339(),
            ingested_at: Utc::now().to_rfc3339(),
            geographic_scope: "Sector 7".to_string(),
            measurement_units: "mm/hr".to_string(),
            quality_state: EvidenceQualityState::Valid,
            verification_status: EvidenceVerificationStatus::Verified,
            content_checksum: "abc123".to_string(),
            confidence_pct: 91.0,
            summary: "Heavy rain 38 mm/hr in Sector 7".to_string(),
            normalized_payload_json: serde_json::json!({ "severity": "Critical" }),
            freshness_seconds: 5,
        }])
        .await
        .unwrap();

        let payload = StartAgentRunPayload {
            disaster_event_id: Some("evt-inc-0841".to_string()),
            sector: "Sector 7".to_string(),
            latitude: Some(17.4065),
            longitude: Some(78.4772),
            idempotency_key: Some("idem-key-1".to_string()),
            trigger_live_ingestion: Some(false),
        };

        let (run1, _, created1) = orch.enqueue_workflow(&repo, org, &payload).await.unwrap();
        let (run2, _, created2) = orch.enqueue_workflow(&repo, org, &payload).await.unwrap();
        assert!(created1);
        assert!(!created2);
        assert_eq!(run1.id, run2.id);

        let res = orch
            .process_next_job(&repo, "worker-1", None)
            .await
            .unwrap()
            .expect("queued job must execute");
        assert_eq!(res.run.status, "awaiting_human_approval");
        assert!(!res.preparedness.is_official_evacuation_order);
        assert!(res.coordination.requires_human_approval);
        assert!(!res.created_proposals.is_empty());

        let task_id = res.created_proposals[0].id.clone();

        // Verification BEFORE human approval must FAIL.
        let (verif_fail, _) = orch
            .verify_task_completion(
                &repo,
                org,
                &task_id,
                "Checked field unit",
                vec!["ev-test-1".to_string()],
            )
            .await
            .unwrap();
        assert_eq!(verif_fail.outcome, VerificationOutcome::Failed);

        // Coordinator approves proposal -> verification with detailed completion notes now passes!
        let coordinator = PublicUser {
            id: "coord-1".to_string(),
            email: "coord@example.org".to_string(),
            full_name: "Coordinator".to_string(),
            role: UserRole::Coordinator,
            email_verified: true,
            mfa_enabled: false,
            organisation_id: Some(org.to_string()),
        };
        repo.decide_proposal(org, task_id.clone(), &coordinator, "approved")
            .await
            .unwrap();

        let (verif_ok, _) = orch
            .verify_task_completion(
                &repo,
                org,
                &task_id,
                "Levee sandbagging deployed and verified at Sector 7 bridge",
                vec!["ev-test-1".to_string()],
            )
            .await
            .unwrap();
        assert_eq!(verif_ok.outcome, VerificationOutcome::Verified);
        assert!(verif_ok.passed);

        // Drain transactional outbox -> notifications created
        let drained = orch.drain_outbox(&repo).await.unwrap();
        assert!(drained >= 2);
        let notifs = repo.list_notifications(org, None).await.unwrap();
        assert!(!notifs.is_empty());
    }

    #[tokio::test]
    async fn supports_workflow_cancellation_and_dead_letter() {
        let repo = InMemoryTestRepository::default();
        let gw = AiGatewayClient::new(AiGatewayConfig::default(), reqwest::Client::new());
        let orch = AgentOrchestrator::new(gw);
        let org = "org-lower-basin";

        let payload = StartAgentRunPayload {
            disaster_event_id: None,
            sector: "Sector 4".to_string(),
            latitude: None,
            longitude: None,
            idempotency_key: Some("idem-cancel".to_string()),
            trigger_live_ingestion: Some(false),
        };
        let (run, _, _) = orch.enqueue_workflow(&repo, org, &payload).await.unwrap();
        let cancelled = orch
            .cancel_workflow(&repo, org, &run.id, "coord-1")
            .await
            .unwrap();
        assert_eq!(cancelled.status, "cancelled");
        assert!(orch
            .process_next_job(&repo, "w1", None)
            .await
            .unwrap()
            .is_none());

        // Test bounded retry -> dead_letter
        let p2 = StartAgentRunPayload {
            idempotency_key: Some("idem-dl".to_string()),
            ..payload
        };
        let (run_dl, mut job_dl, _) = orch.enqueue_workflow(&repo, org, &p2).await.unwrap();
        job_dl.attempts = 3;
        orch.handle_job_failure_retry(&repo, &job_dl, "upstream timeout")
            .await
            .unwrap();
        let (detail, _, _) = repo.get_agent_run_detail(org, &run_dl.id).await.unwrap();
        assert_eq!(detail.status, "dead_lettered");
    }
}
