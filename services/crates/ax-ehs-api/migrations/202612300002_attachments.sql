-- AX-EHS 법정 증적 첨부파일(SDS PDF·현장 사진·도급 안전서류) 메타 테이블 마이그레이션
-- 기존 마이그레이션 파일은 수정하지 않고 신규 파일로 추가한다.

CREATE TABLE IF NOT EXISTS ehs.attachments (
    id              UUID PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code      VARCHAR(20) NOT NULL,
    entity_type     VARCHAR(32) NOT NULL CHECK (entity_type IN ('CHEMICAL_SDS','INCIDENT','WORK_PERMIT','FORM_SUBMISSION')),
    entity_id       UUID NOT NULL,
    file_name       VARCHAR(255) NOT NULL,
    content_type    VARCHAR(100) NOT NULL,
    size_bytes      BIGINT NOT NULL CHECK (size_bytes > 0 AND size_bytes <= 10485760),
    storage_key     VARCHAR(255) NOT NULL,
    sha256_hex      VARCHAR(64) NOT NULL,
    uploaded_by     VARCHAR(40) NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ehs_attachments_entity ON ehs.attachments (company_code, entity_type, entity_id, created_at DESC);
