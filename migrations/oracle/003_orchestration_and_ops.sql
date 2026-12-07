-- RescueMesh AI — Disaster Intelligence Provenance & Durable Agent Orchestration (003_orchestration_and_ops.sql)

-- ============================================================================
-- EVIDENCE PROVENANCE & QUALITY TRACKING
-- ============================================================================
ALTER TABLE EVIDENCE_SOURCES ADD (
    source_url          VARCHAR2(500),
    license_type        VARCHAR2(80) DEFAULT 'public' NOT NULL,
    provider_status     VARCHAR2(32) DEFAULT 'active' NOT NULL,
    last_error          VARCHAR2(500)
);

ALTER TABLE EVIDENCE_RECORDS ADD (
    source_url              VARCHAR2(500),
    ingested_at             TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    geographic_scope        VARCHAR2(160) DEFAULT 'Lower Basin' NOT NULL,
    measurement_units       VARCHAR2(80) DEFAULT 'composite' NOT NULL,
    quality_state           VARCHAR2(32) DEFAULT 'valid' NOT NULL CHECK (
                                quality_state IN ('valid', 'stale', 'contradictory', 'missing_data', 'unavailable_upstream', 'synthetic')
                            ),
    verification_status     VARCHAR2(32) DEFAULT 'unverified' NOT NULL CHECK (
                                verification_status IN ('verified', 'unverified', 'conflicting', 'rejected')
                            ),
    content_checksum        VARCHAR2(128),
    normalized_payload_json CLOB
);

CREATE INDEX idx_evidence_org_ingested ON EVIDENCE_RECORDS(organisation_id, ingested_at DESC);

-- ============================================================================
-- ORCHESTRATION EXTENSION & DURABLE DATABASE-BACKED JOB QUEUE
-- ============================================================================
ALTER TABLE AGENT_RUNS ADD (
    idempotency_key     VARCHAR2(128),
    current_stage       VARCHAR2(40) DEFAULT 'queued' NOT NULL,
    error_summary       VARCHAR2(500),
    cancelled_by        VARCHAR2(36) REFERENCES USERS(id),
    cancelled_at        TIMESTAMP WITH TIME ZONE
);

CREATE UNIQUE INDEX uq_agent_runs_idempotency ON AGENT_RUNS(organisation_id, idempotency_key);

ALTER TABLE AI_PROVIDER_LOGS ADD (
    prompt_tokens       NUMBER(10) DEFAULT 0 NOT NULL,
    completion_tokens   NUMBER(10) DEFAULT 0 NOT NULL,
    error_message       VARCHAR2(500)
);

CREATE TABLE AGENT_JOBS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    agent_run_id        VARCHAR2(36) NOT NULL REFERENCES AGENT_RUNS(id) ON DELETE CASCADE,
    job_type            VARCHAR2(48) NOT NULL,
    idempotency_key     VARCHAR2(128) NOT NULL,
    payload_json        CLOB NOT NULL,
    status              VARCHAR2(32) DEFAULT 'queued' NOT NULL CHECK (
                            status IN ('queued', 'running', 'awaiting_approval', 'completed', 'cancelled', 'failed', 'dead_letter')
                        ),
    attempts            NUMBER(4) DEFAULT 0 NOT NULL,
    max_attempts        NUMBER(4) DEFAULT 3 NOT NULL,
    next_run_at         TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    timeout_at          TIMESTAMP WITH TIME ZONE,
    locked_by           VARCHAR2(80),
    locked_at           TIMESTAMP WITH TIME ZONE,
    dead_letter_reason  VARCHAR2(500),
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    CONSTRAINT uq_agent_jobs_org_idem UNIQUE (organisation_id, idempotency_key)
);

CREATE INDEX idx_agent_jobs_poll ON AGENT_JOBS(status, next_run_at);

-- ============================================================================
-- SEED AUTHORITATIVE EVIDENCE SOURCES & DEFAULT RESPONSE TEAMS / RESOURCES
-- ============================================================================
MERGE INTO EVIDENCE_SOURCES dst
USING (
    SELECT 'src-open-meteo' AS id, 'org-lower-basin' AS organisation_id, 'OPEN_METEO' AS source_code, 'weather_and_flood' AS source_type, 0.900 AS trust_weight, 'https://api.open-meteo.com/v1/forecast' AS source_url, 'CC-BY-4.0 (Non-Commercial)' AS license_type FROM DUAL
    UNION ALL SELECT 'src-gdacs', 'org-lower-basin', 'GDACS', 'global_disaster_alerts', 0.940, 'https://www.gdacs.org/gdacsapi/api/events/geteventlist/SEARCH', 'Public Humanitarian Open Data' FROM DUAL
    UNION ALL SELECT 'src-noaa-nws', 'org-lower-basin', 'NOAA_NWS', 'national_weather_warnings', 0.960, 'https://api.weather.gov/alerts/active', 'US Public Domain (NOAA/NWS)' FROM DUAL
    UNION ALL SELECT 'src-usgs-water', 'org-lower-basin', 'USGS_WATER', 'river_gauge_monitoring', 0.960, 'https://waterservices.usgs.gov/nwis/iv/', 'US Public Domain (USGS)' FROM DUAL
    UNION ALL SELECT 'src-osm-overpass', 'org-lower-basin', 'OSM_OVERPASS', 'geospatial_infrastructure', 0.850, 'https://overpass-api.de/api/interpreter', 'ODbL (OpenStreetMap)' FROM DUAL
    UNION ALL SELECT 'src-iot-ingest', 'org-lower-basin', 'IOT_TELEMETRY', 'authenticated_iot_sensors', 0.920, '/api/v1/sensors/readings', 'Organisation Telemetry' FROM DUAL
) src
ON (dst.source_code = src.source_code)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, source_code, source_type, trust_weight, source_url, license_type)
    VALUES (src.id, src.organisation_id, src.source_code, src.source_type, src.trust_weight, src.source_url, src.license_type);

MERGE INTO RESPONSE_TEAMS dst
USING (
    SELECT 'team-swift-b4' AS id, 'org-lower-basin' AS organisation_id, 'SW-B4' AS team_code, 'Swift-Water Unit B4' AS team_name, 'flood_rescue' AS capability, 'ready' AS readiness_status FROM DUAL
    UNION ALL SELECT 'team-grid-e2', 'org-lower-basin', 'GRID-E2', 'Grid Stabilisation Crew E2', 'infrastructure_power', 'ready' FROM DUAL
    UNION ALL SELECT 'team-med-a1', 'org-lower-basin', 'MED-A1', 'Mobile Medical Unit A1', 'emergency_medical', 'ready' FROM DUAL
) src
ON (dst.team_code = src.team_code)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, team_code, team_name, capability, readiness_status)
    VALUES (src.id, src.organisation_id, src.team_code, src.team_name, src.capability, src.readiness_status);

MERGE INTO EMERGENCY_RESOURCES dst
USING (
    SELECT 'res-boats-01' AS id, 'org-lower-basin' AS organisation_id, 'RES-BOATS-01' AS resource_code, 'swift_water_boats' AS resource_type, 6 AS quantity_available, 'Sector 7' AS location_sector, 'available' AS status FROM DUAL
    UNION ALL SELECT 'res-pumps-02', 'org-lower-basin', 'RES-PUMPS-02', 'dewatering_pumps', 12, 'Sector 4', 'available' FROM DUAL
    UNION ALL SELECT 'res-medkits-03', 'org-lower-basin', 'RES-MED-03', 'trauma_medical_kits', 40, 'Northside Hub', 'available' FROM DUAL
) src
ON (dst.resource_code = src.resource_code)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, resource_code, resource_type, quantity_available, location_sector, status)
    VALUES (src.id, src.organisation_id, src.resource_code, src.resource_type, src.quantity_available, src.location_sector, src.status);

MERGE INTO SCHEMA_MIGRATIONS dst
USING (
    SELECT '003_orchestration_and_ops' AS version, 'oracle-v3' AS checksum FROM DUAL
) src
ON (dst.version = src.version)
WHEN NOT MATCHED THEN
    INSERT (version, checksum) VALUES (src.version, src.checksum);

COMMIT;
