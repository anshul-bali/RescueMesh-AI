# RescueMesh AI — Architecture Plan & Driver Evaluation

## 1. Architectural Style: Modular Monolith

RescueMesh AI is structured as a Rust Cargo workspace modular monolith paired with a React + TypeScript + Vite SPA (`apps/web`):

- **`apps/api`:** Axum + Tokio HTTP server exposing `/health/live`, `/health/ready`, `/api/v1/*`, `/api/v1/openapi.json`, request correlation IDs (`x-request-id`), structured JSON error responses, CORS, and graceful shutdown.
- **`apps/worker`:** Tokio background worker supervising periodic telemetry freshness checks, preparedness digests, and verification sweeps.
- **`crates/*`:** Strongly typed domain boundaries (`domain`, `database`, `identity`, `cryptography`, `security`, `weather`, `geospatial`, `evidence`, `preparedness`, `coordination`, `verification`, `orchestration`, `ai_gateway`, `notifications`, `telemetry`) designed for future service extraction without premature distributed complexity.

## 2. Oracle Database Driver Evaluation & Trade-off

| Driver | Status | Oracle Versions | TLS / mTLS Wallet | Async Support | Decision |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`oracledb` (`oracle/rust-oracledb`)** | Official, **Beta/Preview** (`26.0.0-beta.x`) | 19c, 21c, 26ai | Pure-Rust thin TLS | Evolving beta API, requires Rust >= 1.89 | Deferred until GA |
| **`oracle` (`kubo/rust-oracle` `0.6.x`)** | Mature, widely deployed | 19c, 21c, 23ai, Autonomous AI DB | Full ODPI-C + `TNS_ADMIN` mTLS Wallet (`cwallet.sso`) | Synchronous FFI offloaded via `tokio::task::spawn_blocking` | **Selected** |

**Mitigation:** All SQL access is encapsulated behind repository traits in `crates/database` so migrating from `oracle` (`0.6`) to official `oracledb` once GA requires changes only inside `crates/database`.

## 3. Hosting & Edge Security Topology

- **Frontend:** `apps/web` deployed to Cloudflare Pages / Workers Static Assets behind Cloudflare WAF, Turnstile, and TLS 1.3.
- **Backend & Worker:** Native Rust containers (`apps/api`, `apps/worker`) hosted on Oracle Cloud Infrastructure compute, binding only `127.0.0.1` and exposed exclusively via Cloudflare Tunnel (`cloudflared`).
- **Database:** Oracle Autonomous AI Transaction Processing Database connected over mTLS wallet (`TNS_ADMIN`) with bounded connection pools and least-privilege schema roles.
