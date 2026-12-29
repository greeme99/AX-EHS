-- AX-EHS 유해화학물질 입출고·취급 대장 마이그레이션 (의료기기/FPCB 에칭액·용제 법정 대장)
-- 기존 마이그레이션 파일은 수정하지 않고 신규 파일로 추가한다.

CREATE TABLE IF NOT EXISTS ehs.chemical_usage_logs (
    id              UUID PRIMARY KEY,
    chemical_id     UUID NOT NULL REFERENCES ehs.chemical_profiles(id) ON DELETE CASCADE,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code      VARCHAR(20) NOT NULL,
    tx_type         VARCHAR(16) NOT NULL CHECK (tx_type IN ('IN', 'USE', 'DISPOSE')),
    quantity        DOUBLE PRECISION NOT NULL CHECK (quantity > 0),
    unit            VARCHAR(16) NOT NULL DEFAULT 'L',
    handler_emp_no  VARCHAR(40) NOT NULL,
    work_note       VARCHAR(200),
    logged_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ehs_chem_usage_chem ON ehs.chemical_usage_logs (chemical_id, logged_at DESC);
