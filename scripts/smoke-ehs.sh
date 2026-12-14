#!/usr/bin/env bash
# AX-EHS 전 구간(:4150 API · :4151 Ingest · :3014 Web · PG axedp.ehs) 원클릭 E2E 스모크 검증 스크립트다.
set -euo pipefail

PASS=0
FAIL=0
ok()   { echo "[PASS] $1"; PASS=$((PASS + 1)); }
fail() { echo "[FAIL] $1"; FAIL=$((FAIL + 1)); }

check_code() {
  local label="$1" url="$2" expected="$3"
  local code
  code=$(curl -sS -o /dev/null -w "%{http_code}" "$url" || echo "000")
  if [ "$code" = "$expected" ]; then ok "$label (HTTP $code)"; else fail "$label (got $code, expected $expected)"; fi
}

echo "=== AX-EHS E2E Smoke Verification ==="
check_code "API :4150 health/ready"      "http://127.0.0.1:4150/api/v1/health/ready" "200"
check_code "API :4150 unauth guard"      "http://127.0.0.1:4150/api/v1/ehs/analytics/kpi" "401"
check_code "Ingest :4151 health/ready"   "http://127.0.0.1:4151/api/v1/health/ready" "200"

for path in / /safety /incidents /chemicals /environment /monitoring /login /auth/callback; do
  check_code "Web :3014${path}" "http://127.0.0.1:3014${path}" "200"
done

if curl -sS http://127.0.0.1:3014/ | grep -q "localhost:3010/ax-common.js"; then
  ok "STD-UI-07 ax-common.js tag present"
else
  fail "STD-UI-07 ax-common.js tag missing"
fi

echo "=== SUMMARY: PASS=${PASS} FAIL=${FAIL} ==="
[ "$FAIL" -eq 0 ]
