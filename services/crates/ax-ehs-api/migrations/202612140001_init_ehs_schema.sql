-- AX-EHS 초기 스키마 마이그레이션 (STD-ARC-11, STD-ARC-12, STD-ARC-13 준수)
-- 대상 DB: 중앙 PostgreSQL (ax-postgres :15432) axedp 내 전용 스키마 ehs

CREATE SCHEMA IF NOT EXISTS ehs;

-- 1. 소비자 4대 불변식: 멱등 이벤트 처리 이력 및 Outbox
CREATE TABLE IF NOT EXISTS ehs.processed_events (
    event_id        VARCHAR(128) PRIMARY KEY,
    event_type      VARCHAR(128) NOT NULL,
    processed_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS ehs.outbox_events (
    id              UUID PRIMARY KEY,
    event_type      VARCHAR(128) NOT NULL,
    aggregate_type  VARCHAR(64) NOT NULL,
    aggregate_id    VARCHAR(128) NOT NULL,
    payload         JSONB NOT NULL,
    status          VARCHAR(20) NOT NULL DEFAULT 'PENDING',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    published_at    TIMESTAMPTZ
);

-- 2. 마스터데이터 읽기 전용 Projection (MDM·MES·HRP SSOT, 타 스키마 FK/JOIN 금지)
CREATE TABLE IF NOT EXISTS ehs.plant_projections (
    mdm_plant_id    UUID PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code      VARCHAR(20) NOT NULL,
    plant_name      VARCHAR(120) NOT NULL,
    status          VARCHAR(20) NOT NULL DEFAULT 'ACTIVE',
    source_version  BIGINT NOT NULL DEFAULT 1,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_code, plant_code)
);

CREATE TABLE IF NOT EXISTS ehs.item_projections (
    mdm_item_id     UUID PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    item_code       VARCHAR(50) NOT NULL,
    item_name       VARCHAR(200) NOT NULL,
    item_type       VARCHAR(30) NOT NULL,
    status          VARCHAR(20) NOT NULL DEFAULT 'ACTIVE',
    source_version  BIGINT NOT NULL DEFAULT 1,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_code, item_code)
);

CREATE TABLE IF NOT EXISTS ehs.partner_projections (
    mdm_partner_id  UUID PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    partner_code    VARCHAR(50) NOT NULL,
    partner_name    VARCHAR(200) NOT NULL,
    partner_role    VARCHAR(30) NOT NULL,
    status          VARCHAR(20) NOT NULL DEFAULT 'ACTIVE',
    source_version  BIGINT NOT NULL DEFAULT 1,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_code, partner_code)
);

CREATE TABLE IF NOT EXISTS ehs.resource_projections (
    mes_resource_id UUID PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code      VARCHAR(20) NOT NULL,
    work_center_code VARCHAR(50),
    machine_code    VARCHAR(50) NOT NULL,
    resource_name   VARCHAR(150) NOT NULL,
    source_version  BIGINT NOT NULL DEFAULT 1,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_code, plant_code, machine_code)
);

CREATE TABLE IF NOT EXISTS ehs.employee_projections (
    emp_no          VARCHAR(40) PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code      VARCHAR(20),
    dept_code       VARCHAR(40),
    keycloak_user_id VARCHAR(128),
    full_name       VARCHAR(120) NOT NULL,
    status          VARCHAR(20) NOT NULL DEFAULT 'ACTIVE',
    source_version  BIGINT NOT NULL DEFAULT 1,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 3. EHS 고유 Extension 및 코어 테이블 (P0 기반)
CREATE TABLE IF NOT EXISTS ehs.site_profiles (
    id                UUID PRIMARY KEY,
    company_code      VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code        VARCHAR(20) NOT NULL,
    country_code      VARCHAR(8) NOT NULL,
    regulatory_regime VARCHAR(40) NOT NULL,
    timezone          VARCHAR(64) NOT NULL,
    business_unit     VARCHAR(32) NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_code, plant_code)
);

CREATE TABLE IF NOT EXISTS ehs.form_templates (
    id              UUID PRIMARY KEY,
    template_code   VARCHAR(64) NOT NULL,
    regime          VARCHAR(40) NOT NULL,
    version         INT NOT NULL,
    schema_json     JSONB NOT NULL,
    is_active       BOOLEAN NOT NULL DEFAULT TRUE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (template_code, version)
);

CREATE TABLE IF NOT EXISTS ehs.safety_alerts (
    id              UUID PRIMARY KEY,
    company_code    VARCHAR(10) NOT NULL DEFAULT 'AX',
    plant_code      VARCHAR(20) NOT NULL,
    machine_code    VARCHAR(50),
    source_type     VARCHAR(30) NOT NULL,
    metric          VARCHAR(64) NOT NULL,
    measured_value  DOUBLE PRECISION,
    severity        VARCHAR(20) NOT NULL,
    status          VARCHAR(20) NOT NULL DEFAULT 'OPEN',
    ack_by          VARCHAR(40),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    resolved_at     TIMESTAMPTZ
);
