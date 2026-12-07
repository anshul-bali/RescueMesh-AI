# RescueMesh AI Integration & Smoke Tests

- Rust HTTP integration tests for `/health/live`, `/health/ready`, `/api/v1/openapi.json`, `x-request-id` correlation headers, and structured JSON auth errors live in `apps/api/tests/api_integration.rs`.
- Unit tests across workspace crates (`rescuemesh-cryptography`, `rescuemesh-geospatial`, `rescuemesh-orchestration`) run via `cargo test --workspace`.
