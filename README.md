# RescueMesh AI

**Intelligence Before Impact. Coordination When It Matters.**

RescueMesh AI is a disaster intelligence, early-warning, resident preparedness, and emergency response coordination platform built as a modular-monolith Rust workspace paired with a React + TypeScript + Vite frontend.

## Workspace Layout

- `apps/web/` — React + TypeScript + Vite + Tailwind CSS + React Router + TanStack Query + MapLibre GL JS frontend integrating all Stitch Design System tokens and screens
- `apps/api/` — Rust + Axum + Tokio REST API (`/health/live`, `/health/ready`, `/api/v1/*`, `/api/v1/openapi.json`)
- `apps/worker/` — Rust + Tokio background worker for telemetry freshness and verification cycles
- `crates/` — Modular domain boundaries (`domain`, `database`, `identity`, `cryptography`, `security`, `weather`, `geospatial`, `evidence`, `preparedness`, `coordination`, `verification`, `orchestration`, `ai_gateway`, `notifications`, `telemetry`)
- `migrations/oracle/` — Version-controlled Oracle SQL migrations
- `infrastructure/` — Cloudflare (`cloudflare/`) and Oracle Cloud (`oci/`) hosting configurations
- `docs/` — [ARCHITECTURE.md](docs/ARCHITECTURE.md) and [DEVELOPMENT.md](docs/DEVELOPMENT.md)
- `tests/`, `scripts/`, `.github/workflows/` — Verification scripts, integration docs, and CI pipelines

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
- **Database Isolation:** Configured via dedicated `DEMO_ORACLE_*` connection variables (`migrations/oracle_demo/001_demo_schema.sql` and `002_demo_seed_fixtures.sql`). When `DEMO_ORACLE_*` is unset in local development/CI, the API runs an isolated in-memory visitor sandbox store (`DemoSandboxRepository`) that explicitly rejects non-demo (`!demo-*`) organisations. Demo tables are never created inside production schemas.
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

See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) to get started.
