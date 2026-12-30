-- AX-EHS v1.3.0: 벤치마킹 Top 4 (VelocityEHS · SpheraCloud · SK쉴더스 SUMiT · 이지스EHS) 100% 기능 보완 마이그레이션

-- 1) 중대재해처벌법(SAPA) 시행령 제4조·제5조 의무이행 자가진단 체크리스트
CREATE TABLE IF NOT EXISTS ehs.sapa_obligation_checks (
    id              UUID PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    site_code       VARCHAR(20) NOT NULL,
    clause_code     VARCHAR(32) NOT NULL,
    title           VARCHAR(200) NOT NULL,
    category        VARCHAR(40) NOT NULL,
    check_date      DATE,
    evidence_ref    TEXT,
    owner_emp_no    VARCHAR(40) NOT NULL DEFAULT '',
    status          VARCHAR(20) NOT NULL DEFAULT 'PENDING'
                    CHECK (status IN ('PENDING','COMPLIANT','NON_COMPLIANT')),
    note            TEXT NOT NULL DEFAULT '',
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_code, site_code, clause_code)
);

-- 국내 공장(P01~P03) 중대재해처벌법 시행령 제4조·제5조 핵심 9대 의무이행 항목 시드
INSERT INTO ehs.sapa_obligation_checks (id, company_code, site_code, clause_code, title, category, check_date, evidence_ref, owner_emp_no, status, note)
VALUES
    ('22222222-0401-4000-8000-000000000001', 'AX', 'P01', 'SAPA-4-1', '안전보건 목표 및 경영방침 설정·게시', '경영방침', CURRENT_DATE, 'DOC-45-09', 'EHS-001', 'COMPLIANT', '반기 이행 점검'),
    ('22222222-0402-4000-8000-000000000002', 'AX', 'P01', 'SAPA-4-2', '안전보건 전담조직 설치 및 인력 배치', '조직/인력', CURRENT_DATE, 'DOC-45-04', 'HR-001', 'COMPLIANT', '선임서 확인'),
    ('22222222-0403-4000-8000-000000000003', 'AX', 'P01', 'SAPA-4-3', '유해·위험요인 확인·개선 업무절차 및 반기 1회 점검', '위험성평가', CURRENT_DATE, 'DOC-45-02', 'EHS-001', 'COMPLIANT', '8단계 워크플로우 연계'),
    ('22222222-0404-4000-8000-000000000004', 'AX', 'P01', 'SAPA-4-4', '재해예방 필요 인력·시설·장비 예산 편성 및 집행', '예산', NULL, NULL, 'FIN-001', 'PENDING', '증빙 첨부 시 이행 자동 판정'),
    ('22222222-0405-4000-8000-000000000005', 'AX', 'P01', 'SAPA-4-5', '안전보건관리책임자 등 권한 부여 및 업무수행 평가', '평가', CURRENT_DATE, 'DOC-45-04', 'MGR-P01', 'COMPLIANT', ''),
    ('22222222-0406-4000-8000-000000000006', 'AX', 'P01', 'SAPA-4-7', '종사자 의견 청취 절차 마련 및 반기 1회 개선방안 확인', '종사자참여', CURRENT_DATE, 'DOC-45-03', 'EHS-002', 'COMPLIANT', '산안위 회의록'),
    ('22222222-0407-4000-8000-000000000007', 'AX', 'P01', 'SAPA-4-8', '중대산업재해 대응 매뉴얼 및 반기 1회 훈련 점검', '비상대응', NULL, NULL, 'EHS-002', 'PENDING', '비상대응 훈련 기록 연계'),
    ('22222222-0408-4000-8000-000000000008', 'AX', 'P01', 'SAPA-4-9', '도급·용역·위탁 안전보건 수준 평가 및 반기 점검', '도급관리', CURRENT_DATE, 'DOC-45-10', 'EHS-003', 'COMPLIANT', ''),
    ('22222222-0409-4000-8000-000000000009', 'AX', 'P01', 'SAPA-5-1', '관계 법령 의무이행 여부 반기 1회 점검 및 조치', '법규준수', CURRENT_DATE, 'DOC-45-01', 'EHS-001', 'COMPLIANT', '법령·ISO 모듈 연계')
ON CONFLICT (company_code, site_code, clause_code) DO NOTHING;

-- 2) 비상 대응 체크리스트 및 소방·열폭주·화학물질 누출 모의훈련 이력 (SK쉴더스 SUMiT 보완)
CREATE TABLE IF NOT EXISTS ehs.emergency_drills (
    id              UUID PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code      VARCHAR(20) NOT NULL,
    scenario_type   VARCHAR(32) NOT NULL
                    CHECK (scenario_type IN ('BATTERY_THERMAL','CHEMICAL_SPILL','FIRE','CONFINED_RESCUE','POWER_OUTAGE')),
    title           VARCHAR(200) NOT NULL,
    drill_date      DATE NOT NULL,
    participant_cnt INT NOT NULL DEFAULT 1,
    checklist_json  JSONB NOT NULL DEFAULT '[]'::jsonb,
    result          VARCHAR(20) NOT NULL DEFAULT 'PASS'
                    CHECK (result IN ('PASS','NEEDS_IMPROVEMENT','FAIL')),
    leader_emp_no   VARCHAR(40) NOT NULL,
    note            TEXT NOT NULL DEFAULT '',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_ehs_emergency_drills_plant ON ehs.emergency_drills (company_code, plant_code, drill_date DESC);

-- 3) 사고·아차사고 5-Why 원인조사 및 글로벌 안전지표(LTIR/TRIR) 보완 (VelocityEHS 보완)
ALTER TABLE ehs.incidents
    ADD COLUMN IF NOT EXISTS is_recordable  BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS lost_time_days INT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS root_cause_5why JSONB NOT NULL DEFAULT '[]'::jsonb;

-- 4) 고위험 작업허가(PTW) 작업 전 안전 체크리스트 (SpheraCloud EHS 보완)
ALTER TABLE ehs.work_permits
    ADD COLUMN IF NOT EXISTS prework_checklist JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS contractor_verified BOOLEAN NOT NULL DEFAULT FALSE;
