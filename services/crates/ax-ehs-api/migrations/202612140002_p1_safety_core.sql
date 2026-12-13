-- AX-EHS Phase 1 마이그레이션: 7개 사업장 프로파일 시드 + 위험성평가·TBM·사고·CAPA 테이블
-- 기존 202612140001_init_ehs_schema.sql은 수정하지 않고 신규 파일로 추가한다.

-- 1. 국내 3공장 + 해외 4공장 EHS 프로파일 초기 시드 (STD-ARC-11 company_code='AX')
INSERT INTO ehs.site_profiles (id, company_code, plant_code, country_code, regulatory_regime, timezone, business_unit)
VALUES
    ('10000000-0000-0000-0000-000000000001', 'AX', 'P01', 'KR', 'KR_SAPA', 'Asia/Seoul', 'BATTERY_ESS'),
    ('10000000-0000-0000-0000-000000000002', 'AX', 'P02', 'KR', 'KR_SAPA', 'Asia/Seoul', 'MEDICAL_FPCB'),
    ('10000000-0000-0000-0000-000000000003', 'AX', 'P03', 'KR', 'KR_SAPA', 'Asia/Seoul', 'WATER_FILTER'),
    ('10000000-0000-0000-0000-000000000004', 'AX', 'P04', 'CN', 'CN_EHS',  'Asia/Shanghai', 'BATTERY_ESS'),
    ('10000000-0000-0000-0000-000000000005', 'AX', 'P05', 'VN', 'VN_EHS',  'Asia/Ho_Chi_Minh', 'MEDICAL_FPCB'),
    ('10000000-0000-0000-0000-000000000006', 'AX', 'P06', 'US', 'US_OSHA', 'America/Chicago', 'BATTERY_ESS'),
    ('10000000-0000-0000-0000-000000000007', 'AX', 'P07', 'MX', 'MX_STPS', 'America/Mexico_City', 'WATER_FILTER')
ON CONFLICT (company_code, plant_code) DO NOTHING;

-- 2. 공정별 위험성 평가 (Risk Assessments)
CREATE TABLE IF NOT EXISTS ehs.risk_assessments (
    id                UUID PRIMARY KEY,
    company_code      VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code        VARCHAR(20) NOT NULL,
    work_center_code  VARCHAR(50),
    machine_code      VARCHAR(50),
    title             VARCHAR(200) NOT NULL,
    hazard_factor     TEXT NOT NULL,
    likelihood        SMALLINT NOT NULL CHECK (likelihood BETWEEN 1 AND 5),
    severity          SMALLINT NOT NULL CHECK (severity BETWEEN 1 AND 5),
    risk_score        SMALLINT GENERATED ALWAYS AS (likelihood * severity) STORED,
    mitigation_plan   TEXT NOT NULL,
    status            VARCHAR(20) NOT NULL DEFAULT 'DRAFT',
    assessor_emp_no   VARCHAR(40) NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ehs_risk_plant ON ehs.risk_assessments (company_code, plant_code, created_at DESC);

-- 3. 일일 작업전회의 (TBM: Tool Box Meeting)
CREATE TABLE IF NOT EXISTS ehs.tbm_records (
    id                UUID PRIMARY KEY,
    company_code      VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code        VARCHAR(20) NOT NULL,
    work_center_code  VARCHAR(50),
    meeting_date      DATE NOT NULL,
    topic             VARCHAR(200) NOT NULL,
    key_hazards       TEXT NOT NULL,
    attendee_count    INT NOT NULL CHECK (attendee_count >= 1),
    leader_emp_no     VARCHAR(40) NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ehs_tbm_plant_date ON ehs.tbm_records (company_code, plant_code, meeting_date DESC);

-- 4. 사고 및 아차사고 (Incidents & Near-Miss)
CREATE TABLE IF NOT EXISTS ehs.incidents (
    id                UUID PRIMARY KEY,
    company_code      VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code        VARCHAR(20) NOT NULL,
    incident_type     VARCHAR(20) NOT NULL CHECK (incident_type IN ('ACCIDENT', 'NEAR_MISS')),
    is_serious        BOOLEAN NOT NULL DEFAULT FALSE,
    title             VARCHAR(200) NOT NULL,
    description       TEXT NOT NULL,
    occurred_at       TIMESTAMPTZ NOT NULL,
    location_detail   VARCHAR(200),
    reporter_emp_no   VARCHAR(40) NOT NULL,
    status            VARCHAR(20) NOT NULL DEFAULT 'REPORTED',
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ehs_incidents_plant ON ehs.incidents (company_code, plant_code, occurred_at DESC);

-- 5. 시정·예방조치 (CAPA)
CREATE TABLE IF NOT EXISTS ehs.corrective_actions (
    id                UUID PRIMARY KEY,
    incident_id       UUID NOT NULL REFERENCES ehs.incidents(id) ON DELETE CASCADE,
    company_code      VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code        VARCHAR(20) NOT NULL,
    action_title      VARCHAR(200) NOT NULL,
    owner_emp_no      VARCHAR(40) NOT NULL,
    due_date          DATE NOT NULL,
    status            VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'IN_PROGRESS', 'CLOSED')),
    completed_at      TIMESTAMPTZ,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ehs_capa_incident ON ehs.corrective_actions (incident_id);
