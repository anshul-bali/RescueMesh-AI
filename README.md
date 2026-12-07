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

See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) to get started.
