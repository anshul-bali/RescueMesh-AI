# RescueMesh AI

**Intelligence Before Impact. Coordination When It Matters.**

RescueMesh AI is an end-to-end disaster intelligence, early-warning, resident preparedness, and emergency response coordination platform built as a security-first Rust modular monolith (`Axum` + `Tokio` + `Oracle Autonomous AI Database`) paired with a `React` + `TypeScript` + `Vite` + `TanStack Query` + `MapLibre GL JS` frontend.

---

## Core Architecture & Capabilities

### 1. Disaster Intelligence Ingestion (`crates/weather`, `crates/evidence`)
- Modular async connectors for **Open-Meteo**, **GDACS**, **NOAA / NWS** alerts, **USGS Water** river gauges, **OpenStreetMap Overpass**, and authenticated organisation **IoT telemetry sensors**.
- Normalizes observations into typed domain records with source URL, observation & ingestion timestamps, geographic scope, measurement units, data quality state (`valid`, `stale`, `contradictory`, `missing_data`, `unavailable_upstream`, `synthetic`), verification state, and SHA-256 content checksums.
- Handles unavailable upstream providers and contradictory sources explicitly without fabricating live sensor readings.

### 2. Four-Agent AI Orchestration (`crates/orchestration`, `crates/ai_gateway`)
- **Evidence Agent (`crates/evidence`)** — Validates provenance, detects stale or conflicting reports, and produces structured confidence-scored summaries.
- **Preparedness Agent (`crates/preparedness`)** — Generates evidence-linked safety checklists, highlights vulnerable populations, communicates uncertainty, and never fabricates official evacuation orders.
- **Coordination Agent (`crates/coordination`)** — Triages queued assistance requests, inspects response team readiness and shelter/resource inventories, detects conflicts, and proposes tasks behind mandatory human approval gates.
- **Verification Agent (`crates/verification`)** — Audits completed task notes, approvals, and evidence attribution, assigning `Verified`, `Unresolved`, or `Failed` outcomes with follow-up recommendations.
- Multi-provider **AI Gateway** (`Gemini`, `Groq`, `OpenRouter` + deterministic rule-engine fallback) with per-provider circuit breakers, PII redaction before prompts, and JSON schema validation.
- Oracle-backed `AGENT_RUNS`, `AGENT_JOBS` retry/dead-letter queue, `AGENT_EVENTS`, `AI_PROVIDER_LOGS`, and `OUTBOX_EVENTS` transactional outbox.

### 3. Identity, Encryption & RBAC (`crates/identity`, `crates/security`, `crates/cryptography`)
- Password hashing via **Argon2id**, per-field **AES-256-GCM** envelope encryption with versioned key rotation for sensitive PII/medical/location records, short-lived **`HttpOnly`** session cookies + CSRF validation, TOTP MFA with hashed recovery codes, WebAuthn/Passkey support, and lockout rate limiting.
- Strict organisation-scoped tenancy and backend-enforced RBAC across `Resident`, `Coordinator`, and `Administrator` roles (plus sandboxed `Demo*` roles).

### 4. Role Portals & Geospatial Interface (`apps/web`)
- **Public Landing & Status** (`/`, `/status`) — Live readiness, REST OpenAPI reference, and public Explore Demo entry.
- **Geospatial Map** (`/map`) — Interactive `MapLibre GL JS` view of risk zone overlays, shelters, active incidents, weather feeds, and severity filters.
- **Resident Portal** (`/resident`) — Emergency alerts, encrypted profile/location preferences, household preparedness checklist, and assistance requests.
- **Coordinator Command Centre** (`/coordinator`) & **AI Operations** (`/ai-operations`) — Incident triage, human task approvals/rejections, shelter/team/resource operations, verification workflows, live agent event graphs, and provider latency telemetry.
- **Administrator Console** (`/admin`) — Organisation members, role assignments, data source health, audit logs, auth security events, and AI gateway circuit health.

---

## Workspace Layout

- `apps/api/` — Rust `Axum` REST API (`/health/live`, `/health/ready`, `/api/v1/*`, `/api/v1/openapi.json`) and isolated demo orchestration routes
- `apps/worker/` — `Tokio` background worker for telemetry polling and verification cycles
- `apps/web/` — `React 19` + `TypeScript` + `Vite` + `Tailwind CSS` + `TanStack Query` + `MapLibre GL JS` frontend
- `crates/` — Modular Rust crates: `domain`, `database`, `identity`, `cryptography`, `security`, `weather`, `geospatial`, `evidence`, `preparedness`, `coordination`, `verification`, `orchestration`, `ai_gateway`, `notifications`, `telemetry`
- `migrations/oracle/` — Version-controlled Oracle SQL migrations for the operational database (`001`–`003`)
- `migrations/oracle_demo/` — Dedicated isolated Oracle SQL schema & synthetic fixture seeds for the separate demonstration database (`001_demo_schema.sql`, `002_demo_seed_fixtures.sql`)
- `infrastructure/` — Oracle Cloud (`oci/`) and Cloudflare (`cloudflare/`) deployment templates (example configs only; zero secrets)
- `docs/` — [ARCHITECTURE.md](docs/ARCHITECTURE.md) and [DEVELOPMENT.md](docs/DEVELOPMENT.md)
- `.github/workflows/` — Automated GitHub Actions CI (`rust-workspace` and `web-app`)

---

## Explore Demo

> **Public Deployment Status:** Local and staging verification completed; a live public demonstration URL will be published here once the dedicated Demo Oracle Autonomous Database (`DEMO_ORACLE_*`), Cloudflare Tunnel, and public domain are provisioned and tested.

Navigate to `/demo` (**Explore Demo**) to evaluate RescueMesh AI safely inside a per-visitor isolated sandbox (`demo-v-*`) without registration or personal data.

### Demo Roles

| Role | Demo Identity | Workspace Access |
|---|---|---|
| Resident Demo | `resident@demo.rescuemesh.ai` | Resident Portal (`/resident`), Disaster Map (`/map`), System Status (`/status`) |
| Emergency Coordinator Demo | `coordinator@demo.rescuemesh.ai` | Command Centre (`/coordinator`), AI Operations (`/ai-operations`), Disaster Map (`/map`), Resident Portal (`/resident`) |
| Administrator Demo | `admin@demo.rescuemesh.ai` | Admin Console (`/admin`), plus all Coordinator & Resident evaluation views |

### Login Method
- **One-Click Restricted Demo Access (Recommended):** Select any role card on `/demo` (or under **Demo Accounts** on `/auth`). The Rust backend (`POST /api/v1/demo/session`) issues a short-lived `HttpOnly` cookie session (`rm_demo_*`, default `45` minute TTL) bound strictly to your visitor sandbox (`demo-v-*`). Switching roles keeps your sandbox intact so you can execute multi-role workflows end-to-end.
- **Seeded Demo Password Login (Optional):** Disabled unless `DEMO_ACCOUNT_PASSWORD` is configured in the server environment. Strictly rate-limited and routed solely into demo isolation (`@demo.rescuemesh.ai` identities never exist in production tables).

### Demonstration Restrictions & Isolation
- **Database Isolation:** Configured via dedicated `DEMO_ORACLE_*` connection variables (`migrations/oracle_demo/001_demo_schema.sql` and `002_demo_seed_fixtures.sql`). When `DEMO_ORACLE_*` is unset in local development/CI, the API runs an isolated in-memory visitor sandbox store (`DemoSandboxRepository`) that explicitly rejects non-demo (`!demo-*`) organisations. Demo tables are never created inside production schemas and never fall back to production `ORACLE_*` credentials.
- **Zero Production Access:** Demo identities cannot read production PII, real assistance requests, production member lists, real emergency notification channels, or external upstream ingestion (`POST /api/v1/intelligence/ingest` returns `403`).
- **Deterministic AI Mode:** `DEMO_ALLOW_LIVE_AI` defaults to `false` so demo scenario runs execute deterministically without incurring external Gemini, Groq, or OpenRouter API charges.
- **Abuse Controls:** IP-based session rate limiting (`DEMO_RATE_LIMIT_PER_MIN`), per-session action quotas (`DEMO_MAX_ACTIONS_PER_SESSION`), concurrent sandbox caps, and automatic background TTL expiration cleanup (`60s` sweep).

### Resettable 8-Step Scenario Walkthrough
On `/demo`, visitors can step through or reset (`POST /api/v1/demo/scenario/reset`) an executable synthetic flood response workflow:
1. **Synthetic Rainfall Escalates** — Records `68.5 mm/hr` rainfall and Sector 7 river gauge `4.92 m` telemetry.
2. **Evidence Agent Validates Observations** — Reconciles checksums, provenance, and freshness in `AGENT_RUNS`.
3. **Preparedness Agent Generates Recommendations** — Creates household preparedness guidance and an informational advisory alert with explicit uncertainty boundaries.
4. **Simulated Resident Requests Assistance** — Requires `demo_resident`; submits a synthetic evacuation request under `resident@demo.rescuemesh.ai`.
5. **Coordination Agent Proposes Response Tasks** — Requires `demo_coordinator` (or admin); generates a human-gated task proposal paused at `awaiting_human_approval`.
6. **Demo Coordinator Approves Task** — Enforces coordinator RBAC (`403` for resident) and records approval in `TASK_APPROVALS`.
7. **Simulated Response Team Completes Task** — Records completion by synthetic unit `SW-B4` after coordinator approval.
8. **Verification Agent Validates Outcome** — Verifies completion notes and evidence attribution, marking the task `Verified`.

---

## Local Development & Verification

### 1. Environment Setup
```powershell
Copy-Item .env.example .env
Copy-Item apps/web/.env.example apps/web/.env
```
If Oracle Autonomous Database variables (`ORACLE_*` / `DEMO_ORACLE_*`) are omitted in development, `rescuemesh-api` starts in development mode and runs `/demo` using the isolated `DemoSandboxRepository`.

### 2. Run Verification Suites
- **Rust Backend & Agents:**
  ```bash
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```
- **Frontend (`apps/web`):**
  ```bash
  cd apps/web
  npm ci
  npm test
  npm run lint
  npm run build
  ```

See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for additional setup details.
