-- AX-EHS STD-ARC-04 쓰기 API Idempotency-Key 멱등 응답 캐시 테이블
-- 기존 마이그레이션 파일은 수정하지 않고 신규 파일로 추가한다.

CREATE TABLE IF NOT EXISTS ehs.idempotency_keys (
    idempotency_key VARCHAR(128) PRIMARY KEY,
    http_method     VARCHAR(10) NOT NULL,
    request_path    VARCHAR(200) NOT NULL,
    status_code     SMALLINT NOT NULL,
    response_body   JSONB NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ehs_idem_created ON ehs.idempotency_keys (created_at);
