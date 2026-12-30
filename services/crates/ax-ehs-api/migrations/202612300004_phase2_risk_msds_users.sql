-- AX-EHS 2단계: 3축 통합 상태 봉투(workflow_state/due_state/flags/rev), 위험성평가 8단계 워크플로우,
-- 사업장별 위험성 기준표, MSDS QR 공개 토큰, ERP/HRP 사용자 승인 워크플로우 마이그레이션

-- 1) iso_docs 3축 상태 봉투 확장 및 기존 law_flag 백필
ALTER TABLE ehs.iso_docs
    ADD COLUMN IF NOT EXISTS workflow_state VARCHAR(16) NOT NULL DEFAULT 'ACTIVE',
    ADD COLUMN IF NOT EXISTS flags JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS rev INT NOT NULL DEFAULT 1;

UPDATE ehs.iso_docs
SET flags = jsonb_build_array(
    jsonb_build_object(
        'code', 'LAW_CHANGED',
        'raised_at', NOW(),
        'source_ref', 'MIGRATION',
        'ack_by', NULL,
        'ack_at', NULL,
        'ack_note', NULL
    )
)
WHERE law_flag = 'LAW_CHANGED' AND jsonb_array_length(flags) = 0;

-- 2) 사업장별 위험성평가 기준표 (샘플 5x3 척도, 사업장이 자체 확정 가능)
CREATE TABLE IF NOT EXISTS ehs.risk_criteria (
    site_code        VARCHAR(20) PRIMARY KEY,
    method           VARCHAR(32) NOT NULL DEFAULT 'FREQ_SEVERITY',
    freq_min         SMALLINT NOT NULL DEFAULT 1,
    freq_max         SMALLINT NOT NULL DEFAULT 5,
    sev_min          SMALLINT NOT NULL DEFAULT 1,
    sev_max          SMALLINT NOT NULL DEFAULT 5,
    levels_json      JSONB NOT NULL,
    retention_years  SMALLINT NOT NULL DEFAULT 3,
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO ehs.risk_criteria (site_code, method, freq_min, freq_max, sev_min, sev_max, levels_json, retention_years)
VALUES
    ('P01', 'FREQ_SEVERITY', 1, 5, 1, 5, '[{"maxScore":6,"level":"ACCEPTABLE","actionRequired":false},{"maxScore":14,"level":"MODERATE","actionRequired":true},{"maxScore":25,"level":"HIGH","actionRequired":true}]'::jsonb, 3),
    ('P02', 'FREQ_SEVERITY', 1, 5, 1, 5, '[{"maxScore":6,"level":"ACCEPTABLE","actionRequired":false},{"maxScore":14,"level":"MODERATE","actionRequired":true},{"maxScore":25,"level":"HIGH","actionRequired":true}]'::jsonb, 3),
    ('P03', 'FREQ_SEVERITY', 1, 5, 1, 5, '[{"maxScore":6,"level":"ACCEPTABLE","actionRequired":false},{"maxScore":14,"level":"MODERATE","actionRequired":true},{"maxScore":25,"level":"HIGH","actionRequired":true}]'::jsonb, 3)
ON CONFLICT (site_code) DO NOTHING;

-- 3) risk_assessments 8단계 워크플로우 및 3축 상태 확장
ALTER TABLE ehs.risk_assessments
    ADD COLUMN IF NOT EXISTS assessment_type  VARCHAR(20) NOT NULL DEFAULT 'PERIODIC',
    ADD COLUMN IF NOT EXISTS trigger_reason   VARCHAR(40),
    ADD COLUMN IF NOT EXISTS trigger_ref      VARCHAR(80),
    ADD COLUMN IF NOT EXISTS workflow_state   VARCHAR(24) NOT NULL DEFAULT 'DRAFT',
    ADD COLUMN IF NOT EXISTS due_state        VARCHAR(16) NOT NULL DEFAULT 'NOT_DUE',
    ADD COLUMN IF NOT EXISTS next_due_date    DATE,
    ADD COLUMN IF NOT EXISTS flags            JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS participation    JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS items            JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS approver_emp_no  VARCHAR(40),
    ADD COLUMN IF NOT EXISTS shared_at        TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS retention_until  DATE,
    ADD COLUMN IF NOT EXISTS rev              INT NOT NULL DEFAULT 1;

-- 기존 APPROVED / CLOSED 레코드를 workflow_state 로 정합 매핑
UPDATE ehs.risk_assessments
SET workflow_state = CASE
    WHEN status = 'CLOSED' THEN 'CLOSED'
    WHEN status = 'APPROVED' THEN 'APPROVED'
    ELSE 'DRAFT'
END
WHERE workflow_state = 'DRAFT' AND status IN ('APPROVED', 'CLOSED');

-- 4) chemical_profiles QR 공개 MSDS 필드 확장
ALTER TABLE ehs.chemical_profiles
    ADD COLUMN IF NOT EXISTS qr_token         VARCHAR(40) UNIQUE,
    ADD COLUMN IF NOT EXISTS signal_word      VARCHAR(30) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS h_statements     JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS p_statements     JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS emergency_action TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS supplier         VARCHAR(120) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS revision_date    DATE,
    ADD COLUMN IF NOT EXISTS workflow_state   VARCHAR(20) NOT NULL DEFAULT 'ACTIVE';

UPDATE ehs.chemical_profiles
SET qr_token = REPLACE(id::text, '-', '')
WHERE qr_token IS NULL;

-- 5) ERP/HRP 사용자 변경 승인 대기 테이블
CREATE TABLE IF NOT EXISTS ehs.user_change_requests (
    change_id       VARCHAR(32) PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    emp_no          VARCHAR(40) NOT NULL,
    change_type     VARCHAR(20) NOT NULL CHECK (change_type IN ('ADD','UPDATE','DEACTIVATE','HOLD')),
    site_code       VARCHAR(20),
    workflow_state  VARCHAR(20) NOT NULL DEFAULT 'PENDING'
                    CHECK (workflow_state IN ('PENDING','APPROVED','REJECTED','HOLD','APPLIED')),
    suggested_role  VARCHAR(40) NOT NULL DEFAULT 'ehs:inspector',
    final_role      VARCHAR(40) NOT NULL DEFAULT 'ehs:inspector',
    reason          TEXT NOT NULL DEFAULT '',
    before_json     JSONB,
    after_json      JSONB,
    decided_by      VARCHAR(40),
    decided_at      TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_ehs_user_changes_state ON ehs.user_change_requests (workflow_state, site_code, created_at DESC);

-- 6) compliance_audit_logs entity_type CHECK 확장 (RISK_ASSESSMENT, USER_CHANGE, CHEMICAL_QR 허용)
ALTER TABLE ehs.compliance_audit_logs
    DROP CONSTRAINT IF EXISTS compliance_audit_logs_entity_type_check;
ALTER TABLE ehs.compliance_audit_logs
    ADD CONSTRAINT compliance_audit_logs_entity_type_check
    CHECK (entity_type IN ('LAW_MASTER','LAW_UPDATE','ISO_DOC','RISK_ASSESSMENT','USER_CHANGE','CHEMICAL_QR'));
