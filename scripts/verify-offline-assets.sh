#!/usr/bin/env bash
# 현장 폐쇄망 정적 자원 점검 스크립트다. 외부 CDN URL 참조 여부를 검사한다.
set -euo pipefail

SRC_DIR="/home/summm1/workspace/AX-EP/AX-EHS/apps/ehs-web/src"
BAD=$(grep -rnE 'https?://(cdn\.|unpkg\.|jsdelivr|tailwindcss\.com|fonts\.googleapis)' "$SRC_DIR" || true)

if [ -n "$BAD" ]; then
  echo "[FAIL] 외부 CDN URL 참조가 발견되었습니다."
  echo "$BAD"
  exit 1
fi

echo "[PASS] apps/ehs-web/src 외부 CDN 참조 0건"
