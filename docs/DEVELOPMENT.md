# Development Setup

## Prerequisites
- Rust stable toolchain (or Docker with `rust:1-bookworm`)
- Node.js 22+ and npm
- Optional for live DB testing: Oracle Instant Client + mTLS wallet (`TNS_ADMIN`)

## 1. Environment Configuration
Copy `.env.example` to `.env` at repository root and `apps/web/.env.example` to `apps/web/.env`.
If Oracle credentials are omitted, `rescuemesh-api` starts cleanly in development mode:
- `GET /health/live` returns `200 OK`
- `GET /health/ready` returns `503 Service Unavailable` reporting `oracle_db.status = "unconfigured"`

## 2. Run Locally
- Frontend (`apps/web`): `.\scripts\dev-web.ps1` (Vite dev server on `http://localhost:5173`, proxying `/api` and `/health` to `127.0.0.1:8080`)
- Backend (`apps/api`): `.\scripts\dev-api.ps1`
- Worker (`apps/worker`): `cargo run --bin rescuemesh-worker`

## 3. Verification
- Backend: `cargo fmt --check`, `cargo check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
- Frontend: `cd apps/web && npm ci && npm run lint && npm run build`
