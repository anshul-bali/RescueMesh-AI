use crate::oracle_repo::{fmt_ts, map_oracle_error, OracleRepository};
use chrono::{DateTime, Duration, Utc};
use rescuemesh_domain::{
    AdminUpdateUserPayload, AgentEventRecord, AgentJobRecord, AgentRunSummary, AiProviderLogRecord,
    AppError, AssistanceRequestSummary, AuthEventRecord, CreateAlertPayload,
    CreateDisasterEventPayload, CreateResourcePayload, CreateResponseTeamPayload,
    CreateRiskZonePayload, CreateShelterPayload, DisasterEventDetail, EmergencyAlertRecord,
    EmergencyResourceRecord, EvidenceQualityState, EvidenceVerificationStatus,
    IngestionProviderStatus, IotSensorIngestPayload, NormalizedEvidenceRecord, NotificationRecord,
    OrganisationMemberView, OutboxEventRecord, PreparednessChecklistItem, PreparednessPlanRecord,
    ProposalRecord, PublicUser, ResponseTeamRecord, RiskZoneRecord, SensorReadingRecord,
    ShelterRecord, UpdateShelterPayload, UpsertPreparednessPlanPayload, UserRole,
    VerificationOutcome, VerificationRecordView, WeatherObservationRecord,
};
use uuid::Uuid;

impl OracleRepository {
    pub(crate) async fn ops_list_evidence_sources(
        &self,
        org_id: &str,
    ) -> Result<Vec<IngestionProviderStatus>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT source_code, NVL(source_url, ''), license_type, provider_status,
                            CASE WHEN last_synced_at IS NOT NULL THEN TO_CHAR(last_synced_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') ELSE NULL END,
                            CASE WHEN last_synced_at IS NOT NULL THEN ROUND((CAST(SYS_EXTRACT_UTC(SYSTIMESTAMP) AS DATE) - CAST(last_synced_at AT TIME ZONE 'UTC' AS DATE)) * 86400) ELSE NULL END,
                            last_error
                     FROM EVIDENCE_SOURCES
                     WHERE organisation_id = :1
                     ORDER BY source_code",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;

            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(IngestionProviderStatus {
                    source_code: row.get(0).map_err(map_oracle_error)?,
                    source_url: row.get(1).map_err(map_oracle_error)?,
                    license_type: row.get(2).map_err(map_oracle_error)?,
                    status: row.get(3).map_err(map_oracle_error)?,
                    last_synced_at: row.get(4).map_err(map_oracle_error)?,
                    freshness_seconds: row.get(5).map_err(map_oracle_error)?,
                    last_error: row.get(6).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_upsert_evidence_records(
        &self,
        records: &[NormalizedEvidenceRecord],
    ) -> Result<(), AppError> {
        if records.is_empty() {
            return Ok(());
        }
        let cloned = records.to_vec();
        self.run_blocking(move |conn| {
            for rec in &cloned {
                let evt_id: Option<String> = if rec.organisation_id.starts_with("demo-") {
                    rec.disaster_event_id.clone()
                } else {
                    Some(
                        rec.disaster_event_id
                            .clone()
                            .unwrap_or_else(|| "evt-inc-0841".to_string()),
                    )
                };
                if rec.organisation_id.starts_with("demo-") {
                    let src_url = rec.source_url.clone();
                    conn.execute(
                        "MERGE INTO EVIDENCE_SOURCES dst
                         USING (SELECT :1 AS id, :2 AS organisation_id, :3 AS source_code, 'synthetic_demo' AS source_type, :4 AS source_url FROM DUAL) src
                         ON (dst.organisation_id = src.organisation_id AND dst.source_code = src.source_code)
                         WHEN NOT MATCHED THEN
                            INSERT (id, organisation_id, source_code, source_type, source_url, license_type, provider_status)
                            VALUES (src.id, src.organisation_id, src.source_code, src.source_type, src.source_url, 'synthetic_demo', 'active')",
                        &[&rec.source_id, &rec.organisation_id, &rec.source_code, &src_url],
                    )
                    .map_err(map_oracle_error)?;
                }
                let payload_str = rec.normalized_payload_json.to_string();
                let quality = rec.quality_state.as_str().to_string();
                let verif = rec.verification_status.as_str().to_string();
                let scope_safe = if rec.geographic_scope.trim().is_empty() {
                    "Unspecified".to_string()
                } else {
                    rec.geographic_scope.clone()
                };
                let unit_safe = if rec.measurement_units.trim().is_empty() {
                    "none".to_string()
                } else {
                    rec.measurement_units.clone()
                };
                let summary_safe = if rec.summary.trim().is_empty() {
                    "Observation recorded".to_string()
                } else {
                    rec.summary.clone()
                };

                conn.execute(
                    "INSERT INTO EVIDENCE_RECORDS (
                        id, organisation_id, disaster_event_id, source_id, summary, confidence_pct,
                        observed_at, source_url, geographic_scope, measurement_units, quality_state,
                        verification_status, content_checksum, normalized_payload_json
                     ) VALUES (
                        :1, :2, :3, :4, :5, :6,
                        TO_TIMESTAMP_TZ(:7, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM'),
                        :8, :9, :10, :11, :12, :13, :14
                     )",
                    &[
                        &rec.id,
                        &rec.organisation_id,
                        &evt_id,
                        &rec.source_id,
                        &summary_safe,
                        &rec.confidence_pct,
                        &norm_ts_iso(&rec.observed_at),
                        &rec.source_url,
                        &scope_safe,
                        &unit_safe,
                        &quality,
                        &verif,
                        &rec.content_checksum,
                        &payload_str,
                    ],
                )
                .map_err(map_oracle_error)?;

                let status_val = if rec.quality_state == EvidenceQualityState::UnavailableUpstream {
                    "degraded"
                } else {
                    "active"
                };
                let err_val = if rec.quality_state == EvidenceQualityState::UnavailableUpstream {
                    Some(rec.summary.clone())
                } else {
                    None
                };
                conn.execute(
                    "UPDATE EVIDENCE_SOURCES
                     SET last_synced_at = SYSTIMESTAMP, provider_status = :1, last_error = :2
                     WHERE id = :3",
                    &[&status_val, &err_val, &rec.source_id],
                )
                .map_err(map_oracle_error)?;
            }
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    pub(crate) async fn ops_list_evidence_records(
        &self,
        org_id: &str,
        limit: usize,
    ) -> Result<Vec<NormalizedEvidenceRecord>, AppError> {
        let org_id = org_id.to_string();
        let cap = limit.clamp(1, 200) as i32;
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT er.id, er.organisation_id, er.disaster_event_id, er.source_id,
                            NVL(es.source_code, er.source_id), NVL(er.source_url, ''),
                            TO_CHAR(er.observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            TO_CHAR(er.ingested_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            er.geographic_scope, er.measurement_units, er.quality_state,
                            er.verification_status, NVL(er.content_checksum, ''),
                            er.confidence_pct, er.summary, NVL(er.normalized_payload_json, '{}'),
                            GREATEST(0, ROUND((CAST(er.ingested_at AT TIME ZONE 'UTC' AS DATE) - CAST(er.observed_at AT TIME ZONE 'UTC' AS DATE)) * 86400))
                     FROM EVIDENCE_RECORDS er
                     LEFT JOIN EVIDENCE_SOURCES es ON es.id = er.source_id
                     WHERE er.organisation_id = :1
                     ORDER BY er.ingested_at DESC
                     FETCH FIRST :2 ROWS ONLY",
                    &[&org_id, &cap],
                )
                .map_err(map_oracle_error)?;

            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                let q_raw: String = row.get(10).map_err(map_oracle_error)?;
                let v_raw: String = row.get(11).map_err(map_oracle_error)?;
                let payload_raw: String = row.get(15).map_err(map_oracle_error)?;
                out.push(NormalizedEvidenceRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    disaster_event_id: row.get(2).map_err(map_oracle_error)?,
                    source_id: row.get(3).map_err(map_oracle_error)?,
                    source_code: row.get(4).map_err(map_oracle_error)?,
                    source_url: row.get(5).map_err(map_oracle_error)?,
                    observed_at: row.get(6).map_err(map_oracle_error)?,
                    ingested_at: row.get(7).map_err(map_oracle_error)?,
                    geographic_scope: row.get(8).map_err(map_oracle_error)?,
                    measurement_units: row.get(9).map_err(map_oracle_error)?,
                    quality_state: EvidenceQualityState::from_db(&q_raw),
                    verification_status: EvidenceVerificationStatus::from_db(&v_raw),
                    content_checksum: row.get(12).map_err(map_oracle_error)?,
                    confidence_pct: row.get(13).map_err(map_oracle_error)?,
                    summary: row.get(14).map_err(map_oracle_error)?,
                    normalized_payload_json: serde_json::from_str(&payload_raw)
                        .unwrap_or_else(|_| serde_json::json!({})),
                    freshness_seconds: row.get(16).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_insert_sensor_reading(
        &self,
        org_id: &str,
        payload: &IotSensorIngestPayload,
    ) -> Result<SensorReadingRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id_s = org_id.to_string();
        let evt_id = payload.disaster_event_id.clone();
        let code = payload.sensor_code.clone();
        let metric = payload.metric_name.clone();
        let value = payload.metric_value;
        let unit = payload.unit.clone();
        let ts = norm_ts_iso(&payload.observed_at_utc);

        let (id_db, org_db, evt_db, code_db, metric_db, unit_db, ts_db) = (
            id.clone(),
            org_id_s.clone(),
            evt_id.clone(),
            code.clone(),
            metric.clone(),
            unit.clone(),
            ts.clone(),
        );
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO SENSOR_READINGS (id, organisation_id, disaster_event_id, sensor_code, metric_name, metric_value, unit, recorded_at)
                 VALUES (:1, :2, :3, :4, :5, :6, :7, TO_TIMESTAMP_TZ(:8, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM'))",
                &[&id_db, &org_db, &evt_db, &code_db, &metric_db, &value, &unit_db, &ts_db],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;

        Ok(SensorReadingRecord {
            id,
            organisation_id: org_id_s,
            disaster_event_id: evt_id,
            sensor_code: code,
            metric_name: metric,
            metric_value: value,
            unit,
            recorded_at: ts,
        })
    }

    pub(crate) async fn ops_list_weather_observations(
        &self,
        org_id: &str,
        limit: usize,
    ) -> Result<Vec<WeatherObservationRecord>, AppError> {
        let org_id = org_id.to_string();
        let cap = limit.clamp(1, 200) as i32;
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, station_code, sector, rainfall_mm_hr, temperature_c, wind_kmh, wind_direction,
                            TO_CHAR(observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM WEATHER_OBSERVATIONS WHERE organisation_id = :1
                     ORDER BY observed_at DESC FETCH FIRST :2 ROWS ONLY",
                    &[&org_id, &cap],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(WeatherObservationRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    station_code: row.get(2).map_err(map_oracle_error)?,
                    sector: row.get(3).map_err(map_oracle_error)?,
                    rainfall_mm_hr: row.get(4).map_err(map_oracle_error)?,
                    temperature_c: row.get(5).map_err(map_oracle_error)?,
                    wind_kmh: row.get(6).map_err(map_oracle_error)?,
                    wind_direction: row.get(7).map_err(map_oracle_error)?,
                    observed_at: row.get(8).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_enqueue_agent_run_and_job(
        &self,
        org_id: &str,
        disaster_event_id: Option<&str>,
        idempotency_key: &str,
        job_type: &str,
        payload_json: &serde_json::Value,
        timeout_secs: i64,
    ) -> Result<(AgentRunSummary, AgentJobRecord, bool), AppError> {
        let org_id = org_id.to_string();
        let evt = disaster_event_id.map(ToString::to_string);
        let idem = idempotency_key.to_string();
        let job_type = job_type.to_string();
        let payload_str = payload_json.to_string();
        let now = Utc::now();
        let next_run = fmt_ts(now);
        let timeout_at = fmt_ts(now + Duration::seconds(timeout_secs.max(30)));
        let run_id = Uuid::new_v4().to_string();
        let trace_id = format!("tr-{}", &Uuid::new_v4().to_string()[..12]);
        let job_id = Uuid::new_v4().to_string();

        self.run_blocking(move |conn| {
            let mut existing = conn
                .query(
                    "SELECT r.id, r.organisation_id, r.disaster_event_id, r.trace_id, r.idempotency_key, r.status,
                            r.current_stage, r.total_latency_ms, r.error_summary,
                            TO_CHAR(r.started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            CASE WHEN r.completed_at IS NOT NULL THEN TO_CHAR(r.completed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') ELSE NULL END,
                            j.id, j.job_type, j.payload_json, j.status, j.attempts, j.max_attempts,
                            TO_CHAR(j.next_run_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            CASE WHEN j.timeout_at IS NOT NULL THEN TO_CHAR(j.timeout_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') ELSE NULL END,
                            j.dead_letter_reason
                     FROM AGENT_RUNS r
                     JOIN AGENT_JOBS j ON j.agent_run_id = r.id
                     WHERE r.organisation_id = :1 AND r.idempotency_key = :2",
                    &[&org_id, &idem],
                )
                .map_err(map_oracle_error)?;

            if let Some(Ok(row)) = existing.next() {
                let run = AgentRunSummary {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    disaster_event_id: row.get(2).map_err(map_oracle_error)?,
                    trace_id: row.get(3).map_err(map_oracle_error)?,
                    idempotency_key: row.get(4).map_err(map_oracle_error)?,
                    status: row.get(5).map_err(map_oracle_error)?,
                    current_stage: row.get(6).map_err(map_oracle_error)?,
                    total_latency_ms: row.get(7).map_err(map_oracle_error)?,
                    error_summary: row.get(8).map_err(map_oracle_error)?,
                    started_at: row.get(9).map_err(map_oracle_error)?,
                    completed_at: row.get(10).map_err(map_oracle_error)?,
                };
                let p_raw: String = row.get(13).map_err(map_oracle_error)?;
                let job = AgentJobRecord {
                    id: row.get(11).map_err(map_oracle_error)?,
                    organisation_id: org_id.clone(),
                    agent_run_id: run.id.clone(),
                    job_type: row.get(12).map_err(map_oracle_error)?,
                    idempotency_key: idem.clone(),
                    payload_json: serde_json::from_str(&p_raw).unwrap_or_else(|_| serde_json::json!({})),
                    status: row.get(14).map_err(map_oracle_error)?,
                    attempts: row.get(15).map_err(map_oracle_error)?,
                    max_attempts: row.get(16).map_err(map_oracle_error)?,
                    next_run_at: row.get(17).map_err(map_oracle_error)?,
                    timeout_at: row.get(18).map_err(map_oracle_error)?,
                    dead_letter_reason: row.get(19).map_err(map_oracle_error)?,
                };
                return Ok((run, job, false));
            }
            drop(existing);

            conn.execute(
                "INSERT INTO AGENT_RUNS (id, organisation_id, disaster_event_id, trace_id, idempotency_key, status, current_stage, total_latency_ms)
                 VALUES (:1, :2, :3, :4, :5, 'queued', 'queued', 0)",
                &[&run_id, &org_id, &evt, &trace_id, &idem],
            )
            .map_err(map_oracle_error)?;

            conn.execute(
                "INSERT INTO AGENT_JOBS (id, organisation_id, agent_run_id, job_type, idempotency_key, payload_json, status, attempts, max_attempts, next_run_at, timeout_at)
                 VALUES (:1, :2, :3, :4, :5, :6, 'queued', 0, 3, TO_TIMESTAMP_TZ(:7, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM'), TO_TIMESTAMP_TZ(:8, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM'))",
                &[&job_id, &org_id, &run_id, &job_type, &idem, &payload_str, &next_run, &timeout_at],
            )
            .map_err(map_oracle_error)?;

            conn.commit().map_err(map_oracle_error)?;

            let run = AgentRunSummary {
                id: run_id.clone(),
                organisation_id: org_id.clone(),
                disaster_event_id: evt.clone(),
                trace_id: trace_id.clone(),
                idempotency_key: Some(idem.clone()),
                status: "queued".to_string(),
                current_stage: "queued".to_string(),
                total_latency_ms: 0,
                error_summary: None,
                started_at: next_run.clone(),
                completed_at: None,
            };
            let job = AgentJobRecord {
                id: job_id.clone(),
                organisation_id: org_id.clone(),
                agent_run_id: run_id.clone(),
                job_type: job_type.clone(),
                idempotency_key: idem.clone(),
                payload_json: serde_json::from_str(&payload_str).unwrap_or_else(|_| serde_json::json!({})),
                status: "queued".to_string(),
                attempts: 0,
                max_attempts: 3,
                next_run_at: next_run.clone(),
                timeout_at: Some(timeout_at.clone()),
                dead_letter_reason: None,
            };
            Ok((run, job, true))
        })
        .await
    }

    pub(crate) async fn ops_claim_next_agent_job(
        &self,
        worker_id: &str,
    ) -> Result<Option<AgentJobRecord>, AppError> {
        let worker_id = worker_id.to_string();
        self.run_blocking(move |conn| {
            // Sweep expired jobs that exceeded timeout or max_attempts -> dead_letter
            conn.execute(
                "UPDATE AGENT_JOBS
                 SET status = 'dead_letter', dead_letter_reason = 'Exceeded max retries or timeout window', updated_at = SYSTIMESTAMP
                 WHERE status IN ('queued', 'running')
                   AND ((timeout_at IS NOT NULL AND timeout_at < SYSTIMESTAMP) OR attempts >= max_attempts)",
                &[],
            )
            .map_err(map_oracle_error)?;

            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, agent_run_id, job_type, idempotency_key, payload_json, attempts, max_attempts,
                            TO_CHAR(next_run_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            CASE WHEN timeout_at IS NOT NULL THEN TO_CHAR(timeout_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') ELSE NULL END
                     FROM AGENT_JOBS
                     WHERE status = 'queued' AND next_run_at <= SYSTIMESTAMP
                     ORDER BY next_run_at ASC
                     FETCH FIRST 1 ROWS ONLY",
                    &[],
                )
                .map_err(map_oracle_error)?;

            let Some(Ok(row)) = rows.next() else {
                conn.commit().map_err(map_oracle_error)?;
                return Ok(None);
            };
            let job_id: String = row.get(0).map_err(map_oracle_error)?;
            let org_id: String = row.get(1).map_err(map_oracle_error)?;
            let run_id: String = row.get(2).map_err(map_oracle_error)?;
            let job_type: String = row.get(3).map_err(map_oracle_error)?;
            let idem: String = row.get(4).map_err(map_oracle_error)?;
            let p_raw: String = row.get(5).map_err(map_oracle_error)?;
            let attempts: i32 = row.get(6).map_err(map_oracle_error)?;
            let max_attempts: i32 = row.get(7).map_err(map_oracle_error)?;
            let next_run_at: String = row.get(8).map_err(map_oracle_error)?;
            let timeout_at: Option<String> = row.get(9).map_err(map_oracle_error)?;
            drop(rows);

            let upd = conn
                .execute(
                    "UPDATE AGENT_JOBS SET status = 'running', attempts = attempts + 1, locked_by = :1, locked_at = SYSTIMESTAMP, updated_at = SYSTIMESTAMP
                     WHERE id = :2 AND status = 'queued'",
                    &[&worker_id, &job_id],
                )
                .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            if upd.row_count().unwrap_or(0) == 0 {
                return Ok(None);
            }

            Ok(Some(AgentJobRecord {
                id: job_id,
                organisation_id: org_id,
                agent_run_id: run_id,
                job_type,
                idempotency_key: idem,
                payload_json: serde_json::from_str(&p_raw).unwrap_or_else(|_| serde_json::json!({})),
                status: "running".to_string(),
                attempts: attempts + 1,
                max_attempts,
                next_run_at,
                timeout_at,
                dead_letter_reason: None,
            }))
        })
        .await
    }

    pub(crate) async fn ops_update_agent_run_state(
        &self,
        run_id: &str,
        status: &str,
        current_stage: &str,
        latency_ms: i64,
        error_summary: Option<&str>,
        completed: bool,
    ) -> Result<(), AppError> {
        let run_id = run_id.to_string();
        let status = status.to_string();
        let stage = current_stage.to_string();
        let err = error_summary.map(ToString::to_string);
        self.run_blocking(move |conn| {
            let sql = if completed {
                "UPDATE AGENT_RUNS SET status = :1, current_stage = :2, total_latency_ms = :3, error_summary = :4, completed_at = SYSTIMESTAMP WHERE id = :5 AND status <> 'cancelled'"
            } else {
                "UPDATE AGENT_RUNS SET status = :1, current_stage = :2, total_latency_ms = :3, error_summary = :4 WHERE id = :5 AND status <> 'cancelled'"
            };
            conn.execute(sql, &[&status, &stage, &latency_ms, &err, &run_id])
                .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    pub(crate) async fn ops_complete_or_retry_agent_job(
        &self,
        job_id: &str,
        new_status: &str,
        next_run_at: DateTime<Utc>,
        dead_letter_reason: Option<&str>,
    ) -> Result<(), AppError> {
        let job_id = job_id.to_string();
        let status = new_status.to_string();
        let ts = fmt_ts(next_run_at);
        let reason = dead_letter_reason.map(ToString::to_string);
        self.run_blocking(move |conn| {
            conn.execute(
                "UPDATE AGENT_JOBS SET status = :1, next_run_at = TO_TIMESTAMP_TZ(:2, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM'), dead_letter_reason = :3, updated_at = SYSTIMESTAMP WHERE id = :4",
                &[&status, &ts, &reason, &job_id],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    pub(crate) async fn ops_cancel_agent_run(
        &self,
        org_id: &str,
        run_id: &str,
        cancelled_by: &str,
    ) -> Result<AgentRunSummary, AppError> {
        let org_id = org_id.to_string();
        let run_id = run_id.to_string();
        let by = cancelled_by.to_string();
        self.run_blocking(move |conn| {
            let upd = conn
                .execute(
                    "UPDATE AGENT_RUNS SET status = 'cancelled', current_stage = 'cancelled', cancelled_by = :1, cancelled_at = SYSTIMESTAMP, completed_at = SYSTIMESTAMP
                     WHERE id = :2 AND organisation_id = :3",
                    &[&by, &run_id, &org_id],
                )
                .map_err(map_oracle_error)?;
            if upd.row_count().unwrap_or(0) == 0 {
                return Err(AppError::NotFound(format!("Agent run {run_id} not found")));
            }
            conn.execute(
                "UPDATE AGENT_JOBS SET status = 'cancelled', updated_at = SYSTIMESTAMP WHERE agent_run_id = :1",
                &[&run_id],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;

            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, disaster_event_id, trace_id, idempotency_key, status, current_stage, total_latency_ms, error_summary,
                            TO_CHAR(started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            TO_CHAR(completed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM AGENT_RUNS WHERE id = :1",
                    &[&run_id],
                )
                .map_err(map_oracle_error)?;
            match rows.next() {
                Some(Ok(row)) => Ok(AgentRunSummary {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    disaster_event_id: row.get(2).map_err(map_oracle_error)?,
                    trace_id: row.get(3).map_err(map_oracle_error)?,
                    idempotency_key: row.get(4).map_err(map_oracle_error)?,
                    status: row.get(5).map_err(map_oracle_error)?,
                    current_stage: row.get(6).map_err(map_oracle_error)?,
                    total_latency_ms: row.get(7).map_err(map_oracle_error)?,
                    error_summary: row.get(8).map_err(map_oracle_error)?,
                    started_at: row.get(9).map_err(map_oracle_error)?,
                    completed_at: row.get(10).map_err(map_oracle_error)?,
                }),
                _ => Err(AppError::NotFound(format!("Agent run {run_id} not found"))),
            }
        })
        .await
    }

    pub(crate) async fn ops_record_agent_event(
        &self,
        run_id: &str,
        agent_name: &str,
        step_order: i32,
        status: &str,
        output_summary: &serde_json::Value,
        confidence_pct: f64,
    ) -> Result<(), AppError> {
        let id = Uuid::new_v4().to_string();
        let run_id = run_id.to_string();
        let name = agent_name.to_string();
        let status = status.to_string();
        let summary_str = output_summary.to_string();
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO AGENT_EVENTS (id, agent_run_id, agent_name, step_order, status, output_summary, confidence_pct)
                 VALUES (:1, :2, :3, :4, :5, :6, :7)",
                &[&id, &run_id, &name, &step_order, &status, &summary_str, &confidence_pct],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn ops_record_ai_provider_log(
        &self,
        run_id: &str,
        provider: &str,
        model_name: &str,
        latency_ms: i64,
        retry_count: i32,
        prompt_tokens: i32,
        completion_tokens: i32,
        status: &str,
        error_message: Option<&str>,
    ) -> Result<(), AppError> {
        let id = Uuid::new_v4().to_string();
        let run_id = run_id.to_string();
        let provider = provider.to_string();
        let model = model_name.to_string();
        let status = status.to_string();
        let err = error_message.map(ToString::to_string);
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO AI_PROVIDER_LOGS (id, agent_run_id, provider, model_name, latency_ms, retry_count, prompt_tokens, completion_tokens, status, error_message)
                 VALUES (:1, :2, :3, :4, :5, :6, :7, :8, :9, :10)",
                &[&id, &run_id, &provider, &model, &latency_ms, &retry_count, &prompt_tokens, &completion_tokens, &status, &err],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    pub(crate) async fn ops_record_agent_artifact(
        &self,
        run_id: &str,
        artifact_type: &str,
        payload_json: &serde_json::Value,
    ) -> Result<(), AppError> {
        let id = Uuid::new_v4().to_string();
        let run_id = run_id.to_string();
        let atype = artifact_type.to_string();
        let payload = payload_json.to_string();
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO AGENT_ARTIFACTS (id, agent_run_id, artifact_type, payload_json) VALUES (:1, :2, :3, :4)",
                &[&id, &run_id, &atype, &payload],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    pub(crate) async fn ops_list_agent_runs(
        &self,
        org_id: &str,
    ) -> Result<Vec<AgentRunSummary>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, disaster_event_id, trace_id, idempotency_key, status, current_stage, total_latency_ms, error_summary,
                            TO_CHAR(started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            CASE WHEN completed_at IS NOT NULL THEN TO_CHAR(completed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') ELSE NULL END
                     FROM AGENT_RUNS WHERE organisation_id = :1 ORDER BY started_at DESC FETCH FIRST 50 ROWS ONLY",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(AgentRunSummary {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    disaster_event_id: row.get(2).map_err(map_oracle_error)?,
                    trace_id: row.get(3).map_err(map_oracle_error)?,
                    idempotency_key: row.get(4).map_err(map_oracle_error)?,
                    status: row.get(5).map_err(map_oracle_error)?,
                    current_stage: row.get(6).map_err(map_oracle_error)?,
                    total_latency_ms: row.get(7).map_err(map_oracle_error)?,
                    error_summary: row.get(8).map_err(map_oracle_error)?,
                    started_at: row.get(9).map_err(map_oracle_error)?,
                    completed_at: row.get(10).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_get_agent_run_detail(
        &self,
        org_id: &str,
        run_id: &str,
    ) -> Result<
        (
            AgentRunSummary,
            Vec<AgentEventRecord>,
            Vec<AiProviderLogRecord>,
        ),
        AppError,
    > {
        let org_id = org_id.to_string();
        let run_id = run_id.to_string();
        self.run_blocking(move |conn| {
            let mut r_rows = conn
                .query(
                    "SELECT id, organisation_id, disaster_event_id, trace_id, idempotency_key, status, current_stage, total_latency_ms, error_summary,
                            TO_CHAR(started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            CASE WHEN completed_at IS NOT NULL THEN TO_CHAR(completed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') ELSE NULL END
                     FROM AGENT_RUNS WHERE id = :1 AND organisation_id = :2",
                    &[&run_id, &org_id],
                )
                .map_err(map_oracle_error)?;
            let run = match r_rows.next() {
                Some(Ok(row)) => AgentRunSummary {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    disaster_event_id: row.get(2).map_err(map_oracle_error)?,
                    trace_id: row.get(3).map_err(map_oracle_error)?,
                    idempotency_key: row.get(4).map_err(map_oracle_error)?,
                    status: row.get(5).map_err(map_oracle_error)?,
                    current_stage: row.get(6).map_err(map_oracle_error)?,
                    total_latency_ms: row.get(7).map_err(map_oracle_error)?,
                    error_summary: row.get(8).map_err(map_oracle_error)?,
                    started_at: row.get(9).map_err(map_oracle_error)?,
                    completed_at: row.get(10).map_err(map_oracle_error)?,
                },
                _ => return Err(AppError::NotFound(format!("Agent run {run_id} not found"))),
            };

            let mut ev_rows = conn
                .query(
                    "SELECT id, agent_run_id, agent_name, step_order, status, output_summary, confidence_pct,
                            TO_CHAR(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM AGENT_EVENTS WHERE agent_run_id = :1 ORDER BY step_order ASC",
                    &[&run_id],
                )
                .map_err(map_oracle_error)?;
            let mut events = Vec::new();
            for r in &mut ev_rows {
                let row = r.map_err(map_oracle_error)?;
                let sum_raw: String = row.get(5).map_err(map_oracle_error)?;
                events.push(AgentEventRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    agent_run_id: row.get(1).map_err(map_oracle_error)?,
                    agent_name: row.get(2).map_err(map_oracle_error)?,
                    step_order: row.get(3).map_err(map_oracle_error)?,
                    status: row.get(4).map_err(map_oracle_error)?,
                    output_summary: serde_json::from_str(&sum_raw)
                        .unwrap_or_else(|_| serde_json::json!({ "text": sum_raw })),
                    confidence_pct: row.get(6).map_err(map_oracle_error)?,
                    created_at: row.get(7).map_err(map_oracle_error)?,
                });
            }

            let mut p_rows = conn
                .query(
                    "SELECT id, agent_run_id, provider, model_name, latency_ms, retry_count, prompt_tokens, completion_tokens, status, error_message,
                            TO_CHAR(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM AI_PROVIDER_LOGS WHERE agent_run_id = :1 ORDER BY created_at ASC",
                    &[&run_id],
                )
                .map_err(map_oracle_error)?;
            let mut logs = Vec::new();
            for r in &mut p_rows {
                let row = r.map_err(map_oracle_error)?;
                logs.push(AiProviderLogRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    agent_run_id: row.get(1).map_err(map_oracle_error)?,
                    provider: row.get(2).map_err(map_oracle_error)?,
                    model_name: row.get(3).map_err(map_oracle_error)?,
                    latency_ms: row.get(4).map_err(map_oracle_error)?,
                    retry_count: row.get(5).map_err(map_oracle_error)?,
                    prompt_tokens: row.get(6).map_err(map_oracle_error)?,
                    completion_tokens: row.get(7).map_err(map_oracle_error)?,
                    status: row.get(8).map_err(map_oracle_error)?,
                    error_message: row.get(9).map_err(map_oracle_error)?,
                    created_at: row.get(10).map_err(map_oracle_error)?,
                });
            }
            Ok((run, events, logs))
        })
        .await
    }

    pub(crate) async fn ops_create_proposed_task(
        &self,
        org_id: &str,
        disaster_event_id: Option<&str>,
        team_id: Option<&str>,
        title: &str,
        description: &str,
        priority: &str,
    ) -> Result<ProposalRecord, AppError> {
        let id = format!("TASK-{}", Uuid::new_v4().to_string()[..8].to_uppercase());
        let id_c = id.clone();
        let org_id = org_id.to_string();
        let evt = disaster_event_id.map(ToString::to_string);
        let team = team_id.map(ToString::to_string);
        let title_c = title.to_string();
        let desc_c = description.to_string();
        let prio_c = priority.to_string();

        let (id_db, org_db, evt_db, team_db, t_db, d_db, p_db) = (
            id_c.clone(),
            org_id.clone(),
            evt.clone(),
            team.clone(),
            title_c.clone(),
            desc_c.clone(),
            prio_c.clone(),
        );
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO RESPONSE_TASKS (id, organisation_id, disaster_event_id, assigned_team_id, title, description, priority, status)
                 VALUES (:1, :2, :3, :4, :5, :6, :7, 'proposed')",
                &[&id_db, &org_db, &evt_db, &team_db, &t_db, &d_db, &p_db],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(ProposalRecord {
            id: id_c,
            title: title_c,
            agent: "Coordination Agent".to_string(),
            confidence_pct: 90,
            urgency: prio_c,
            description: desc_c,
            action_label: "Approve Dispatch".to_string(),
            status: "proposed".to_string(),
        })
    }

    pub(crate) async fn ops_enqueue_outbox_event(
        &self,
        org_id: Option<&str>,
        topic: &str,
        payload: &serde_json::Value,
    ) -> Result<OutboxEventRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let org = org_id.map(ToString::to_string);
        let topic_c = topic.to_string();
        let payload_str = payload.to_string();
        let now_str = Utc::now().to_rfc3339();
        let (id_db, org_db, topic_db, p_db) = (
            id.clone(),
            org.clone(),
            topic_c.clone(),
            payload_str.clone(),
        );

        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO OUTBOX_EVENTS (id, organisation_id, event_topic, payload_json, status, attempts)
                 VALUES (:1, :2, :3, :4, 'pending', 0)",
                &[&id_db, &org_db, &topic_db, &p_db],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(OutboxEventRecord {
            id,
            organisation_id: org,
            event_topic: topic_c,
            payload_json: serde_json::from_str(&payload_str)
                .unwrap_or_else(|_| serde_json::json!({})),
            status: "pending".to_string(),
            attempts: 0,
            created_at: now_str,
        })
    }

    pub(crate) async fn ops_claim_and_dispatch_outbox(
        &self,
    ) -> Result<Vec<OutboxEventRecord>, AppError> {
        self.run_blocking(|conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, event_topic, payload_json, attempts,
                            TO_CHAR(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM OUTBOX_EVENTS WHERE status = 'pending'
                     ORDER BY created_at ASC FETCH FIRST 25 ROWS ONLY",
                    &[],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                let id: String = row.get(0).map_err(map_oracle_error)?;
                let p_raw: String = row.get(3).map_err(map_oracle_error)?;
                out.push(OutboxEventRecord {
                    id,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    event_topic: row.get(2).map_err(map_oracle_error)?,
                    payload_json: serde_json::from_str(&p_raw).unwrap_or_else(|_| serde_json::json!({})),
                    status: "dispatched".to_string(),
                    attempts: row.get::<usize, i32>(4).unwrap_or(0) + 1,
                    created_at: row.get(5).map_err(map_oracle_error)?,
                });
            }
            drop(rows);
            for item in &out {
                conn.execute(
                    "UPDATE OUTBOX_EVENTS SET status = 'dispatched', attempts = attempts + 1, dispatched_at = SYSTIMESTAMP WHERE id = :1",
                    &[&item.id],
                )
                .map_err(map_oracle_error)?;
            }
            conn.commit().map_err(map_oracle_error)?;
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_list_disaster_events(
        &self,
        org_id: &str,
    ) -> Result<Vec<DisasterEventDetail>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, code, title, hazard_type, sector, severity, status, is_synthetic,
                            TO_CHAR(started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            TO_CHAR(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM DISASTER_EVENTS WHERE organisation_id = :1 ORDER BY started_at DESC",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(DisasterEventDetail {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    code: row.get(2).map_err(map_oracle_error)?,
                    title: row.get(3).map_err(map_oracle_error)?,
                    hazard_type: row.get(4).map_err(map_oracle_error)?,
                    sector: row.get(5).map_err(map_oracle_error)?,
                    severity: row.get(6).map_err(map_oracle_error)?,
                    status: row.get(7).map_err(map_oracle_error)?,
                    is_synthetic: row.get::<usize, i32>(8).unwrap_or(0) == 1,
                    started_at: row.get(9).map_err(map_oracle_error)?,
                    updated_at: row.get(10).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_create_disaster_event(
        &self,
        org_id: &str,
        payload: &CreateDisasterEventPayload,
    ) -> Result<DisasterEventDetail, AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id = org_id.to_string();
        let p = payload.clone();
        let status = p.status.unwrap_or_else(|| "active".to_string());
        let is_syn = if org_id.starts_with("demo-") {
            1
        } else {
            i32::from(p.is_synthetic.unwrap_or(false))
        };
        let now = Utc::now().to_rfc3339();
        let id_c = id.clone();

        let (id_db, org_db, c_db, t_db, h_db, s_db, sv_db, st_db) = (
            id_c.clone(),
            org_id.clone(),
            p.code.clone(),
            p.title.clone(),
            p.hazard_type.clone(),
            p.sector.clone(),
            p.severity.clone(),
            status.clone(),
        );
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO DISASTER_EVENTS (id, organisation_id, code, title, hazard_type, sector, severity, status, is_synthetic)
                 VALUES (:1, :2, :3, :4, :5, :6, :7, :8, :9)",
                &[&id_db, &org_db, &c_db, &t_db, &h_db, &s_db, &sv_db, &st_db, &is_syn],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(DisasterEventDetail {
            id: id_c,
            organisation_id: org_id,
            code: p.code,
            title: p.title,
            hazard_type: p.hazard_type,
            sector: p.sector,
            severity: p.severity,
            status,
            is_synthetic: is_syn == 1,
            started_at: now.clone(),
            updated_at: now,
        })
    }

    pub(crate) async fn ops_list_risk_zones(
        &self,
        org_id: &str,
    ) -> Result<Vec<RiskZoneRecord>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, disaster_event_id, zone_code, sector, severity, geojson_boundary,
                            TO_CHAR(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM RISK_ZONES WHERE organisation_id = :1 ORDER BY updated_at DESC",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                let gj: String = row.get(6).map_err(map_oracle_error)?;
                out.push(RiskZoneRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    disaster_event_id: row.get(2).map_err(map_oracle_error)?,
                    zone_code: row.get(3).map_err(map_oracle_error)?,
                    sector: row.get(4).map_err(map_oracle_error)?,
                    severity: row.get(5).map_err(map_oracle_error)?,
                    geojson_boundary: serde_json::from_str(&gj).unwrap_or_else(|_| serde_json::json!({})),
                    updated_at: row.get(7).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_create_risk_zone(
        &self,
        org_id: &str,
        payload: &CreateRiskZonePayload,
    ) -> Result<RiskZoneRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id = org_id.to_string();
        let p = payload.clone();
        let gj_str = p.geojson_boundary.to_string();
        let now = Utc::now().to_rfc3339();
        let id_c = id.clone();

        let (id_db, org_db, evt_db, z_db, s_db, sv_db) = (
            id_c.clone(),
            org_id.clone(),
            p.disaster_event_id.clone(),
            p.zone_code.clone(),
            p.sector.clone(),
            p.severity.clone(),
        );
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO RISK_ZONES (id, organisation_id, disaster_event_id, zone_code, sector, severity, geojson_boundary)
                 VALUES (:1, :2, :3, :4, :5, :6, :7)",
                &[&id_db, &org_db, &evt_db, &z_db, &s_db, &sv_db, &gj_str],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(RiskZoneRecord {
            id: id_c,
            organisation_id: org_id,
            disaster_event_id: p.disaster_event_id,
            zone_code: p.zone_code,
            sector: p.sector,
            severity: p.severity,
            geojson_boundary: p.geojson_boundary,
            updated_at: now,
        })
    }

    pub(crate) async fn ops_list_alerts(
        &self,
        org_id: &str,
    ) -> Result<Vec<EmergencyAlertRecord>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, disaster_event_id, title, body, severity, issued_by,
                            TO_CHAR(issued_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            CASE WHEN expires_at IS NOT NULL THEN TO_CHAR(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') ELSE NULL END
                     FROM EMERGENCY_ALERTS WHERE organisation_id = :1 ORDER BY issued_at DESC",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(EmergencyAlertRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    disaster_event_id: row.get(2).map_err(map_oracle_error)?,
                    title: row.get(3).map_err(map_oracle_error)?,
                    body: row.get(4).map_err(map_oracle_error)?,
                    severity: row.get(5).map_err(map_oracle_error)?,
                    issued_by: row.get(6).map_err(map_oracle_error)?,
                    issued_at: row.get(7).map_err(map_oracle_error)?,
                    expires_at: row.get(8).map_err(map_oracle_error)?,
                    is_authoritative: false,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_create_alert(
        &self,
        org_id: &str,
        issued_by: &str,
        payload: &CreateAlertPayload,
    ) -> Result<EmergencyAlertRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id = org_id.to_string();
        let by = issued_by.to_string();
        let p = payload.clone();
        let exp = p.expires_at.as_deref().map(norm_ts_iso);
        let now = Utc::now().to_rfc3339();
        let id_c = id.clone();

        let (id_db, org_db, evt_db, t_db, b_db, sv_db, by_db, exp_db) = (
            id_c.clone(),
            org_id.clone(),
            p.disaster_event_id.clone(),
            p.title.clone(),
            p.body.clone(),
            p.severity.clone(),
            by.clone(),
            exp.clone(),
        );
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO EMERGENCY_ALERTS (id, organisation_id, disaster_event_id, title, body, severity, issued_by, expires_at)
                 VALUES (:1, :2, :3, :4, :5, :6, :7, CASE WHEN :8 IS NOT NULL THEN TO_TIMESTAMP_TZ(:9, 'YYYY-MM-DD\"T\"HH24:MI:SS.FF6TZH:TZM') ELSE NULL END)",
                &[&id_db, &org_db, &evt_db, &t_db, &b_db, &sv_db, &by_db, &exp_db, &exp_db],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(EmergencyAlertRecord {
            id: id_c,
            organisation_id: org_id,
            disaster_event_id: p.disaster_event_id,
            title: p.title,
            body: p.body,
            severity: p.severity,
            issued_by: Some(by),
            issued_at: now,
            expires_at: exp,
            is_authoritative: false,
        })
    }

    pub(crate) async fn ops_list_assistance_requests(
        &self,
        org_id: &str,
    ) -> Result<Vec<AssistanceRequestSummary>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, user_id, assistance_type, status, assigned_unit,
                            TO_CHAR(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            TO_CHAR(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM ASSISTANCE_REQUESTS WHERE organisation_id = :1 ORDER BY created_at DESC",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(AssistanceRequestSummary {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    user_id: row.get(2).map_err(map_oracle_error)?,
                    assistance_type: row.get(3).map_err(map_oracle_error)?,
                    status: row.get(4).map_err(map_oracle_error)?,
                    assigned_unit: row.get(5).map_err(map_oracle_error)?,
                    created_at: row.get(6).map_err(map_oracle_error)?,
                    updated_at: row.get(7).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_get_preparedness_plan(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<PreparednessPlanRecord>, AppError> {
        let org_id = org_id.to_string();
        let uid = user_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, user_id, household_size, checklist_json,
                            TO_CHAR(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM PREPAREDNESS_PLANS WHERE organisation_id = :1 AND user_id = :2
                     ORDER BY updated_at DESC FETCH FIRST 1 ROWS ONLY",
                    &[&org_id, &uid],
                )
                .map_err(map_oracle_error)?;
            match rows.next() {
                Some(Ok(row)) => {
                    let raw: String = row.get(4).map_err(map_oracle_error)?;
                    let checklist: Vec<PreparednessChecklistItem> =
                        serde_json::from_str(&raw).unwrap_or_default();
                    Ok(Some(PreparednessPlanRecord {
                        id: row.get(0).map_err(map_oracle_error)?,
                        organisation_id: row.get(1).map_err(map_oracle_error)?,
                        user_id: row.get(2).map_err(map_oracle_error)?,
                        household_size: row.get(3).map_err(map_oracle_error)?,
                        checklist,
                        updated_at: row.get(5).map_err(map_oracle_error)?,
                    }))
                }
                _ => Ok(None),
            }
        })
        .await
    }

    pub(crate) async fn ops_upsert_preparedness_plan(
        &self,
        org_id: &str,
        user_id: &str,
        payload: &UpsertPreparednessPlanPayload,
    ) -> Result<PreparednessPlanRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id = org_id.to_string();
        let uid = user_id.to_string();
        let p = payload.clone();
        let list_json =
            serde_json::to_string(&p.checklist).map_err(|e| AppError::Internal(e.to_string()))?;
        let now = Utc::now().to_rfc3339();
        let id_c = id.clone();

        let (org_db, uid_db, hs_db, id_db) =
            (org_id.clone(), uid.clone(), p.household_size, id_c.clone());
        self.run_blocking(move |conn| {
            conn.execute(
                "MERGE INTO PREPAREDNESS_PLANS dst
                 USING (SELECT :1 AS organisation_id, :2 AS user_id FROM DUAL) src
                 ON (dst.organisation_id = src.organisation_id AND dst.user_id = src.user_id)
                 WHEN MATCHED THEN UPDATE SET dst.household_size = :3, dst.checklist_json = :4, dst.updated_at = SYSTIMESTAMP
                 WHEN NOT MATCHED THEN INSERT (id, organisation_id, user_id, household_size, checklist_json)
                 VALUES (:5, :6, :7, :8, :9)",
                &[&org_db, &uid_db, &hs_db, &list_json, &id_db, &org_db, &uid_db, &hs_db, &list_json],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(PreparednessPlanRecord {
            id: id_c,
            organisation_id: org_id,
            user_id: uid,
            household_size: p.household_size,
            checklist: p.checklist,
            updated_at: now,
        })
    }

    pub(crate) async fn ops_create_shelter(
        &self,
        org_id: &str,
        payload: &CreateShelterPayload,
    ) -> Result<ShelterRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id = org_id.to_string();
        let p = payload.clone();
        let (id_db, org_db, c_db, n_db, s_db, lat_db, lon_db, av_db, tot_db, acc_db, st_db) = (
            id,
            org_id,
            p.code.clone(),
            p.name.clone(),
            p.sector.clone(),
            p.latitude,
            p.longitude,
            p.available_beds,
            p.total_beds,
            p.accessibility_notes.clone(),
            p.status.clone(),
        );
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO SHELTERS (id, organisation_id, code, name, sector, latitude, longitude, available_beds, total_beds, accessibility_notes, status)
                 VALUES (:1, :2, :3, :4, :5, :6, :7, :8, :9, :10, :11)",
                &[&id_db, &org_db, &c_db, &n_db, &s_db, &lat_db, &lon_db, &av_db, &tot_db, &acc_db, &st_db],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(ShelterRecord {
            id: p.code,
            name: p.name,
            sector: p.sector,
            distance_km: 1.0,
            available_beds: p.available_beds,
            total_beds: p.total_beds,
            accessibility: p
                .accessibility_notes
                .unwrap_or_else(|| "Standard".to_string()),
            status: p.status,
        })
    }

    pub(crate) async fn ops_update_shelter(
        &self,
        org_id: &str,
        code: &str,
        payload: &UpdateShelterPayload,
    ) -> Result<ShelterRecord, AppError> {
        let org_id = org_id.to_string();
        let code = code.to_string();
        let p = payload.clone();
        self.run_blocking(move |conn| {
            let upd = conn
                .execute(
                    "UPDATE SHELTERS
                     SET available_beds = NVL(:1, available_beds),
                         status = NVL(:2, status),
                         accessibility_notes = NVL(:3, accessibility_notes),
                         updated_at = SYSTIMESTAMP
                     WHERE organisation_id = :4 AND code = :5",
                    &[&p.available_beds, &p.status, &p.accessibility_notes, &org_id, &code],
                )
                .map_err(map_oracle_error)?;
            if upd.row_count().unwrap_or(0) == 0 {
                return Err(AppError::NotFound(format!("Shelter {code} not found")));
            }
            conn.commit().map_err(map_oracle_error)?;
            let mut rows = conn
                .query(
                    "SELECT code, name, sector, available_beds, total_beds, NVL(accessibility_notes, 'Standard'), status
                     FROM SHELTERS WHERE organisation_id = :1 AND code = :2",
                    &[&org_id, &code],
                )
                .map_err(map_oracle_error)?;
            match rows.next() {
                Some(Ok(row)) => Ok(ShelterRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    name: row.get(1).map_err(map_oracle_error)?,
                    sector: row.get(2).map_err(map_oracle_error)?,
                    distance_km: 1.0,
                    available_beds: row.get(3).map_err(map_oracle_error)?,
                    total_beds: row.get(4).map_err(map_oracle_error)?,
                    accessibility: row.get(5).map_err(map_oracle_error)?,
                    status: row.get(6).map_err(map_oracle_error)?,
                }),
                _ => Err(AppError::NotFound(format!("Shelter {code} not found"))),
            }
        })
        .await
    }

    pub(crate) async fn ops_list_resources(
        &self,
        org_id: &str,
    ) -> Result<Vec<EmergencyResourceRecord>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, resource_code, resource_type, quantity_available, location_sector, status
                     FROM EMERGENCY_RESOURCES WHERE organisation_id = :1 ORDER BY resource_code",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(EmergencyResourceRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    resource_code: row.get(2).map_err(map_oracle_error)?,
                    resource_type: row.get(3).map_err(map_oracle_error)?,
                    quantity_available: row.get(4).map_err(map_oracle_error)?,
                    location_sector: row.get(5).map_err(map_oracle_error)?,
                    status: row.get(6).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_create_resource(
        &self,
        org_id: &str,
        payload: &CreateResourcePayload,
    ) -> Result<EmergencyResourceRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id = org_id.to_string();
        let p = payload.clone();
        let id_c = id.clone();
        let (id_db, org_db, c_db, t_db, q_db, s_db, st_db) = (
            id_c.clone(),
            org_id.clone(),
            p.resource_code.clone(),
            p.resource_type.clone(),
            p.quantity_available,
            p.location_sector.clone(),
            p.status.clone(),
        );
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO EMERGENCY_RESOURCES (id, organisation_id, resource_code, resource_type, quantity_available, location_sector, status)
                 VALUES (:1, :2, :3, :4, :5, :6, :7)",
                &[&id_db, &org_db, &c_db, &t_db, &q_db, &s_db, &st_db],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(EmergencyResourceRecord {
            id: id_c,
            organisation_id: org_id,
            resource_code: p.resource_code,
            resource_type: p.resource_type,
            quantity_available: p.quantity_available,
            location_sector: p.location_sector,
            status: p.status,
        })
    }

    pub(crate) async fn ops_list_teams(
        &self,
        org_id: &str,
    ) -> Result<Vec<ResponseTeamRecord>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, team_code, team_name, capability, readiness_status
                     FROM RESPONSE_TEAMS WHERE organisation_id = :1 ORDER BY team_code",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(ResponseTeamRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    team_code: row.get(2).map_err(map_oracle_error)?,
                    team_name: row.get(3).map_err(map_oracle_error)?,
                    capability: row.get(4).map_err(map_oracle_error)?,
                    readiness_status: row.get(5).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_create_team(
        &self,
        org_id: &str,
        payload: &CreateResponseTeamPayload,
    ) -> Result<ResponseTeamRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id = org_id.to_string();
        let p = payload.clone();
        let id_c = id.clone();
        let (id_db, org_db, c_db, n_db, cap_db, st_db) = (
            id_c.clone(),
            org_id.clone(),
            p.team_code.clone(),
            p.team_name.clone(),
            p.capability.clone(),
            p.readiness_status.clone(),
        );
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO RESPONSE_TEAMS (id, organisation_id, team_code, team_name, capability, readiness_status)
                 VALUES (:1, :2, :3, :4, :5, :6)",
                &[&id_db, &org_db, &c_db, &n_db, &cap_db, &st_db],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(ResponseTeamRecord {
            id: id_c,
            organisation_id: org_id,
            team_code: p.team_code,
            team_name: p.team_name,
            capability: p.capability,
            readiness_status: p.readiness_status,
        })
    }

    pub(crate) async fn ops_list_verifications(
        &self,
        org_id: &str,
    ) -> Result<Vec<VerificationRecordView>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, task_id, verifier_type, passed, confidence_pct, notes,
                            TO_CHAR(verified_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM VERIFICATION_RECORDS WHERE organisation_id = :1 ORDER BY verified_at DESC",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                let passed = row.get::<usize, i32>(4).unwrap_or(0) == 1;
                let notes_raw: String = row.get(6).map_err(map_oracle_error)?;
                let outcome = if passed {
                    VerificationOutcome::Verified
                } else if notes_raw.contains("FAILED:") {
                    VerificationOutcome::Failed
                } else {
                    VerificationOutcome::Unresolved
                };
                out.push(VerificationRecordView {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    task_id: row.get(2).map_err(map_oracle_error)?,
                    verifier_type: row.get(3).map_err(map_oracle_error)?,
                    outcome,
                    passed,
                    confidence_pct: row.get(5).map_err(map_oracle_error)?,
                    notes: notes_raw,
                    follow_up_recommendations: Vec::new(),
                    verified_at: row.get(7).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn ops_record_verification(
        &self,
        org_id: &str,
        task_id: Option<&str>,
        verifier_type: &str,
        outcome: VerificationOutcome,
        confidence_pct: f64,
        notes: &str,
        follow_ups: &[String],
    ) -> Result<VerificationRecordView, AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id = org_id.to_string();
        let t_id = task_id.map(ToString::to_string);
        let vtype = verifier_type.to_string();
        let passed = outcome == VerificationOutcome::Verified;
        let passed_i = i32::from(passed);
        let full_notes = if follow_ups.is_empty() {
            format!("{}: {notes}", outcome.as_str().to_uppercase())
        } else {
            format!(
                "{}: {notes} | Follow-ups: {}",
                outcome.as_str().to_uppercase(),
                follow_ups.join("; ")
            )
        };
        let fu = follow_ups.to_vec();
        let now = Utc::now().to_rfc3339();
        let id_c = id.clone();

        let (id_db, org_db, t_db, vt_db, n_db) = (
            id_c.clone(),
            org_id.clone(),
            t_id.clone(),
            vtype.clone(),
            full_notes.clone(),
        );
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO VERIFICATION_RECORDS (id, organisation_id, task_id, verifier_type, passed, confidence_pct, notes)
                 VALUES (:1, :2, :3, :4, :5, :6, :7)",
                &[&id_db, &org_db, &t_db, &vt_db, &passed_i, &confidence_pct, &n_db],
            )
            .map_err(map_oracle_error)?;
            if passed {
                if let Some(ref tid) = t_db {
                    conn.execute(
                        "UPDATE RESPONSE_TASKS SET status = 'completed' WHERE id = :1 AND organisation_id = :2",
                        &[tid, &org_db],
                    )
                    .map_err(map_oracle_error)?;
                }
            }
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(VerificationRecordView {
            id: id_c,
            organisation_id: org_id,
            task_id: t_id,
            verifier_type: vtype,
            outcome,
            passed,
            confidence_pct,
            notes: full_notes,
            follow_up_recommendations: fu,
            verified_at: now,
        })
    }

    pub(crate) async fn ops_has_task_approval(
        &self,
        org_id: &str,
        task_id: &str,
    ) -> Result<bool, AppError> {
        let org_id = org_id.to_string();
        let tid = task_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT COUNT(*) FROM TASK_APPROVALS WHERE organisation_id = :1 AND task_id = :2 AND decision = 'approved'",
                    &[&org_id, &tid],
                )
                .map_err(map_oracle_error)?;
            let cnt: i64 = rows
                .next()
                .and_then(|r| r.ok())
                .and_then(|r| r.get(0).ok())
                .unwrap_or(0);
            Ok(cnt > 0)
        })
        .await
    }

    pub(crate) async fn ops_list_notifications(
        &self,
        org_id: &str,
        user_id: Option<&str>,
    ) -> Result<Vec<NotificationRecord>, AppError> {
        let org_id = org_id.to_string();
        let uid = user_id.map(ToString::to_string);
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, user_id, channel, severity, encrypted_payload, delivery_status,
                            TO_CHAR(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM NOTIFICATIONS
                     WHERE organisation_id = :1 AND (user_id IS NULL OR user_id = :2)
                     ORDER BY created_at DESC FETCH FIRST 50 ROWS ONLY",
                    &[&org_id, &uid],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(NotificationRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    user_id: row.get(2).map_err(map_oracle_error)?,
                    channel: row.get(3).map_err(map_oracle_error)?,
                    severity: row.get(4).map_err(map_oracle_error)?,
                    summary: row.get(5).map_err(map_oracle_error)?,
                    delivery_status: row.get(6).map_err(map_oracle_error)?,
                    created_at: row.get(7).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_create_notification(
        &self,
        org_id: &str,
        user_id: Option<&str>,
        channel: &str,
        severity: &str,
        summary: &str,
    ) -> Result<NotificationRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let org_id = org_id.to_string();
        let uid = user_id.map(ToString::to_string);
        let chan = channel.to_string();
        let sev = severity.to_string();
        let sum = summary.to_string();
        let now = Utc::now().to_rfc3339();
        let id_c = id.clone();

        let (id_db, org_db, uid_db, ch_db, sv_db, sm_db) = (
            id_c.clone(),
            org_id.clone(),
            uid.clone(),
            chan.clone(),
            sev.clone(),
            sum.clone(),
        );
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO NOTIFICATIONS (id, organisation_id, user_id, channel, severity, encrypted_payload, delivery_status)
                 VALUES (:1, :2, :3, :4, :5, :6, 'queued')",
                &[&id_db, &org_db, &uid_db, &ch_db, &sv_db, &sm_db],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(NotificationRecord {
            id: id_c,
            organisation_id: org_id,
            user_id: uid,
            channel: chan,
            severity: sev,
            summary: sum,
            delivery_status: "queued".to_string(),
            created_at: now,
        })
    }

    pub(crate) async fn ops_list_user_assistance_requests(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Vec<AssistanceRequestSummary>, AppError> {
        let org_id = org_id.to_string();
        let uid = user_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, organisation_id, user_id, assistance_type, status, assigned_unit,
                            TO_CHAR(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                            TO_CHAR(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM ASSISTANCE_REQUESTS WHERE organisation_id = :1 AND user_id = :2
                     ORDER BY created_at DESC",
                    &[&org_id, &uid],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(AssistanceRequestSummary {
                    id: row.get(0).map_err(map_oracle_error)?,
                    organisation_id: row.get(1).map_err(map_oracle_error)?,
                    user_id: row.get(2).map_err(map_oracle_error)?,
                    assistance_type: row.get(3).map_err(map_oracle_error)?,
                    status: row.get(4).map_err(map_oracle_error)?,
                    assigned_unit: row.get(5).map_err(map_oracle_error)?,
                    created_at: row.get(6).map_err(map_oracle_error)?,
                    updated_at: row.get(7).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_list_auth_events(
        &self,
        org_id: &str,
    ) -> Result<Vec<AuthEventRecord>, AppError> {
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let mut rows = conn
                .query(
                    "SELECT id, user_id, event_type, outcome, ip_prefix, detail,
                            TO_CHAR(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                     FROM AUTH_EVENTS WHERE organisation_id = :1
                     ORDER BY created_at DESC FETCH FIRST 50 ROWS ONLY",
                    &[&org_id],
                )
                .map_err(map_oracle_error)?;
            let mut out = Vec::new();
            for r in &mut rows {
                let row = r.map_err(map_oracle_error)?;
                out.push(AuthEventRecord {
                    id: row.get(0).map_err(map_oracle_error)?,
                    user_id: row.get(1).map_err(map_oracle_error)?,
                    event_type: row.get(2).map_err(map_oracle_error)?,
                    outcome: row.get(3).map_err(map_oracle_error)?,
                    ip_prefix: row.get(4).map_err(map_oracle_error)?,
                    detail: row.get(5).map_err(map_oracle_error)?,
                    created_at: row.get(6).map_err(map_oracle_error)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn ops_admin_update_user(
        &self,
        org_id: &str,
        target_user_id: &str,
        actor: &PublicUser,
        payload: &AdminUpdateUserPayload,
    ) -> Result<OrganisationMemberView, AppError> {
        let org_id = org_id.to_string();
        let tid = target_user_id.to_string();
        let actor_id = actor.id.clone();
        let actor_role = actor.role.as_str().to_string();
        let role_str = payload.role.as_ref().map(|r| r.as_str().to_string());
        let active_int = payload.is_active.map(i32::from);
        let audit_id = Uuid::new_v4().to_string();
        let action_text = format!("Admin updated user {tid}");

        self.run_blocking(move |conn| {
            let mut check = conn
                .query(
                    "SELECT u.id, u.email, u.full_name, om.org_role
                     FROM ORGANISATION_MEMBERS om JOIN USERS u ON u.id = om.user_id
                     WHERE om.organisation_id = :1 AND u.id = :2",
                    &[&org_id, &tid],
                )
                .map_err(map_oracle_error)?;
            let Some(Ok(row)) = check.next() else {
                return Err(AppError::NotFound(format!("User {tid} not in organisation")));
            };
            let email: String = row.get(1).map_err(map_oracle_error)?;
            let full_name: String = row.get(2).map_err(map_oracle_error)?;
            let current_role: String = row.get(3).map_err(map_oracle_error)?;
            drop(check);

            let final_role = role_str.clone().unwrap_or(current_role);
            conn.execute(
                "UPDATE USERS SET primary_role = :1, is_active = NVL(:2, is_active), updated_at = SYSTIMESTAMP WHERE id = :3",
                &[&final_role, &active_int, &tid],
            )
            .map_err(map_oracle_error)?;
            conn.execute(
                "UPDATE ORGANISATION_MEMBERS SET org_role = :1 WHERE organisation_id = :2 AND user_id = :3",
                &[&final_role, &org_id, &tid],
            )
            .map_err(map_oracle_error)?;
            conn.execute(
                "INSERT INTO AUDIT_LOGS (id, organisation_id, actor_id, actor_role, action_text, resource_type, resource_id, outcome)
                 VALUES (:1, :2, :3, :4, :5, 'user', :6, 'success')",
                &[&audit_id, &org_id, &actor_id, &actor_role, &action_text, &tid],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(OrganisationMemberView {
                user_id: tid.clone(),
                email,
                full_name,
                org_role: UserRole::from_db(&final_role).unwrap_or(UserRole::Resident),
            })
        })
        .await
    }

    pub(crate) async fn ops_ensure_organisation(
        &self,
        org_id: &str,
        slug: &str,
        name: &str,
        org_type: &str,
    ) -> Result<(), AppError> {
        let org_id = org_id.to_string();
        let slug = slug.to_string();
        let name = name.to_string();
        let org_type = org_type.to_string();
        self.run_blocking(move |conn| {
            conn.execute(
                "MERGE INTO ORGANISATIONS dst
                 USING (SELECT :1 AS id, :2 AS slug, :3 AS name, :4 AS org_type FROM DUAL) src
                 ON (dst.id = src.id)
                 WHEN NOT MATCHED THEN
                    INSERT (id, slug, name, org_type) VALUES (src.id, src.slug, src.name, src.org_type)",
                &[&org_id, &slug, &name, &org_type],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    pub(crate) async fn ops_purge_organisation(&self, org_id: &str) -> Result<(), AppError> {
        if !org_id.starts_with("demo-") {
            return Err(AppError::Forbidden(
                "Purging non-demo organisations is strictly prohibited".to_string(),
            ));
        }
        let org_id = org_id.to_string();
        self.run_blocking(move |conn| {
            let _ = conn.execute("DELETE FROM SESSIONS WHERE organisation_id = :1", &[&org_id]);
            let _ = conn.execute(
                "DELETE FROM USERS WHERE id IN (SELECT user_id FROM ORGANISATION_MEMBERS WHERE organisation_id = :1)",
                &[&org_id],
            );
            conn.execute("DELETE FROM ORGANISATIONS WHERE id = :1", &[&org_id])
                .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn ops_insert_weather_observation(
        &self,
        org_id: &str,
        station_code: &str,
        sector: &str,
        rainfall_mm_hr: f64,
        temperature_c: f64,
        wind_kmh: f64,
        wind_direction: &str,
    ) -> Result<WeatherObservationRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let org_id = org_id.to_string();
        let station_code = station_code.to_string();
        let sector = sector.to_string();
        let wind_direction = wind_direction.to_string();
        let rec = WeatherObservationRecord {
            id: id.clone(),
            organisation_id: org_id.clone(),
            station_code: station_code.clone(),
            sector: sector.clone(),
            rainfall_mm_hr,
            temperature_c,
            wind_kmh,
            wind_direction: wind_direction.clone(),
            observed_at: now,
        };
        self.run_blocking(move |conn| {
            conn.execute(
                "INSERT INTO WEATHER_OBSERVATIONS
                    (id, organisation_id, station_code, sector, rainfall_mm_hr, temperature_c, wind_kmh, wind_direction, observed_at)
                 VALUES (:1, :2, :3, :4, :5, :6, :7, :8, SYSTIMESTAMP)",
                &[
                    &id,
                    &org_id,
                    &station_code,
                    &sector,
                    &rainfall_mm_hr,
                    &temperature_c,
                    &wind_kmh,
                    &wind_direction,
                ],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;
            Ok(())
        })
        .await?;
        Ok(rec)
    }

    pub(crate) async fn ops_complete_proposed_task(
        &self,
        org_id: &str,
        task_id: &str,
        actor: &PublicUser,
        completion_note: &str,
    ) -> Result<ProposalRecord, AppError> {
        let org_id = org_id.to_string();
        let task_id = task_id.to_string();
        let actor_id = actor.id.clone();
        let actor_role = actor.role.as_str().to_string();
        let note = completion_note.to_string();
        let audit_id = Uuid::new_v4().to_string();

        self.run_blocking(move |conn| {
            let mut app_rows = conn
                .query(
                    "SELECT COUNT(*) FROM TASK_APPROVALS WHERE organisation_id = :1 AND task_id = :2 AND decision = 'approved'",
                    &[&org_id, &task_id],
                )
                .map_err(map_oracle_error)?;
            let approved_cnt: i64 = app_rows
                .next()
                .and_then(|r| r.ok())
                .and_then(|r| r.get(0).ok())
                .unwrap_or(0);
            drop(app_rows);
            if approved_cnt == 0 {
                return Err(AppError::BadRequest(format!(
                    "Task {task_id} must be approved before field completion"
                )));
            }

            conn.execute(
                "UPDATE RESPONSE_TASKS SET status = 'completed' WHERE organisation_id = :1 AND id = :2",
                &[&org_id, &task_id],
            )
            .map_err(map_oracle_error)?;

            let mut rows = conn
                .query(
                    "SELECT id, title, priority, status, description FROM RESPONSE_TASKS WHERE organisation_id = :1 AND id = :2",
                    &[&org_id, &task_id],
                )
                .map_err(map_oracle_error)?;
            let Some(Ok(row)) = rows.next() else {
                return Err(AppError::NotFound(format!("Task {task_id} not found")));
            };
            let title: String = row.get(1).map_err(map_oracle_error)?;
            let priority: String = row.get(2).map_err(map_oracle_error)?;
            let status: String = row.get(3).map_err(map_oracle_error)?;
            let desc: String = row.get(4).map_err(map_oracle_error)?;
            drop(rows);

            let action_text = format!("Completed field task {task_id}: {note}");
            conn.execute(
                "INSERT INTO AUDIT_LOGS (id, organisation_id, actor_id, actor_role, action_text, resource_type, resource_id, outcome)
                 VALUES (:1, :2, :3, :4, :5, 'task', :6, 'success')",
                &[&audit_id, &org_id, &actor_id, &actor_role, &action_text, &task_id],
            )
            .map_err(map_oracle_error)?;
            conn.commit().map_err(map_oracle_error)?;

            Ok(ProposalRecord {
                id: task_id.clone(),
                title,
                agent: "Coordination Agent".to_string(),
                confidence_pct: 91,
                urgency: priority,
                description: format!("{desc} — Completed: {note}"),
                action_label: "Completed".to_string(),
                status,
            })
        })
        .await
    }
}

fn norm_ts_iso(raw: &str) -> String {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| fmt_ts(dt.with_timezone(&Utc)))
        .unwrap_or_else(|_| fmt_ts(Utc::now()))
}
