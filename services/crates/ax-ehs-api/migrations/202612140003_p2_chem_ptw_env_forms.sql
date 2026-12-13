-- AX-EHS Phase 2 마이그레이션: 동적 법정 서식, PTW 작업허가, 화학물질/SDS, 폐기물/환경 배출
-- 기존 마이그레이션 파일은 수정하지 않고 신규 파일로 추가한다.

-- 1. 국내 3종 + 해외 2종 동적 서식 템플릿 초기 시드 (코드 하드코딩 배제)
INSERT INTO ehs.form_templates (id, template_code, regime, version, schema_json, is_active)
VALUES
    ('20000000-0000-0000-0000-000000000001', 'KR_SAPA_OBLIGATION', 'KR_SAPA', 1,
     '{"title":"중대재해처벌법 반기 의무이행 점검표","required":["plantCode","inspectorEmpNo","checkedAt","budgetExecuted"]}'::jsonb, TRUE),
    ('20000000-0000-0000-0000-000000000002', 'KR_WASTE_ALLBARO', 'KR_ENV', 1,
     '{"title":"지정폐기물 위탁 인계서(올바로)","required":["plantCode","wasteCode","quantityKg","vendorPartnerCode"]}'::jsonb, TRUE),
    ('20000000-0000-0000-0000-000000000003', 'KR_WATER_DISCHARGE', 'KR_ENV', 1,
     '{"title":"수질오염물질 자가측정 기록부","required":["plantCode","measuredAt","codMgL","phValue"]}'::jsonb, TRUE),
    ('20000000-0000-0000-0000-000000000004', 'GLOBAL_OSHA_INSPECTION', 'US_OSHA', 1,
     '{"title":"Global Site Safety Walk Checklist","required":["plantCode","inspectorEmpNo","zone","result"]}'::jsonb, TRUE),
    ('20000000-0000-0000-0000-000000000005', 'GLOBAL_SDS_AUDIT', 'GLOBAL_GHS', 1,
     '{"title":"Global Chemical SDS Compliance Audit","required":["plantCode","casNo","sdsRevisionDate","ghsLabeled"]}'::jsonb, TRUE)
ON CONFLICT (template_code, version) DO NOTHING;

-- 2. 동적 서식 제출 이력
CREATE TABLE IF NOT EXISTS ehs.form_submissions (
    id                UUID PRIMARY KEY,
    company_code      VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code        VARCHAR(20) NOT NULL,
    template_code     VARCHAR(64) NOT NULL,
    template_version  INT NOT NULL,
    payload_json      JSONB NOT NULL,
    approval_status   VARCHAR(20) NOT NULL DEFAULT 'SUBMITTED',
    submitted_by      VARCHAR(40) NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 3. 고위험 작업허가서 (PTW)
CREATE TABLE IF NOT EXISTS ehs.work_permits (
    id                  UUID PRIMARY KEY,
    company_code        VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code          VARCHAR(20) NOT NULL,
    permit_type         VARCHAR(40) NOT NULL CHECK (permit_type IN ('HOT_WORK','CONFINED','ELECTRICAL','HIGH_VOLTAGE_BATTERY','WORKING_AT_HEIGHT')),
    work_location       VARCHAR(200) NOT NULL,
    contractor_partner_code VARCHAR(50),
    valid_from          TIMESTAMPTZ NOT NULL,
    valid_to            TIMESTAMPTZ NOT NULL,
    safety_checklist    JSONB NOT NULL DEFAULT '{}'::jsonb,
    status              VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT','SUBMITTED','APPROVED','REJECTED','CLOSED')),
    requester_emp_no    VARCHAR(40) NOT NULL,
    approver_emp_no     VARCHAR(40),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ehs_ptw_plant_status ON ehs.work_permits (company_code, plant_code, status);

-- 4. 화학물질·SDS·RoHS/REACH 프로파일 (MDM 품목 Projection의 Extension)
CREATE TABLE IF NOT EXISTS ehs.chemical_profiles (
    id                  UUID PRIMARY KEY,
    company_code        VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code          VARCHAR(20) NOT NULL,
    item_code           VARCHAR(50) NOT NULL,
    mdm_item_id         UUID,
    chemical_name       VARCHAR(200) NOT NULL,
    cas_no              VARCHAR(40) NOT NULL,
    ghs_codes           TEXT[] NOT NULL DEFAULT '{}',
    sds_version         VARCHAR(30) NOT NULL,
    rohs_compliant      BOOLEAN NOT NULL DEFAULT TRUE,
    reach_svhc          BOOLEAN NOT NULL DEFAULT FALSE,
    storage_location    VARCHAR(120),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_code, plant_code, item_code)
);

-- 5. 폐기물 위탁 처리 인계서 (올바로시스템 연계 대비)
CREATE TABLE IF NOT EXISTS ehs.waste_manifests (
    id                  UUID PRIMARY KEY,
    company_code        VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code          VARCHAR(20) NOT NULL,
    waste_code          VARCHAR(40) NOT NULL,
    waste_name          VARCHAR(150) NOT NULL,
    quantity_kg         DOUBLE PRECISION NOT NULL CHECK (quantity_kg > 0),
    vendor_partner_code VARCHAR(50) NOT NULL,
    allbaro_slip_no     VARCHAR(64),
    disposed_at         DATE NOT NULL,
    status              VARCHAR(20) NOT NULL DEFAULT 'ISSUED',
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ehs_waste_plant_date ON ehs.waste_manifests (company_code, plant_code, disposed_at DESC);

-- 6. 대기·수질·온실가스(Scope 1·2) 배출 기록
CREATE TABLE IF NOT EXISTS ehs.emission_records (
    id                  UUID PRIMARY KEY,
    company_code        VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code          VARCHAR(20) NOT NULL,
    category            VARCHAR(20) NOT NULL CHECK (category IN ('AIR','WATER','GHG_SCOPE1','GHG_SCOPE2')),
    metric_name         VARCHAR(80) NOT NULL,
    measured_value      DOUBLE PRECISION NOT NULL,
    unit                VARCHAR(20) NOT NULL,
    recorded_month      VARCHAR(7) NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
