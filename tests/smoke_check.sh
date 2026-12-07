#!/usr/bin/env bash
set -euo pipefail

API_URL="${1:-http://127.0.0.1:8080}"
curl -fsS "${API_URL}/health/live"
curl -fsS "${API_URL}/api/v1/openapi.json" >/dev/null
echo "Smoke check passed for ${API_URL}"
