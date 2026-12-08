-- RescueMesh AI — Dedicated Public Demonstration Oracle Autonomous Database Schema (001_demo_schema.sql)
-- Intended ONLY for a physically separate Demo Oracle Autonomous Database (DEMO_ORACLE_*).
-- NEVER execute inside the production RM_RESCUEMESH_OWNER schema.
-- Uniqueness constraints are scoped by organisation_id so concurrent visitor sandboxes (demo-v-*)
-- remain strictly isolated with cascading cleanup on expiry.

CREATE TABLE SCHEMA_MIGRATIONS (
    version         VARCHAR2(64) PRIMARY KEY,
    checksum        VARCHAR2(128) NOT NULL,
    applied_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE ORGANISATIONS (
    id              VARCHAR2(64) PRIMARY KEY,
    slug            VARCHAR2(96) NOT NULL UNIQUE,
    name            VARCHAR2(160) NOT NULL,
    org_type        VARCHAR2(48) NOT NULL,
    is_active       NUMBER(1) DEFAULT 1 NOT NULL CHECK (is_active IN (0, 1)),
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    updated_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE DEMO_VISITOR_SANDBOXES (
    visitor_id      VARCHAR2(64) PRIMARY KEY,
    organisation_id VARCHAR2(64) NOT NULL UNIQUE REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    active_role     VARCHAR2(32) NOT NULL CHECK (active_role IN ('demo_resident', 'demo_coordinator', 'demo_administrator')),
    scenario_step   NUMBER(3) DEFAULT 0 NOT NULL,
    actions_used    NUMBER(6) DEFAULT 0 NOT NULL,
    actions_quota   NUMBER(6) DEFAULT 120 NOT NULL,
    expires_at      TIMESTAMP WITH TIME ZONE NOT NULL,
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    updated_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_demo_sandbox_expires ON DEMO_VISITOR_SANDBOXES(expires_at);

CREATE TABLE USERS (
    id                      VARCHAR2(64) PRIMARY KEY,
    email                   VARCHAR2(255) NOT NULL,
    pending_email           VARCHAR2(255),
    email_verified          NUMBER(1) DEFAULT 1 NOT NULL CHECK (email_verified IN (0, 1)),
    password_hash           VARCHAR2(255) NOT NULL,
    full_name               VARCHAR2(160) NOT NULL,
    primary_role            VARCHAR2(32) NOT NULL CHECK (primary_role IN (
                                'demo_resident', 'demo_coordinator', 'demo_administrator'
                            )),
    encrypted_profile_pii   CLOB,
    encrypted_medical_info  CLOB,
    encrypted_location_pii  CLOB,
    encryption_key_version  VARCHAR2(32) DEFAULT 'v1' NOT NULL,
    mfa_enabled             NUMBER(1) DEFAULT 0 NOT NULL CHECK (mfa_enabled IN (0, 1)),
    failed_login_attempts   NUMBER(5) DEFAULT 0 NOT NULL,
    locked_until            TIMESTAMP WITH TIME ZONE,
    is_active               NUMBER(1) DEFAULT 1 NOT NULL CHECK (is_active IN (0, 1)),
    created_at              TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    updated_at              TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE ORGANISATION_MEMBERS (
    id              VARCHAR2(64) PRIMARY KEY,
    organisation_id VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    user_id         VARCHAR2(64) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    org_role        VARCHAR2(32) NOT NULL CHECK (org_role IN (
                        'demo_resident', 'demo_coordinator', 'demo_administrator'
                    )),
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    CONSTRAINT uq_demo_org_member UNIQUE (organisation_id, user_id)
);

CREATE INDEX idx_demo_org_members_user ON ORGANISATION_MEMBERS(user_id);

CREATE TABLE ROLES (
    id              VARCHAR2(36) PRIMARY KEY,
    name            VARCHAR2(32) NOT NULL UNIQUE,
    description     VARCHAR2(255) NOT NULL,
    is_demo         NUMBER(1) DEFAULT 1 NOT NULL CHECK (is_demo IN (1)),
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE PERMISSIONS (
    id              VARCHAR2(36) PRIMARY KEY,
    code            VARCHAR2(80) NOT NULL UNIQUE,
    description     VARCHAR2(255) NOT NULL
);

CREATE TABLE ROLE_PERMISSIONS (
    role_id         VARCHAR2(36) NOT NULL REFERENCES ROLES(id) ON DELETE CASCADE,
    permission_id   VARCHAR2(36) NOT NULL REFERENCES PERMISSIONS(id) ON DELETE CASCADE,
    CONSTRAINT pk_demo_role_permissions PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE SESSIONS (
    id              VARCHAR2(64) PRIMARY KEY,
    user_id         VARCHAR2(64) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    organisation_id VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    token_hash      VARCHAR2(128) NOT NULL UNIQUE,
    csrf_secret     VARCHAR2(128) NOT NULL,
    user_agent      VARCHAR2(255),
    ip_prefix       VARCHAR2(64),
    expires_at      TIMESTAMP WITH TIME ZONE NOT NULL,
    last_seen_at    TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    revoked_at      TIMESTAMP WITH TIME ZONE,
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_demo_sessions_expires ON SESSIONS(expires_at);

CREATE TABLE AUTH_EVENTS (
    id              VARCHAR2(64) PRIMARY KEY,
    user_id         VARCHAR2(64) REFERENCES USERS(id) ON DELETE SET NULL,
    organisation_id VARCHAR2(64) REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    event_type      VARCHAR2(48) NOT NULL,
    outcome         VARCHAR2(24) NOT NULL CHECK (outcome IN ('success', 'failure', 'blocked')),
    ip_prefix       VARCHAR2(64),
    detail          VARCHAR2(255),
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE DISASTER_EVENTS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    code                VARCHAR2(48) NOT NULL,
    title               VARCHAR2(255) NOT NULL,
    hazard_type         VARCHAR2(48) NOT NULL,
    sector              VARCHAR2(120) NOT NULL,
    severity            VARCHAR2(24) NOT NULL CHECK (severity IN ('Critical', 'High', 'Advisory')),
    status              VARCHAR2(24) DEFAULT 'active' NOT NULL CHECK (status IN ('active', 'monitoring', 'resolved')),
    is_synthetic        NUMBER(1) DEFAULT 1 NOT NULL CHECK (is_synthetic IN (1)),
    started_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    CONSTRAINT uq_demo_event_org_code UNIQUE (organisation_id, code)
);

CREATE TABLE WEATHER_OBSERVATIONS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    station_code        VARCHAR2(48) NOT NULL,
    sector              VARCHAR2(120) NOT NULL,
    rainfall_mm_hr      NUMBER(7, 2) NOT NULL,
    temperature_c       NUMBER(5, 2) NOT NULL,
    wind_kmh            NUMBER(6, 2) NOT NULL,
    wind_direction      VARCHAR2(16) NOT NULL,
    observed_at         TIMESTAMP WITH TIME ZONE NOT NULL
);

CREATE TABLE SENSOR_READINGS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    disaster_event_id   VARCHAR2(64) REFERENCES DISASTER_EVENTS(id) ON DELETE SET NULL,
    sensor_code         VARCHAR2(48) NOT NULL,
    metric_name         VARCHAR2(64) NOT NULL,
    metric_value        NUMBER(10, 3) NOT NULL,
    unit                VARCHAR2(24) NOT NULL,
    recorded_at         TIMESTAMP WITH TIME ZONE NOT NULL
);

CREATE TABLE RISK_ZONES (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    disaster_event_id   VARCHAR2(64) REFERENCES DISASTER_EVENTS(id) ON DELETE CASCADE,
    zone_code           VARCHAR2(48) NOT NULL,
    sector              VARCHAR2(120) NOT NULL,
    severity            VARCHAR2(24) NOT NULL CHECK (severity IN ('Critical', 'High', 'Advisory')),
    geojson_boundary    CLOB NOT NULL,
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE EVIDENCE_SOURCES (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    source_code         VARCHAR2(48) NOT NULL,
    source_type         VARCHAR2(48) NOT NULL,
    trust_weight        NUMBER(4, 3) DEFAULT 0.900 NOT NULL,
    source_url          VARCHAR2(500),
    license_type        VARCHAR2(80) DEFAULT 'synthetic_demo' NOT NULL,
    provider_status     VARCHAR2(32) DEFAULT 'active' NOT NULL,
    last_error          VARCHAR2(500),
    last_synced_at      TIMESTAMP WITH TIME ZONE,
    CONSTRAINT uq_demo_src_org_code UNIQUE (organisation_id, source_code)
);

CREATE TABLE EVIDENCE_RECORDS (
    id                      VARCHAR2(64) PRIMARY KEY,
    organisation_id         VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    disaster_event_id       VARCHAR2(64) REFERENCES DISASTER_EVENTS(id) ON DELETE SET NULL,
    source_id               VARCHAR2(64) NOT NULL REFERENCES EVIDENCE_SOURCES(id) ON DELETE CASCADE,
    summary                 CLOB NOT NULL,
    confidence_pct          NUMBER(5, 2) NOT NULL,
    observed_at             TIMESTAMP WITH TIME ZONE NOT NULL,
    source_url              VARCHAR2(500),
    ingested_at             TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    geographic_scope        VARCHAR2(160) DEFAULT 'Lower Basin (Demo)' NOT NULL,
    measurement_units       VARCHAR2(80) DEFAULT 'composite' NOT NULL,
    quality_state           VARCHAR2(32) DEFAULT 'synthetic' NOT NULL CHECK (
                                quality_state IN ('valid', 'stale', 'contradictory', 'missing_data', 'unavailable_upstream', 'synthetic')
                            ),
    verification_status     VARCHAR2(32) DEFAULT 'verified' NOT NULL CHECK (
                                verification_status IN ('verified', 'unverified', 'conflicting', 'rejected')
                            ),
    content_checksum        VARCHAR2(128),
    normalized_payload_json CLOB
);

CREATE TABLE EMERGENCY_ALERTS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    disaster_event_id   VARCHAR2(64) NOT NULL REFERENCES DISASTER_EVENTS(id) ON DELETE CASCADE,
    title               VARCHAR2(200) NOT NULL,
    body                CLOB NOT NULL,
    severity            VARCHAR2(24) NOT NULL CHECK (severity IN ('Critical', 'High', 'Advisory')),
    issued_by           VARCHAR2(64) REFERENCES USERS(id) ON DELETE SET NULL,
    issued_at           TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    expires_at          TIMESTAMP WITH TIME ZONE
);

CREATE TABLE SHELTERS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    code                VARCHAR2(32) NOT NULL,
    name                VARCHAR2(160) NOT NULL,
    sector              VARCHAR2(80) NOT NULL,
    latitude            NUMBER(9, 6) NOT NULL,
    longitude           NUMBER(9, 6) NOT NULL,
    available_beds      NUMBER(6) NOT NULL,
    total_beds          NUMBER(6) NOT NULL,
    accessibility_notes VARCHAR2(255),
    status              VARCHAR2(24) NOT NULL CHECK (status IN ('Open', 'Full', 'Standby')),
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    CONSTRAINT uq_demo_shelter_org_code UNIQUE (organisation_id, code)
);

CREATE TABLE PREPAREDNESS_PLANS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    user_id             VARCHAR2(64) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    household_size      NUMBER(3) DEFAULT 1 NOT NULL,
    checklist_json      CLOB NOT NULL,
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE ASSISTANCE_REQUESTS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    user_id             VARCHAR2(64) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    assistance_type     VARCHAR2(120) NOT NULL,
    encrypted_details   CLOB NOT NULL,
    status              VARCHAR2(24) DEFAULT 'queued' NOT NULL CHECK (status IN ('queued', 'assigned', 'completed', 'cancelled')),
    assigned_unit       VARCHAR2(64),
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE EMERGENCY_RESOURCES (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    resource_code       VARCHAR2(48) NOT NULL,
    resource_type       VARCHAR2(64) NOT NULL,
    quantity_available  NUMBER(8) NOT NULL,
    location_sector     VARCHAR2(80) NOT NULL,
    status              VARCHAR2(24) NOT NULL,
    CONSTRAINT uq_demo_res_org_code UNIQUE (organisation_id, resource_code)
);

CREATE TABLE RESPONSE_TEAMS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    team_code           VARCHAR2(48) NOT NULL,
    team_name           VARCHAR2(120) NOT NULL,
    capability          VARCHAR2(80) NOT NULL,
    readiness_status    VARCHAR2(24) NOT NULL CHECK (readiness_status IN ('ready', 'deployed', 'offline')),
    CONSTRAINT uq_demo_team_org_code UNIQUE (organisation_id, team_code)
);

CREATE TABLE RESPONSE_TASKS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    disaster_event_id   VARCHAR2(64) REFERENCES DISASTER_EVENTS(id) ON DELETE SET NULL,
    assigned_team_id    VARCHAR2(64) REFERENCES RESPONSE_TEAMS(id) ON DELETE SET NULL,
    title               VARCHAR2(200) NOT NULL,
    description         CLOB NOT NULL,
    priority            VARCHAR2(24) NOT NULL CHECK (priority IN ('Urgent', 'High', 'Advisory')),
    status              VARCHAR2(24) DEFAULT 'proposed' NOT NULL CHECK (status IN ('proposed', 'approved', 'rejected', 'in_progress', 'completed')),
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE TASK_APPROVALS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    task_id             VARCHAR2(64) NOT NULL REFERENCES RESPONSE_TASKS(id) ON DELETE CASCADE,
    approved_by         VARCHAR2(64) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    decision            VARCHAR2(24) NOT NULL CHECK (decision IN ('approved', 'rejected')),
    rationale           VARCHAR2(500),
    decided_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE VERIFICATION_RECORDS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    task_id             VARCHAR2(64) REFERENCES RESPONSE_TASKS(id) ON DELETE SET NULL,
    verifier_type       VARCHAR2(32) NOT NULL,
    passed              NUMBER(1) NOT NULL CHECK (passed IN (0, 1)),
    confidence_pct      NUMBER(5, 2) NOT NULL,
    notes               CLOB NOT NULL,
    verified_at         TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE AGENT_RUNS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    disaster_event_id   VARCHAR2(64) REFERENCES DISASTER_EVENTS(id) ON DELETE SET NULL,
    trace_id            VARCHAR2(64) NOT NULL UNIQUE,
    status              VARCHAR2(32) NOT NULL,
    idempotency_key     VARCHAR2(128),
    current_stage       VARCHAR2(40) DEFAULT 'queued' NOT NULL,
    error_summary       VARCHAR2(500),
    cancelled_by        VARCHAR2(64) REFERENCES USERS(id) ON DELETE SET NULL,
    cancelled_at        TIMESTAMP WITH TIME ZONE,
    total_latency_ms    NUMBER(10) NOT NULL,
    started_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    completed_at        TIMESTAMP WITH TIME ZONE
);

CREATE UNIQUE INDEX uq_demo_runs_idempotency ON AGENT_RUNS(organisation_id, idempotency_key);

CREATE TABLE AGENT_EVENTS (
    id                  VARCHAR2(64) PRIMARY KEY,
    agent_run_id        VARCHAR2(64) NOT NULL REFERENCES AGENT_RUNS(id) ON DELETE CASCADE,
    agent_name          VARCHAR2(64) NOT NULL,
    step_order          NUMBER(3) NOT NULL,
    status              VARCHAR2(32) NOT NULL,
    output_summary      CLOB NOT NULL,
    confidence_pct      NUMBER(5, 2) NOT NULL,
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE AI_PROVIDER_LOGS (
    id                  VARCHAR2(64) PRIMARY KEY,
    agent_run_id        VARCHAR2(64) NOT NULL REFERENCES AGENT_RUNS(id) ON DELETE CASCADE,
    provider            VARCHAR2(32) NOT NULL CHECK (provider IN ('gemini', 'groq', 'openrouter', 'rule_engine')),
    model_name          VARCHAR2(80) NOT NULL,
    latency_ms          NUMBER(10) NOT NULL,
    retry_count         NUMBER(3) DEFAULT 0 NOT NULL,
    prompt_tokens       NUMBER(10) DEFAULT 0 NOT NULL,
    completion_tokens   NUMBER(10) DEFAULT 0 NOT NULL,
    status              VARCHAR2(24) NOT NULL,
    error_message       VARCHAR2(500),
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE AGENT_ARTIFACTS (
    id                  VARCHAR2(64) PRIMARY KEY,
    agent_run_id        VARCHAR2(64) NOT NULL REFERENCES AGENT_RUNS(id) ON DELETE CASCADE,
    artifact_type       VARCHAR2(48) NOT NULL,
    storage_uri         VARCHAR2(255),
    payload_json        CLOB NOT NULL,
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE AGENT_JOBS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    agent_run_id        VARCHAR2(64) NOT NULL REFERENCES AGENT_RUNS(id) ON DELETE CASCADE,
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
    CONSTRAINT uq_demo_jobs_org_idem UNIQUE (organisation_id, idempotency_key)
);

CREATE TABLE NOTIFICATIONS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    user_id             VARCHAR2(64) REFERENCES USERS(id) ON DELETE CASCADE,
    channel             VARCHAR2(24) NOT NULL CHECK (channel IN ('sms', 'push', 'email', 'demo_feed')),
    severity            VARCHAR2(24) NOT NULL,
    encrypted_payload   CLOB NOT NULL,
    delivery_status     VARCHAR2(24) DEFAULT 'synthetic_logged' NOT NULL,
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE AUDIT_LOGS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    actor_id            VARCHAR2(64) NOT NULL,
    actor_role          VARCHAR2(32) NOT NULL,
    action_text         VARCHAR2(255) NOT NULL,
    resource_type       VARCHAR2(64),
    resource_id         VARCHAR2(64),
    outcome             VARCHAR2(32) NOT NULL,
    request_id          VARCHAR2(64),
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE OUTBOX_EVENTS (
    id                  VARCHAR2(64) PRIMARY KEY,
    organisation_id     VARCHAR2(64) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    event_topic         VARCHAR2(80) NOT NULL,
    payload_json        CLOB NOT NULL,
    status              VARCHAR2(24) DEFAULT 'pending' NOT NULL CHECK (status IN ('pending', 'dispatched', 'failed')),
    attempts            NUMBER(4) DEFAULT 0 NOT NULL,
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    dispatched_at       TIMESTAMP WITH TIME ZONE
);
