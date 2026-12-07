-- RescueMesh AI — Oracle Autonomous AI Database Schema (001_initial_schema.sql)

CREATE TABLE rm_users (
    id              VARCHAR2(36) PRIMARY KEY,
    email           VARCHAR2(255) NOT NULL UNIQUE,
    password_hash   VARCHAR2(255) NOT NULL,
    full_name       VARCHAR2(160) NOT NULL,
    role            VARCHAR2(32)  NOT NULL CHECK (role IN ('resident', 'coordinator', 'admin')),
    is_active       NUMBER(1)     DEFAULT 1 NOT NULL CHECK (is_active IN (0, 1)),
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL,
    updated_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE rm_sessions (
    id              VARCHAR2(36) PRIMARY KEY,
    user_id         VARCHAR2(36) NOT NULL REFERENCES rm_users(id) ON DELETE CASCADE,
    token_jti       VARCHAR2(64) NOT NULL UNIQUE,
    expires_at      TIMESTAMP WITH TIME ZONE NOT NULL,
    revoked         NUMBER(1) DEFAULT 0 NOT NULL CHECK (revoked IN (0, 1)),
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_rm_sessions_user ON rm_sessions(user_id);

CREATE TABLE rm_incidents (
    id                  VARCHAR2(32) PRIMARY KEY,
    title               VARCHAR2(255) NOT NULL,
    sector              VARCHAR2(120) NOT NULL,
    severity            VARCHAR2(32)  NOT NULL CHECK (severity IN ('Critical', 'High', 'Advisory')),
    assigned_team       VARCHAR2(120) NOT NULL,
    verification_label  VARCHAR2(64)  NOT NULL,
    confidence_pct      NUMBER(3)     NOT NULL,
    water_level_m       NUMBER(6, 2)  NOT NULL,
    rainfall_mm_hr      NUMBER(5)     NOT NULL,
    evidence_summary    CLOB          NOT NULL,
    is_demo             NUMBER(1)     DEFAULT 1 NOT NULL CHECK (is_demo IN (0, 1)),
    updated_at          TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE rm_shelters (
    id              VARCHAR2(32) PRIMARY KEY,
    name            VARCHAR2(160) NOT NULL,
    sector          VARCHAR2(80)  NOT NULL,
    distance_km     NUMBER(5, 2)  NOT NULL,
    available_beds  NUMBER(5)     NOT NULL,
    total_beds      NUMBER(5)     NOT NULL,
    accessibility   VARCHAR2(120) NOT NULL,
    status          VARCHAR2(32)  NOT NULL CHECK (status IN ('Open', 'Full', 'Standby'))
);

CREATE TABLE rm_agent_proposals (
    id              VARCHAR2(32) PRIMARY KEY,
    incident_id     VARCHAR2(32) REFERENCES rm_incidents(id),
    title           VARCHAR2(200) NOT NULL,
    agent_label     VARCHAR2(120) NOT NULL,
    confidence_pct  NUMBER(3)     NOT NULL,
    urgency         VARCHAR2(32)  NOT NULL CHECK (urgency IN ('Urgent', 'High', 'Advisory')),
    description     CLOB          NOT NULL,
    action_label    VARCHAR2(64)  NOT NULL,
    status          VARCHAR2(32)  DEFAULT 'pending' NOT NULL CHECK (status IN ('pending', 'approved', 'rejected')),
    decided_by      VARCHAR2(36)  REFERENCES rm_users(id),
    decided_at      TIMESTAMP WITH TIME ZONE,
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE rm_assistance_requests (
    id              VARCHAR2(36) PRIMARY KEY,
    user_id         VARCHAR2(36) REFERENCES rm_users(id),
    assistance_type VARCHAR2(120) NOT NULL,
    household_notes CLOB,
    status          VARCHAR2(32) DEFAULT 'queued' NOT NULL CHECK (status IN ('queued', 'assigned', 'completed')),
    assigned_unit   VARCHAR2(64),
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE TABLE rm_audit_logs (
    id              VARCHAR2(36) PRIMARY KEY,
    actor_id        VARCHAR2(64) NOT NULL,
    actor_role      VARCHAR2(32) NOT NULL,
    action_text     VARCHAR2(255) NOT NULL,
    outcome         VARCHAR2(32) NOT NULL,
    created_at      TIMESTAMP WITH TIME ZONE DEFAULT SYSTIMESTAMP NOT NULL
);

CREATE INDEX idx_rm_audit_created ON rm_audit_logs(created_at DESC);
