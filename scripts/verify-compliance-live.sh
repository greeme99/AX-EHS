#!/usr/bin/env bash
# LAW_OC 및 GEMINI_API_KEY 실연동과 최초 기준선(알림 0건)을 키 노출 없이 검증한다.
set -euo pipefail

ENV_FILE="/home/summm1/workspace/AX-EP/AX-EHS/services/.env"
if [ -f "$ENV_FILE" ]; then
  set -a
  # shellcheck disable=SC1090
  source "$ENV_FILE"
  set +a
fi

PASS=0
FAIL=0
check() {
  if "$@"; then
    echo "[PASS] $DESC"
    PASS=$((PASS + 1))
  else
    echo "[FAIL] $DESC"
    FAIL=$((FAIL + 1))
  fi
}

DESC="LAW_OC 환경변수 설정됨"
check test -n "${LAW_OC:-}"

DESC="GEMINI_API_KEY 환경변수 설정됨"
check test -n "${GEMINI_API_KEY:-}"

if [ -n "${LAW_OC:-}" ]; then
  BASE="${LAW_API_BASE_URL:-http://www.law.go.kr/DRF}"
  RESP=$(curl -sS --max-time 15 "${BASE}/lawSearch.do?OC=${LAW_OC}&target=law&type=JSON&query=%EC%82%B0%EC%97%85%EC%95%88%EC%A0%84%EB%B3%B4%EA%B1%B4%EB%B2%95&display=3" || true)
  DESC="law.go.kr 실호출 응답에 법령ID 포함"
  check python3 -c "import sys; s=sys.stdin.read(); sys.exit(0 if '법령ID' in s else 1)" <<< "$RESP"
fi

if [ -n "${GEMINI_API_KEY:-}" ]; then
  MODEL="${GEMINI_MODEL:-gemini-3.5-flash}"
  G_CODE=$(curl -sS -o /dev/null -w "%{http_code}" --max-time 15 \
    -X POST "https://generativelanguage.googleapis.com/v1beta/models/${MODEL}:generateContent" \
    -H "x-goog-api-key: ${GEMINI_API_KEY}" \
    -H "Content-Type: application/json" \
    -d '{"contents":[{"parts":[{"text":"ping"}]}],"generationConfig":{"maxOutputTokens":5}}' || echo "000")
  DESC="Gemini API (${MODEL}) 호출 HTTP 200"
  check test "$G_CODE" = "200"
fi

SECRET="${INTERNAL_EVENT_SECRET:-ax-internal-dev-secret}"
BEFORE_OUTBOX=$(docker exec ax-postgres psql -U greeme -d axedp -tAc "SELECT COUNT(*) FROM ehs.outbox_events WHERE event_type IN ('ehs.law.changed.v1','ehs.law.check_failed.v1');" | tr -d ' ')
SYNC_JSON=$(curl -sS --max-time 60 -X POST -H "X-Internal-Event-Secret: ${SECRET}" http://127.0.0.1:4150/api/v1/ehs/compliance/sync-laws || echo '{}')
AFTER_OUTBOX=$(docker exec ax-postgres psql -U greeme -d axedp -tAc "SELECT COUNT(*) FROM ehs.outbox_events WHERE event_type IN ('ehs.law.changed.v1','ehs.law.check_failed.v1');" | tr -d ' ')
echo "[INFO] sync-laws result: $SYNC_JSON"

DESC="최초 기준선 동기화 알림 0건 (Outbox delta=0)"
check test "$BEFORE_OUTBOX" = "$AFTER_OUTBOX"

echo "=== LIVE COMPLIANCE VERIFY SUMMARY: PASS=${PASS} FAIL=${FAIL} ==="
test "$FAIL" -eq 0
