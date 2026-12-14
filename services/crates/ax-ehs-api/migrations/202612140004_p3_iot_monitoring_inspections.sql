-- AX-EHS Phase 3 마이그레이션: 배터리·클린룸 IoT 센서 임계치 마스터 및 특수 소화설비 점검 이력
-- 기존 마이그레이션 파일은 수정하지 않고 신규 파일로 추가한다.

-- 1. IoT 센서 임계치 마스터
CREATE TABLE IF NOT EXISTS ehs.sensor_thresholds (
    id              UUID PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code      VARCHAR(20) NOT NULL,
    machine_code    VARCHAR(50) NOT NULL,
    metric          VARCHAR(64) NOT NULL,
    warn_max        DOUBLE PRECISION NOT NULL,
    critical_max    DOUBLE PRECISION NOT NULL,
    unit            VARCHAR(20) NOT NULL,
    is_active       BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_code, plant_code, machine_code, metric)
);

-- 배터리/ESS(P01) 충방전실 온도·가스 + 의료기기/FPCB(P02) 클린룸 차압·습도 시드
INSERT INTO ehs.sensor_thresholds (id, company_code, plant_code, machine_code, metric, warn_max, critical_max, unit)
VALUES
    ('30000000-0000-0000-0000-000000000001', 'AX', 'P01', 'BAT-AGE-01', 'temperature_c', 50.0, 65.0, 'C'),
    ('30000000-0000-0000-0000-000000000002', 'AX', 'P01', 'BAT-AGE-01', 'offgas_ppm',    20.0, 40.0, 'ppm'),
    ('30000000-0000-0000-0000-000000000003', 'AX', 'P02', 'CLN-RM-01',  'diff_pressure_pa', 25.0, 35.0, 'Pa'),
    ('30000000-0000-0000-0000-000000000004', 'AX', 'P02', 'CLN-RM-01',  'humidity_pct',  55.0, 65.0, '%')
ON CONFLICT (company_code, plant_code, machine_code, metric) DO NOTHING;

-- 2. 특수 소화설비·클린룸·가스감지기 정기 점검 이력
CREATE TABLE IF NOT EXISTS ehs.facility_inspections (
    id               UUID PRIMARY KEY,
    company_code     VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code       VARCHAR(20) NOT NULL,
    machine_code     VARCHAR(50) NOT NULL,
    facility_type    VARCHAR(32) NOT NULL CHECK (facility_type IN ('FIRE_SUPPRESSION','CLEANROOM_HVAC','GAS_DETECTOR')),
    inspected_at     DATE NOT NULL,
    result           VARCHAR(16) NOT NULL CHECK (result IN ('PASS','FAIL')),
    notes            TEXT,
    inspector_emp_no VARCHAR(40) NOT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ehs_inspections_plant ON ehs.facility_inspections (company_code, plant_code, inspected_at DESC);
