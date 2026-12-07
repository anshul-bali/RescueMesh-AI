-- RescueMesh AI — Comprehensive Oracle Autonomous AI Database Schema (001_initial_schema.sql)
-- Sole relational production database. All timestamps stored in UTC (TIMESTAMP WITH TIME ZONE).
-- Oracle Transparent Data Encryption (TDE) is enforced by Oracle Autonomous AI Database at rest.

-- ============================================================================
-- SYSTEM: MIGRATION TRACKING
-- ============================================================================
CREATE TABLE SCHEMA_MIGRATIONS (
    version         VARCHAR2(64) PRIMARY KEY,
    checksum        VARCHAR2(128) NOT NULL,
    applied_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

-- ============================================================================
-- IDENTITY & ACCESS CONTROL
-- ============================================================================
CREATE TABLE ORGANISATIONS (
    id              VARCHAR2(36) PRIMARY KEY,
    slug            VARCHAR2(80) NOT NULL UNIQUE,
    name            VARCHAR2(160) NOT NULL,
    org_type        VARCHAR2(48) NOT NULL,
    is_active       NUMBER(1) DEFAULT 1 NOT NULL CHECK (is_active IN (0, 1)),
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    updated_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE USERS (
    id                      VARCHAR2(36) PRIMARY KEY,
    email                   VARCHAR2(255) NOT NULL UNIQUE,
    pending_email           VARCHAR2(255),
    email_verified          NUMBER(1) DEFAULT 0 NOT NULL CHECK (email_verified IN (0, 1)),
    password_hash           VARCHAR2(255) NOT NULL,
    full_name               VARCHAR2(160) NOT NULL,
    primary_role            VARCHAR2(32) NOT NULL CHECK (primary_role IN (
                                'resident', 'coordinator', 'administrator',
                                'demo_resident', 'demo_coordinator', 'demo_administrator'
                            )),
    -- AES-256-GCM envelope-encrypted JSON blobs (key_version, wrapped_dek, nonces, ciphertext)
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
    id              VARCHAR2(36) PRIMARY KEY,
    organisation_id VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    user_id         VARCHAR2(36) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    org_role        VARCHAR2(32) NOT NULL CHECK (org_role IN (
                        'resident', 'coordinator', 'administrator',
                        'demo_resident', 'demo_coordinator', 'demo_administrator'
                    )),
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    CONSTRAINT uq_org_member UNIQUE (organisation_id, user_id)
);

CREATE INDEX idx_org_members_user ON ORGANISATION_MEMBERS(user_id);

CREATE TABLE ROLES (
    id              VARCHAR2(36) PRIMARY KEY,
    name            VARCHAR2(32) NOT NULL UNIQUE,
    description     VARCHAR2(255) NOT NULL,
    is_demo         NUMBER(1) DEFAULT 0 NOT NULL CHECK (is_demo IN (0, 1)),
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
    CONSTRAINT pk_role_permissions PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE USER_ROLES (
    id              VARCHAR2(36) PRIMARY KEY,
    user_id         VARCHAR2(36) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    role_id         VARCHAR2(36) NOT NULL REFERENCES ROLES(id) ON DELETE CASCADE,
    organisation_id VARCHAR2(36) REFERENCES ORGANISATIONS(id) ON DELETE CASCADE,
    granted_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    CONSTRAINT uq_user_role_org UNIQUE (user_id, role_id, organisation_id)
);

CREATE TABLE SESSIONS (
    id              VARCHAR2(36) PRIMARY KEY,
    user_id         VARCHAR2(36) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    organisation_id VARCHAR2(36) REFERENCES ORGANISATIONS(id) ON DELETE SET NULL,
    token_hash      VARCHAR2(128) NOT NULL UNIQUE,
    csrf_secret     VARCHAR2(128) NOT NULL,
    user_agent      VARCHAR2(255),
    ip_prefix       VARCHAR2(64),
    expires_at      TIMESTAMP WITH TIME ZONE NOT NULL,
    last_seen_at    TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    revoked_at      TIMESTAMP WITH TIME ZONE,
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_sessions_user ON SESSIONS(user_id);
CREATE INDEX idx_sessions_expires ON SESSIONS(expires_at);

CREATE TABLE MFA_CREDENTIALS (
    id                  VARCHAR2(36) PRIMARY KEY,
    user_id             VARCHAR2(36) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    credential_type     VARCHAR2(24) NOT NULL CHECK (credential_type IN ('totp', 'webauthn')),
    label               VARCHAR2(120) NOT NULL,
    encrypted_secret    CLOB NOT NULL,
    webauthn_cred_id    VARCHAR2(255),
    sign_count          NUMBER(10) DEFAULT 0 NOT NULL,
    verified            NUMBER(1) DEFAULT 0 NOT NULL CHECK (verified IN (0, 1)),
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    last_used_at        TIMESTAMP WITH TIME ZONE
);

CREATE INDEX idx_mfa_user ON MFA_CREDENTIALS(user_id);

CREATE TABLE RECOVERY_CODES (
    id              VARCHAR2(36) PRIMARY KEY,
    user_id         VARCHAR2(36) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    code_hash       VARCHAR2(128) NOT NULL,
    used_at         TIMESTAMP WITH TIME ZONE,
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_recovery_user ON RECOVERY_CODES(user_id);

CREATE TABLE AUTH_TOKENS (
    id              VARCHAR2(36) PRIMARY KEY,
    user_id         VARCHAR2(36) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    purpose         VARCHAR2(32) NOT NULL CHECK (purpose IN ('email_verify', 'password_reset', 'email_change', 'webauthn_challenge')),
    token_hash      VARCHAR2(128) NOT NULL UNIQUE,
    target_value    VARCHAR2(255),
    expires_at      TIMESTAMP WITH TIME ZONE NOT NULL,
    consumed_at     TIMESTAMP WITH TIME ZONE,
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_auth_tokens_user ON AUTH_TOKENS(user_id, purpose);

CREATE TABLE AUTH_EVENTS (
    id              VARCHAR2(36) PRIMARY KEY,
    user_id         VARCHAR2(36) REFERENCES USERS(id) ON DELETE SET NULL,
    organisation_id VARCHAR2(36) REFERENCES ORGANISATIONS(id) ON DELETE SET NULL,
    event_type      VARCHAR2(48) NOT NULL,
    outcome         VARCHAR2(24) NOT NULL CHECK (outcome IN ('success', 'failure', 'blocked')),
    ip_prefix       VARCHAR2(64),
    detail          VARCHAR2(255),
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_auth_events_created ON AUTH_EVENTS(created_at DESC);

-- ============================================================================
-- DISASTER INTELLIGENCE
-- ============================================================================
CREATE TABLE DISASTER_EVENTS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    code                VARCHAR2(32) NOT NULL UNIQUE,
    title               VARCHAR2(255) NOT NULL,
    hazard_type         VARCHAR2(48) NOT NULL,
    sector              VARCHAR2(120) NOT NULL,
    severity            VARCHAR2(24) NOT NULL CHECK (severity IN ('Critical', 'High', 'Advisory')),
    status              VARCHAR2(24) DEFAULT 'active' NOT NULL CHECK (status IN ('active', 'monitoring', 'resolved')),
    is_synthetic        NUMBER(1) DEFAULT 0 NOT NULL CHECK (is_synthetic IN (0, 1)),
    started_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_disaster_org_sev ON DISASTER_EVENTS(organisation_id, severity);

CREATE TABLE WEATHER_OBSERVATIONS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    station_code        VARCHAR2(48) NOT NULL,
    sector              VARCHAR2(120) NOT NULL,
    rainfall_mm_hr      NUMBER(7, 2) NOT NULL,
    temperature_c       NUMBER(5, 2) NOT NULL,
    wind_kmh            NUMBER(6, 2) NOT NULL,
    wind_direction      VARCHAR2(16) NOT NULL,
    observed_at         TIMESTAMP WITH TIME ZONE NOT NULL
);

CREATE TABLE SENSOR_READINGS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    disaster_event_id   VARCHAR2(36) REFERENCES DISASTER_EVENTS(id) ON DELETE SET NULL,
    sensor_code         VARCHAR2(48) NOT NULL,
    metric_name         VARCHAR2(64) NOT NULL,
    metric_value        NUMBER(10, 3) NOT NULL,
    unit                VARCHAR2(24) NOT NULL,
    recorded_at         TIMESTAMP WITH TIME ZONE NOT NULL
);

CREATE TABLE RISK_ZONES (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    disaster_event_id   VARCHAR2(36) REFERENCES DISASTER_EVENTS(id) ON DELETE CASCADE,
    zone_code           VARCHAR2(48) NOT NULL,
    sector              VARCHAR2(120) NOT NULL,
    severity            VARCHAR2(24) NOT NULL CHECK (severity IN ('Critical', 'High', 'Advisory')),
    geojson_boundary    CLOB NOT NULL,
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE EVIDENCE_SOURCES (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    source_code         VARCHAR2(48) NOT NULL UNIQUE,
    source_type         VARCHAR2(48) NOT NULL,
    trust_weight        NUMBER(4, 3) DEFAULT 0.900 NOT NULL,
    last_synced_at      TIMESTAMP WITH TIME ZONE
);

CREATE TABLE EVIDENCE_RECORDS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    disaster_event_id   VARCHAR2(36) NOT NULL REFERENCES DISASTER_EVENTS(id) ON DELETE CASCADE,
    source_id           VARCHAR2(36) NOT NULL REFERENCES EVIDENCE_SOURCES(id),
    summary             CLOB NOT NULL,
    confidence_pct      NUMBER(5, 2) NOT NULL,
    observed_at         TIMESTAMP WITH TIME ZONE NOT NULL
);

CREATE TABLE EMERGENCY_ALERTS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    disaster_event_id   VARCHAR2(36) NOT NULL REFERENCES DISASTER_EVENTS(id) ON DELETE CASCADE,
    title               VARCHAR2(200) NOT NULL,
    body                CLOB NOT NULL,
    severity            VARCHAR2(24) NOT NULL CHECK (severity IN ('Critical', 'High', 'Advisory')),
    issued_by           VARCHAR2(36) REFERENCES USERS(id),
    issued_at           TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    expires_at          TIMESTAMP WITH TIME ZONE
);

-- ============================================================================
-- EMERGENCY OPERATIONS
-- ============================================================================
CREATE TABLE SHELTERS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    code                VARCHAR2(32) NOT NULL UNIQUE,
    name                VARCHAR2(160) NOT NULL,
    sector              VARCHAR2(80) NOT NULL,
    latitude            NUMBER(9, 6) NOT NULL,
    longitude           NUMBER(9, 6) NOT NULL,
    available_beds      NUMBER(6) NOT NULL,
    total_beds          NUMBER(6) NOT NULL,
    accessibility_notes VARCHAR2(255),
    status              VARCHAR2(24) NOT NULL CHECK (status IN ('Open', 'Full', 'Standby')),
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE PREPAREDNESS_PLANS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    user_id             VARCHAR2(36) NOT NULL REFERENCES USERS(id) ON DELETE CASCADE,
    household_size      NUMBER(3) DEFAULT 1 NOT NULL,
    checklist_json      CLOB NOT NULL,
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE ASSISTANCE_REQUESTS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    user_id             VARCHAR2(36) NOT NULL REFERENCES USERS(id),
    assistance_type     VARCHAR2(120) NOT NULL,
    -- Sensitive household/medical/location payload encrypted with AES-256-GCM
    encrypted_details   CLOB NOT NULL,
    status              VARCHAR2(24) DEFAULT 'queued' NOT NULL CHECK (status IN ('queued', 'assigned', 'completed', 'cancelled')),
    assigned_unit       VARCHAR2(64),
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_assist_org_status ON ASSISTANCE_REQUESTS(organisation_id, status);

CREATE TABLE EMERGENCY_RESOURCES (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    resource_code       VARCHAR2(48) NOT NULL UNIQUE,
    resource_type       VARCHAR2(64) NOT NULL,
    quantity_available  NUMBER(8) NOT NULL,
    location_sector     VARCHAR2(80) NOT NULL,
    status              VARCHAR2(24) NOT NULL
);

CREATE TABLE RESPONSE_TEAMS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    team_code           VARCHAR2(48) NOT NULL UNIQUE,
    team_name           VARCHAR2(120) NOT NULL,
    capability          VARCHAR2(80) NOT NULL,
    readiness_status    VARCHAR2(24) NOT NULL CHECK (readiness_status IN ('ready', 'deployed', 'offline'))
);

CREATE TABLE RESPONSE_TASKS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    disaster_event_id   VARCHAR2(36) REFERENCES DISASTER_EVENTS(id) ON DELETE SET NULL,
    assigned_team_id    VARCHAR2(36) REFERENCES RESPONSE_TEAMS(id) ON DELETE SET NULL,
    title               VARCHAR2(200) NOT NULL,
    description         CLOB NOT NULL,
    priority            VARCHAR2(24) NOT NULL CHECK (priority IN ('Urgent', 'High', 'Advisory')),
    status              VARCHAR2(24) DEFAULT 'proposed' NOT NULL CHECK (status IN ('proposed', 'approved', 'rejected', 'in_progress', 'completed')),
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE TASK_APPROVALS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    task_id             VARCHAR2(36) NOT NULL REFERENCES RESPONSE_TASKS(id) ON DELETE CASCADE,
    approved_by         VARCHAR2(36) NOT NULL REFERENCES USERS(id),
    decision            VARCHAR2(24) NOT NULL CHECK (decision IN ('approved', 'rejected')),
    rationale           VARCHAR2(500),
    decided_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE VERIFICATION_RECORDS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    task_id             VARCHAR2(36) REFERENCES RESPONSE_TASKS(id) ON DELETE SET NULL,
    verifier_type       VARCHAR2(32) NOT NULL,
    passed              NUMBER(1) NOT NULL CHECK (passed IN (0, 1)),
    confidence_pct      NUMBER(5, 2) NOT NULL,
    notes               CLOB NOT NULL,
    verified_at         TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

-- ============================================================================
-- MULTI-AGENT AI PIPELINE
-- ============================================================================
CREATE TABLE AGENT_RUNS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    disaster_event_id   VARCHAR2(36) REFERENCES DISASTER_EVENTS(id) ON DELETE SET NULL,
    trace_id            VARCHAR2(64) NOT NULL UNIQUE,
    status              VARCHAR2(24) NOT NULL,
    total_latency_ms    NUMBER(10) NOT NULL,
    started_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    completed_at        TIMESTAMP WITH TIME ZONE
);

CREATE TABLE AGENT_EVENTS (
    id                  VARCHAR2(36) PRIMARY KEY,
    agent_run_id        VARCHAR2(36) NOT NULL REFERENCES AGENT_RUNS(id) ON DELETE CASCADE,
    agent_name          VARCHAR2(64) NOT NULL,
    step_order          NUMBER(3) NOT NULL,
    status              VARCHAR2(32) NOT NULL,
    output_summary      CLOB NOT NULL,
    confidence_pct      NUMBER(5, 2) NOT NULL,
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE AI_PROVIDER_LOGS (
    id                  VARCHAR2(36) PRIMARY KEY,
    agent_run_id        VARCHAR2(36) NOT NULL REFERENCES AGENT_RUNS(id) ON DELETE CASCADE,
    provider            VARCHAR2(32) NOT NULL CHECK (provider IN ('gemini', 'groq', 'openrouter', 'rule_engine')),
    model_name          VARCHAR2(80) NOT NULL,
    latency_ms          NUMBER(10) NOT NULL,
    retry_count         NUMBER(3) DEFAULT 0 NOT NULL,
    status              VARCHAR2(24) NOT NULL,
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE AGENT_ARTIFACTS (
    id                  VARCHAR2(36) PRIMARY KEY,
    agent_run_id        VARCHAR2(36) NOT NULL REFERENCES AGENT_RUNS(id) ON DELETE CASCADE,
    artifact_type       VARCHAR2(48) NOT NULL,
    storage_uri         VARCHAR2(255),
    payload_json        CLOB NOT NULL,
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

-- ============================================================================
-- SYSTEM, AUDIT & OUTBOX
-- ============================================================================
CREATE TABLE NOTIFICATIONS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    user_id             VARCHAR2(36) REFERENCES USERS(id) ON DELETE CASCADE,
    channel             VARCHAR2(24) NOT NULL CHECK (channel IN ('sms', 'push', 'email')),
    severity            VARCHAR2(24) NOT NULL,
    encrypted_payload   CLOB NOT NULL,
    delivery_status     VARCHAR2(24) DEFAULT 'pending' NOT NULL,
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE AUDIT_LOGS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) REFERENCES ORGANISATIONS(id) ON DELETE SET NULL,
    actor_id            VARCHAR2(64) NOT NULL,
    actor_role          VARCHAR2(32) NOT NULL,
    action_text         VARCHAR2(255) NOT NULL,
    resource_type       VARCHAR2(64),
    resource_id         VARCHAR2(64),
    outcome             VARCHAR2(32) NOT NULL,
    request_id          VARCHAR2(64),
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_audit_logs_org_created ON AUDIT_LOGS(organisation_id, created_at DESC);

CREATE TABLE OUTBOX_EVENTS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) REFERENCES ORGANISATIONS(id) ON DELETE SET NULL,
    event_topic         VARCHAR2(80) NOT NULL,
    payload_json        CLOB NOT NULL,
    status              VARCHAR2(24) DEFAULT 'pending' NOT NULL CHECK (status IN ('pending', 'dispatched', 'failed')),
    attempts            NUMBER(4) DEFAULT 0 NOT NULL,
    created_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    dispatched_at       TIMESTAMP WITH TIME ZONE
);

CREATE TABLE SIMULATION_RUNS (
    id                  VARCHAR2(36) PRIMARY KEY,
    organisation_id     VARCHAR2(36) NOT NULL REFERENCES ORGANISATIONS(id),
    scenario_name       VARCHAR2(160) NOT NULL,
    parameters_json     CLOB NOT NULL,
    started_by          VARCHAR2(36) REFERENCES USERS(id),
    started_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);
