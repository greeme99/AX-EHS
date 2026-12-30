-- AX-EHS 법령 개정 자동 확인 및 ISO 45001/14001 법정서류 주기 알림 스키마 마이그레이션
-- 기존 마이그레이션 파일은 수정하지 않고 신규 파일로 추가한다.

-- 첨부파일 엔티티 유형에 ISO 법정서류(ISO_DOC) 추가
ALTER TABLE ehs.attachments
    DROP CONSTRAINT IF EXISTS attachments_entity_type_check;
ALTER TABLE ehs.attachments
    ADD CONSTRAINT attachments_entity_type_check
    CHECK (entity_type IN ('CHEMICAL_SDS','INCIDENT','WORK_PERMIT','FORM_SUBMISSION','ISO_DOC'));

-- 추적 대상 법령 마스터 (법·시행령·시행규칙 각각 별도 LID)
CREATE TABLE IF NOT EXISTS ehs.laws_master (
    law_id                  VARCHAR(32) PRIMARY KEY,
    law_name                VARCHAR(200) NOT NULL,
    kind                    VARCHAR(50) NOT NULL DEFAULT '',
    ministry                VARCHAR(100) NOT NULL DEFAULT '',
    category                VARCHAR(50) NOT NULL DEFAULT '안전보건',
    known_mst               VARCHAR(40),
    known_effective_date    DATE,
    known_pending_mst       VARCHAR(40),
    known_pending_effective DATE,
    update_status           VARCHAR(20) NOT NULL DEFAULT 'NORMAL'
                            CHECK (update_status IN ('NORMAL','PROMULGATED','ENFORCED','CHECK_FAILED')),
    is_confirmed            BOOLEAN NOT NULL DEFAULT TRUE,
    last_checked_at         TIMESTAMPTZ,
    last_ok_at              TIMESTAMPTZ,
    last_error              TEXT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 법령 개정 감지 및 AI 요약 이력
CREATE TABLE IF NOT EXISTS ehs.law_updates (
    id              UUID PRIMARY KEY,
    law_id          VARCHAR(32) NOT NULL REFERENCES ehs.laws_master(law_id) ON DELETE CASCADE,
    detected_status VARCHAR(20) NOT NULL CHECK (detected_status IN ('PROMULGATED','ENFORCED')),
    prev_mst        VARCHAR(40),
    new_mst         VARCHAR(40) NOT NULL,
    effective_date  DATE,
    original_url    TEXT NOT NULL,
    ai_summary      JSONB,
    ai_generated_at TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_ehs_law_updates_law ON ehs.law_updates (law_id, created_at DESC);

-- ISO 45001 / 14001 법정서류 관리대장 (날짜 상태 base_status 와 개정 플래그 law_flag 분리)
CREATE TABLE IF NOT EXISTS ehs.iso_docs (
    id                      UUID PRIMARY KEY,
    company_code            VARCHAR(10) NOT NULL DEFAULT 'AX',
    doc_code                VARCHAR(32) NOT NULL,
    site_code               VARCHAR(20) NOT NULL,
    title                   VARCHAR(200) NOT NULL,
    iso_std                 VARCHAR(10) NOT NULL CHECK (iso_std IN ('45001','14001')),
    iso_clause              VARCHAR(32) NOT NULL,
    legal_basis             TEXT NOT NULL DEFAULT '',
    cycle_type              VARCHAR(16) NOT NULL
                            CHECK (cycle_type IN ('MONTHLY','QUARTERLY','HALF_YEAR','YEARLY','EVENT')),
    last_completed_date     DATE,
    next_due_date           DATE,
    owner_emp_no            VARCHAR(40) NOT NULL DEFAULT '',
    manager_emp_no          VARCHAR(40) NOT NULL DEFAULT '',
    base_status             VARCHAR(16) NOT NULL DEFAULT 'NORMAL'
                            CHECK (base_status IN ('NORMAL','DUE_SOON','OVERDUE')),
    law_flag                VARCHAR(16) NOT NULL DEFAULT 'NONE'
                            CHECK (law_flag IN ('NONE','LAW_CHANGED')),
    notified_stage          SMALLINT NOT NULL DEFAULT -1
                            CHECK (notified_stage IN (-1, 0, 7, 14, 30)),
    last_overdue_alert_date DATE,
    needs_verification      BOOLEAN NOT NULL DEFAULT TRUE,
    evidence_attachment_id  UUID,
    note                    TEXT NOT NULL DEFAULT '',
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (company_code, doc_code, site_code)
);
CREATE INDEX IF NOT EXISTS idx_ehs_iso_docs_site ON ehs.iso_docs (company_code, site_code, base_status, law_flag);

-- ISO 서류와 법령(법·령·규칙) 다대다 연결 테이블
CREATE TABLE IF NOT EXISTS ehs.iso_doc_law_links (
    iso_doc_id  UUID NOT NULL REFERENCES ehs.iso_docs(id) ON DELETE CASCADE,
    law_id      VARCHAR(32) NOT NULL REFERENCES ehs.laws_master(law_id) ON DELETE CASCADE,
    PRIMARY KEY (iso_doc_id, law_id)
);
CREATE INDEX IF NOT EXISTS idx_ehs_iso_doc_law_links_law ON ehs.iso_doc_law_links (law_id);

-- 법령·ISO 모든 상태 변경 감사 로그
CREATE TABLE IF NOT EXISTS ehs.compliance_audit_logs (
    id          UUID PRIMARY KEY,
    entity_type VARCHAR(24) NOT NULL CHECK (entity_type IN ('LAW_MASTER','LAW_UPDATE','ISO_DOC')),
    entity_id   VARCHAR(80) NOT NULL,
    action      VARCHAR(40) NOT NULL,
    actor_sub   VARCHAR(100) NOT NULL,
    actor_name  VARCHAR(120) NOT NULL DEFAULT '',
    before_json JSONB,
    after_json  JSONB,
    comment     TEXT NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_ehs_compliance_audit_entity ON ehs.compliance_audit_logs (entity_type, entity_id, created_at DESC);

-- 국내 공장(P01~P03) 위주 ISO 45001/14001 법정서류 15종 초안 시드 (needs_verification = true)
-- 예시 법령ID는 신뢰하지 않으므로 laws_master 시드 없이 API 검색·확정 워크플로우로 연결한다.
INSERT INTO ehs.iso_docs (
    id, company_code, doc_code, site_code, title, iso_std, iso_clause,
    legal_basis, cycle_type, last_completed_date, next_due_date,
    owner_emp_no, manager_emp_no, base_status, law_flag, notified_stage, needs_verification, note
) VALUES
    ('11111111-4501-4000-8000-000000000001', 'AX', 'DOC-45-01', 'P01', '법규 준수 평가표', '45001', '9.1.2', '사내 절차서 [검증]', 'HALF_YEAR', CURRENT_DATE - INTERVAL '185 days', CURRENT_DATE - INTERVAL '5 days', 'EHS-001', 'MGR-P01', 'OVERDUE', 'NONE', 0, TRUE, '초안 조항(6.1.3→9.1.2 보완 반영)'),
    ('11111111-4502-4000-8000-000000000002', 'AX', 'DOC-45-02', 'P01', '위험성평가 결과서', '45001', '6.1.2', '산안법령 및 고용부 고시 [검증]', 'YEARLY', CURRENT_DATE - INTERVAL '355 days', CURRENT_DATE + INTERVAL '10 days', 'EHS-001', 'MGR-P01', 'DUE_SOON', 'NONE', -1, TRUE, '정기+수시 평가'),
    ('11111111-4503-4000-8000-000000000003', 'AX', 'DOC-45-03', 'P01', '산업안전보건위원회 회의록', '45001', '5.4', '산안법령 위원회 규정 [검증]', 'QUARTERLY', CURRENT_DATE - INTERVAL '60 days', CURRENT_DATE + INTERVAL '30 days', 'EHS-002', 'MGR-P01', 'DUE_SOON', 'NONE', -1, TRUE, ''),
    ('11111111-4504-4000-8000-000000000004', 'AX', 'DOC-45-04', 'P01', '관리책임자·관리감독자 선임', '45001', '5.3/7.2', '선임 사유 발생 시 기한 [검증]', 'EVENT', NULL, NULL, 'HR-001', 'MGR-P01', 'NORMAL', 'NONE', -1, TRUE, '이벤트 발생 시 만기 산정'),
    ('11111111-4505-4000-8000-000000000005', 'AX', 'DOC-45-05', 'P01', '순회점검 일지', '45001', '8.1/9.1', '사업 종류별 주기 [검증]', 'MONTHLY', CURRENT_DATE - INTERVAL '25 days', CURRENT_DATE + INTERVAL '5 days', 'EHS-002', 'MGR-P01', 'DUE_SOON', 'NONE', -1, TRUE, ''),
    ('11111111-4506-4000-8000-000000000006', 'AX', 'DOC-45-06', 'P02', '작업환경측정 결과', '45001', '9.1', '측정 대상·주기 조건 [검증]', 'HALF_YEAR', CURRENT_DATE - INTERVAL '120 days', CURRENT_DATE + INTERVAL '60 days', 'EHS-003', 'MGR-P02', 'NORMAL', 'NONE', -1, TRUE, '대상 공정별'),
    ('11111111-4507-4000-8000-000000000007', 'AX', 'DOC-45-07', 'P02', '건강진단 결과', '45001', '9.1', '직군별 주기 [검증]', 'YEARLY', CURRENT_DATE - INTERVAL '200 days', CURRENT_DATE + INTERVAL '165 days', 'EHS-003', 'MGR-P02', 'NORMAL', 'NONE', -1, TRUE, '직군별 인스턴스 분리 검토'),
    ('11111111-4508-4000-8000-000000000008', 'AX', 'DOC-45-08', 'P02', '정기 안전보건교육', '45001', '7.2', '교육 대상별 규정 [검증]', 'QUARTERLY', CURRENT_DATE - INTERVAL '75 days', CURRENT_DATE + INTERVAL '15 days', 'EHS-003', 'MGR-P02', 'DUE_SOON', 'NONE', -1, TRUE, ''),
    ('11111111-4509-4000-8000-000000000009', 'AX', 'DOC-45-09', 'P01', '경영방침·목표 이행점검', '45001', '5.1/9.3', '사내 기준', 'HALF_YEAR', CURRENT_DATE - INTERVAL '90 days', CURRENT_DATE + INTERVAL '90 days', 'EHS-001', 'MGR-P01', 'NORMAL', 'NONE', -1, TRUE, ''),
    ('11111111-4510-4000-8000-000000000010', 'AX', 'DOC-45-10', 'P02', '도급·용역 안전보건 평가', '45001', '8.1.4', '도급 관련 규정 [검증]', 'HALF_YEAR', CURRENT_DATE - INTERVAL '100 days', CURRENT_DATE + INTERVAL '80 days', 'EHS-003', 'MGR-P02', 'NORMAL', 'NONE', -1, TRUE, ''),
    ('11111111-4511-4000-8000-000000000011', 'AX', 'DOC-45-11', 'P03', '소방시설 점검', '45001', '8.2', '소방시설법령 [검증]', 'HALF_YEAR', CURRENT_DATE - INTERVAL '150 days', CURRENT_DATE + INTERVAL '30 days', 'EHS-004', 'MGR-P03', 'DUE_SOON', 'NONE', -1, TRUE, '작동/종합정밀 구분'),
    ('11111111-1401-4000-8000-000000000012', 'AX', 'DOC-14-01', 'P03', '환경 법규 준수 평가표', '14001', '9.1.2', '사내 절차서 [검증]', 'HALF_YEAR', CURRENT_DATE - INTERVAL '140 days', CURRENT_DATE + INTERVAL '40 days', 'ENV-001', 'MGR-P03', 'NORMAL', 'NONE', -1, TRUE, '초안 조항(6.1.3→9.1.2 보완 반영)'),
    ('11111111-1402-4000-8000-000000000013', 'AX', 'DOC-14-02', 'P01', '유해화학물질 시설 자체점검', '14001', '8.1', '화학물질관리법령 [검증]', 'MONTHLY', CURRENT_DATE - INTERVAL '32 days', CURRENT_DATE - INTERVAL '2 days', 'ENV-002', 'MGR-P01', 'OVERDUE', 'NONE', 0, TRUE, ''),
    ('11111111-1403-4000-8000-000000000014', 'AX', 'DOC-14-03', 'P03', '대기·수질 방지시설 운영일지', '14001', '8.1/9.1', '배출시설 인허가 조건 [검증]', 'MONTHLY', CURRENT_DATE - INTERVAL '20 days', CURRENT_DATE + INTERVAL '10 days', 'ENV-001', 'MGR-P03', 'DUE_SOON', 'NONE', -1, TRUE, ''),
    ('11111111-1404-4000-8000-000000000015', 'AX', 'DOC-14-04', 'P03', '폐기물 관리대장/실적보고', '14001', '8.1', '폐기물관리법령 [검증]', 'YEARLY', CURRENT_DATE - INTERVAL '300 days', CURRENT_DATE + INTERVAL '65 days', 'ENV-001', 'MGR-P03', 'NORMAL', 'NONE', -1, TRUE, '')
ON CONFLICT (company_code, doc_code, site_code) DO NOTHING;
