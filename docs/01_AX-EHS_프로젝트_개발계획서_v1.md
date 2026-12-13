# AX-EHS 시스템 개발 프로젝트 계획서 v1.0

| 항목 | 내용 |
|---|---|
| 문서 ID | EDP-PLAN-EHS-001 |
| 버전 | v1.0 (2026-12-14) |
| 대상 시스템 | **AX-EHS** (Enterprise Environment, Health & Safety System) |
| 상위 기준선 | `AX-EP-STD-001 v1.6`, `06_Platform_Standard_ADR_v1.md (v1.12)`, `MASTER_DATA_STANDARD.md (v1.4)`, `AX-EP/AGENTS.md` |
| 입력 문서 | [00_벤치마킹_및_구성요구사항.md](00_벤치마킹_및_구성요구사항.md) |
| 상태 | **Draft — 착수 게이트(G0) 및 플랫폼팀·사용자 승인 대기** |

본 계획서는 Enterprise Digital Platform 아키텍처 순서(`Business → Process → Domain → Data → Event → API → UI → Code`)에 따라 작성했다.

---

## 0. 기준선 정합성 검토 및 충돌 조정 (G0 확정 대상)

제공된 EHS 벤치마킹 구성안을 `AX-EP-STD-001 v1.6` 및 `06_Platform_Standard_ADR_v1.md`와 대조한 결과 아래 6건의 경계 조정이 필요하다. 구현 착수 전 `REQ-EHS-01`과 `REQ-EHS-02`를 통해 플랫폼팀 및 책임자 승인을 받는다.

| ID | 벤치마킹/제안 원안 | 기존 EP/Platform 기준선 | 표준 준수 조정안 |
|---|---|---|---|
| **C1** | `AX-EP + Rust` 기반 백엔드(IoT 스트림·웹 결재 분리) | `STD-ARC-02`(ADR-002)는 NestJS+Prisma 표준, `STD-ARC-10`에서 IMP·AMP·HRP·FPnMRP·CRM에 Rust 예외 허용 | **확정 (2026-12-14 사용자 지시)** — **Rust 2021 + Cargo Workspace(멀티 Crate)**로 개발 확정. `REQ-EHS-01`로 `STD-ARC-10` 레지스트리 등재. 웹 API(`ax-ehs-api`)와 IoT 수집(`ax-ehs-ingest`) 및 코어/도메인 Crate를 철저히 분리 |
| **C2** | 사업장(Site) 테이블에 국가코드·법규·타임존 직접 생성, 품목·설비·작업자 자체 관리 | `STD-ARC-11`/`STD-ARC-13` — 회사(`AX`)·사업장(`P01`~)·품목·거래처는 `MDM`, 설비·공정은 `MES`, 부서·사원은 `HRP`가 SSOT. 타 도메인 DB 직접 JOIN·FK·Dual Write 금지(`STD-ARC-07`) | 원천 마스터는 읽기 전용 Projection 테이블로 동기화(소비자 4대 불변식 준수). 국가·현지법규·타임존·사업부유형·CAS/SDS 등 EHS 고유 속성만 `ehs.*_profiles` Extension 테이블로 분리 소유 |
| **C3** | AI CCTV 안전장구 인식 및 현장 이상 감지 | `ADR-008`(AI Platform 분리 계층) — 도메인 서비스 내 AI 모델 내장 금지 | AI CCTV 추론은 AI Platform이 수행하고 AX-EHS는 CloudEvents(`com.ax.ai.ehs-vision-alert.detected.v1`)를 구독해 경보·조치 워크플로우만 처리 |
| **C4** | 중대재해법 결재선·작업허가(PTW) 승인 워크플로우 | `STD-AUTH-01~06`(자체 계정 금지), 전사 공통 결재는 `AX-AMP` 소관 | MVP(P1~P2)는 EHS 내부 경량 결재 상태 머신(`DRAFT→SUBMITTED→APPROVED/REJECTED`)으로 구현하되 승인자 조회·결재 이관 인터페이스를 분리해 향후 `AX-AMP` 결재 엔진으로 전환 대비 |
| **C5** | 프론트엔드 UI 스택 선택 | `STD-ARC-01`은 Next.js LTS + React 19 + TS + Tailwind 표준, Rust 모듈(`AX-CRM`·`AX-HRP`)은 정적 HTML+JS(`portal/`) 허용 | **확정 (2026-12-14 사용자 지시)** — **안 A(`STD-ARC-01` 준수 Next.js LTS + React 19 + TypeScript strict + Tailwind CSS, `apps/ehs-web`, `:3014`)** 확정. `ax-common.js`(`STD-UI-00~09`) 필수 로드 및 운영 배포 시 `output: 'standalone'` 적용 |
| **C6** | 글로벌 7개 사업장 경영 대시보드 및 EIS 연동 | `ADR-013`(관제·분석 도메인 비소유 원칙) | AX-EHS는 EHS 운영 대시보드와 집계 API/Event를 제공하고, 전사 경영 통합 KPI는 `AX-EIS`가 소비하도록 경계 분리 |

---

## 1. Business Architecture (비즈니스 목표 및 범위)

### 1.1 비즈니스 목표
- 국내 3개 사업장의 **중대재해처벌법·산업안전보건법·화학물질관리법·폐기물관리법** 의무이행 증적 자동화.
- 해외 4개 제조사업장(중국·베트남·미국·멕시코 등)의 **글로벌 표준 안전·화학물질·사고 집계** 체계 일원화.
- 글로벌 고객사(삼성·LG·EV/의료기기 OEM) 공급망 감사(RoHS · REACH · ESG/탄소발자국) 대응 데이터 확보.
- 배터리/ESS 화재·열폭주, 의료기기/FPCB 클린룸·유해화학물질, 수처리 필터 폐수·폐기물 등 **사업부 특화 고위험 리스크의 실시간 예방 관제**.

### 1.2 사업부·사업장 매트릭스

| 구분 | 대상 | 핵심 리스크 및 필수 모듈 |
|---|---|---|
| 국내 제조사업장 (3곳) | `P01`, `P02`, `P03` | 중대재해법 경영책임자 의무이행 점검, 공정별 위험성 평가, TBM(작업전회의), 도급업체 안전관리, 법정 서식(폐기물·대기·수질) |
| 해외 제조사업장 (4곳) | `P04`~`P07` | VelocityEHS형 글로벌 표준 사고/아차사고(LTIR/TRIR), SDS/화학물질 인벤토리, 현지 법규 체크리스트, 다국어·타임존 |
| 배터리/ESS 사업부 | 충방전·에이징 공정 | 온도·가스·열화상 이상 경보(`ax-ehs-ingest`), 특수 소화설비 점검, 고위험 작업허가(PTW) |
| 의료기기/FPCB 사업부 | 클린룸·화학 공정 | 클린룸 온습도·차압 모니터링, 에칭액·용제 입출고 대장(WMS/MES 연계), SDS/GHS 라벨 |
| 수처리 필터 사업부 | 수질·폐기물 공정 | 폐수·폐기물 위탁 처리 인계서(올바로시스템 연계 대비), 대기·수질 배출 실적 |

---

## 2. Process Architecture (핵심 E2E 업무 프로세스)

1. **P-EHS-01 위험성 평가 및 TBM** — 공정/설비(`MES` 마스터) 기준 위험요인 식별 → 위험도 산정(빈도×강도) → 개선대책 수립·승인 → 일일 작업전회의(TBM) 실시·참석 서명 → 미조치 항목 알림.
2. **P-EHS-02 사고·아차사고 대응 및 CAPA** — 현장 모바일/웹 신고 → 긴급 전파(알림 센터) → 원인 조사(5-Why) → 시정·예방조치(CAPA) 할당 및 기한 추적 → 사업장별 안전지표(LTIR/TRIR) 집계 및 EIS 전파.
3. **P-EHS-03 화학물질·SDS 및 규제 관리** — `MDM` 품목 등록 이벤트 수신 → 화학물질 여부 판별 → CAS No/SDS/GHS 유해성·RoHS/REACH 규제 프로파일 등록 → 입고/사용량 추적(WMS/MES 참조) → 법정 취급 대장 생성.
4. **P-EHS-04 고위험 작업허가(PTW) 및 도급관리** — 화기·밀폐·고소·전기·배터리 고전압 작업 신청 → 도급업체(`MDM` 거래처) 안전서류·작업자 교육 이수(`HRP` 연계) 확인 → 현장 안전조치 체크 → 승인·작업 개시 → 완료 확인·종료.
5. **P-EHS-05 환경·폐기물 및 ESG 배출 관리** — 폐기물 발생·보관·위탁 인계서 작성(올바로 연계 대비 스키마) → 대기·수질 측정값 기록 → 에너지·온실가스(Scope 1·2) 산정 → 법정 서식 및 고객사 ESG 리포트 출력.
6. **P-EHS-06 실시간 IoT/AI 이상 관제 및 비상 대응** — 센서(온도·가스·차압) 스트림 또는 AI Platform CCTV 이벤트 수신 → 임계치 판정 → 경보 발령 및 `AX_NOTIFICATIONS` 푸시 → 비상 대응 체크리스트 실행 → 사고/점검 이력 자동 연계.

---

## 3. Domain Architecture (Bounded Context 및 Rust Crate 분리)

과잉 설계를 막고 IoT 비동기 스트림과 웹 CRUD/결재의 장애 격리를 보장하기 위해 **Rust Cargo Workspace 멀티 Crate 구조**로 확정한다.

```text
AX-EHS/services/ (Cargo Workspace)
├── Cargo.toml                  # workspace members, 공통 의존성 버전 고정(axum 0.7, sqlx 0.8, tokio 1)
└── crates/
    ├── ehs-core                # [lib] 공통 DTO(camelCase·페이징), RFC 9457 Problem, CloudEvents, Keycloak JWKS JWT 가드
    ├── ehs-master-sync         # [lib] MDM·MES·HRP Projection 모델 및 소비자 4대 불변식(멱등·이중키·NOOP_STALE·Snapshot Pull)
    ├── ehs-forms               # [lib] JSON Schema 기반 다국가·법정 서식 동적 템플릿 파서·검증기
    ├── ehs-domain              # [lib] 6대 서브도메인 비즈니스 로직·상태머신(PTW·위험성평가·사고CAPA·화학물질·환경ESG)
    ├── ax-ehs-api              # [bin :4150] 웹 CRUD·결재·대시보드 REST API(Axum) + OpenAPI 계약 + Outbox 릴레이
    └── ax-ehs-ingest           # [bin] 비동기 IoT/센서 스트림(MQTT/HTTP/Redis Streams) 수집·임계치 판정·경보 발행
```

### 3.1 Crate 의존성 및 격리 규칙
- **단방향 의존성** — `ax-ehs-api`는 `ehs-domain`, `ehs-forms`, `ehs-master-sync`, `ehs-core`를 의존한다. `ax-ehs-ingest`는 `ehs-core`와 `ehs-master-sync`(설비·사업장 조회)만 의존한다.
- **실행 바이너리 상호 비의존** — `ax-ehs-api`와 `ax-ehs-ingest`는 서로 직접 의존하지 않으며, PostgreSQL(`ehs.safety_alerts`)과 CloudEvents 브로커를 통해서만 연계한다.
- **공통 검증** — 모든 변경은 `cargo clippy --workspace -- -D warnings && cargo test --workspace` 통과를 완료 조건으로 삼는다.

| 서브도메인 | 주요 애그리게이트 | 책임 |
|---|---|---|
| **Site & Compliance** | `SiteProfile`, `ComplianceCheck`, `FormTemplate`, `FormSubmission` | 7개 사업장 법규 프로파일, 중대재해법 의무이행, JSON 동적 서식 |
| **Safety & Risk** | `RiskAssessment`, `TbmRecord`, `WorkPermit(PTW)`, `ContractorSafety` | 위험성 평가, TBM, 고위험 작업허가, 도급업체 안전관리 |
| **Incident & CAPA** | `Incident`, `NearMiss`, `CorrectiveAction` | 사고·아차사고 신고, 조사, CAPA 추적, LTIR/TRIR 산출 |
| **Chemical & SDS** | `ChemicalProfile`, `SdsDocument`, `SubstanceRegulation`, `ChemUsageLog` | CAS/GHS/SDS, RoHS/REACH, 유해화학물질 취급 대장 |
| **Environment & ESG** | `WasteManifest`, `EmissionRecord`, `EsgMetric` | 폐기물 인계서(올바로 대비), 대기·수질 측정, 온실가스/ESG |
| **Monitoring & Alert** | `SensorThreshold`, `SafetyAlert`, `FacilityInspection` | 배터리/클린룸 경보, AI CCTV 이벤트 수신, 특수 소화설비 점검 |

---

## 4. Data Architecture (중앙 PostgreSQL 단일화 및 SSOT 준수)

### 4.1 DB 표준 (`STD-ARC-12`, `STD-ARC-11`)
- 중앙 PostgreSQL(`ax-postgres :15432`) `axedp` 데이터베이스 내 전용 스키마 **`ehs`**를 사용한다.
- 운영 환경 SQLite 및 로컬 파일 JSON 캐시를 금지한다.
- 모든 주요 테이블에 `company_code VARCHAR(10) NOT NULL DEFAULT 'AX'`와 `plant_code VARCHAR(20) NOT NULL`을 포함한다.
- 스키마 변경은 `migrations/YYYYMMDDNNNN_*.sql` 신규 파일로만 추가한다.

### 4.2 마스터데이터 Projection (읽기 전용, `STD-ARC-13`)

소비자 4대 불변식(`X-Internal-Event-Secret` 검증, `ehs.processed_events` 기반 `event_id` 멱등, 비즈니스 코드+SSOT UUID 이중 키 Upsert, `source_version` 단조 버전 가드 `NOOP_STALE`, `GET /api/v1/mdm/snapshot` Pull 부트스트랩)을 강제한다.

| 테이블 (`ehs.*`) | 원천 SSOT | 표준 이중 키 | 구독 이벤트 / 부트스트랩 |
|---|---|---|---|
| `plant_projections` | `MDM` (`mdm.plants`) | `company_code` + `plant_code` + `mdm_plant_id` | `com.ax.mdm.org.updated.v1`, snapshot Pull |
| `item_projections` | `MDM` (`mdm.items`) | `item_code` + `mdm_item_id` | `com.ax.mdm.item.{created,updated,deactivated}.v1` |
| `partner_projections` | `MDM` (`mdm.partners`) | `partner_code` + `mdm_partner_id` | `com.ax.mdm.partner.{created,updated}.v1` |
| `resource_projections` | `MES` (공정·설비) | `work_center_code` / `machine_code` + `mes_resource_id` | `com.ax.mes.resource.synced.v1` |
| `employee_projections` | `HRP` (부서·사원) | `emp_no`, `dept_code`, `keycloak_user_id` | `com.ax.hrp.{employee,department}.synced.v1` |

### 4.3 EHS 고유 테이블 (핵심 요약)
- `ehs.site_profiles` — `plant_code`(UK), `country_code`, `regulatory_regime`(KR_SAPA/CN/VN/US/MX), `timezone`, `business_unit`(BATTERY/MEDICAL_FPCB/WATER_FILTER/GENERAL).
- `ehs.form_templates` / `ehs.form_submissions` — `template_code`, `regime`, `version`, `schema_json`(JSONB), `payload_json`(JSONB), `approval_status`.
- `ehs.risk_assessments` / `ehs.risk_items` / `ehs.tbm_records` — 공정·설비 코드 참조, 위험도(likelihood×severity), 개선대책.
- `ehs.incidents` / `ehs.corrective_actions` — 사고유형, 중대재해 여부, 사업장, CAPA 담당자(`emp_no`)·기한·상태.
- `ehs.chemical_profiles` / `ehs.sds_documents` / `ehs.chemical_usage_logs` — `mdm_item_id` 참조, `cas_no`, `ghs_codes`, `rohs_reach_flags`(JSONB).
- `ehs.work_permits` — 고위험 작업유형(HOT_WORK/CONFINED/ELECTRICAL/HIGH_VOLTAGE_BATTERY), 도급업체(`mdm_partner_id`), 승인 상태.
- `ehs.waste_manifests` / `ehs.emission_records` — 폐기물 코드, 위탁업체(`mdm_partner_id`), 올바로 연계번호(`allbaro_slip_no`), 대기·수질·GHG 수치.
- `ehs.safety_alerts` / `ehs.facility_inspections` — 센서·AI CCTV 경보(`severity`, `source_type`, `ack_by`, `resolved_at`), 소화설비·클린룸 점검.
- `ehs.outbox_events` / `ehs.processed_events` — Outbox 발행 보장 및 멱등 소비 테이블.

---

## 5. Event Architecture (`STD-ARC-05`, CloudEvents 1.0)

모든 이벤트는 `packages/event-schema` 카탈로그에 선등록 후 사용한다.

### 5.1 발행 이벤트 (AX-EHS → Platform)

| 이벤트 타입 | 발행 시점 | 주요 소비자 |
|---|---|---|
| `com.ax.ehs.incident.reported.v1` | 사고·아차사고 등록/중대재해 격상 | `AX-EIS`, `AX-AMP`(알림), `Archive` |
| `com.ax.ehs.safety-alert.triggered.v1` | 배터리 열폭주·가스·클린룸 임계치 초과 | `AX-MES`(라인 인터락 참고), `AX-EIS`, `Archive` |
| `com.ax.ehs.work-permit.approved.v1` | 고위험 작업허가(PTW) 승인 완료 | `AX-MES`(작업장 현황), `Archive` |
| `com.ax.ehs.chemical.regulated.v1` | 유해화학물질·RoHS/REACH 규제 판정 변경 | `AX-PLM`, `AX-WMS`, `AX-QMS`, `Archive` |
| `com.ax.ehs.kpi.aggregated.v1` | 월별/일별 사업장 EHS·ESG 지표 마감 | `AX-EIS`, `Archive` |

### 5.2 구독 이벤트 (Platform → AX-EHS)
- `com.ax.mdm.{org.updated, item.created, item.updated, item.deactivated, partner.created, partner.updated}.v1`
- `com.ax.mes.resource.synced.v1`
- `com.ax.hrp.{employee.synced, department.synced}.v1`
- `com.ax.ai.ehs-vision-alert.detected.v1` (Phase 3 AI Platform CCTV 연계)

---

## 6. API & Security Architecture (`STD-ARC-04`, `STD-AUTH-01~06`)

### 6.1 API 표준
- Base Path — `/api/v1/ehs/*`, 헬스체크 `/api/v1/health/ready`, 내부 이벤트 수신 `/api/v1/internal/events/*`.
- 계약 우선(Contract-First) — `services/ax-ehs-api/openapi.yaml`을 코드보다 먼저 작성·커밋한다.
- 공통 응답 — JSON camelCase, `{"success": true, "data": ..., "meta": {"page", "size", "total"}}`.
- 오류 모델 — RFC 9457 Problem Details(`type`, `title`, `status`, `detail`, `instance`). DB 내부 오류 미노출.
- 쓰기 API — `Idempotency-Key` 헤더 필수 지원, 상태 변경은 동일 트랜잭션 내 `ehs.outbox_events` 기록.

### 6.2 인증 및 RBAC 권한 설계
- Keycloak Realm `ax-enterprise`, 공개 클라이언트 `ax-ehs-web`(Authorization Code + PKCE `S256`), scope `openid email profile ax-claims`.
- 모든 API(`/api/v1/health/ready` 제외)에 JWT 서명·만료·`roles`·`company_code` 검증 미들웨어 적용.

| 역할 (`roles` 클레임) | 대상 | 권한 범위 |
|---|---|---|
| `ehs:admin` | 본사 EHS 총괄 관리자 | 전 7개 사업장 조회·설정, 법정 서식 템플릿 관리, ESG 마감 |
| `ehs:site_manager` | 사업장 안전보건관리책임자 | 소속 `plant_code` 범위 내 위험성평가·PTW·사고 최종 승인 |
| `ehs:safety_officer` | 안전·보건 담당자 | 소속 `plant_code` 위험성평가, TBM, PTW 검토, 사고 조사·CAPA, 설비 점검 |
| `ehs:env_officer` | 환경·화학물질 담당자 | 화학물질/SDS, 폐기물 인계서, 대기·수질·GHG 배출 관리 |
| `ehs:inspector` | 현장 순찰자·작업반장 | 모바일/현장 점검, TBM 등록, 아차사고 신고, 경보 확인(Ack) |
| `platform:executive` | 경영진 (기존 역할 재사용) | 전 사업장 대시보드·ESG/안전 KPI 집계 읽기 전용 |

---

## 7. UI/UX Architecture (`STD-UI-00~09`)

### 7.1 공통 셸 준수
- 3단 구조 — GNB 헤더(`60px`, `#111b3d`, 브랜드 `AX-EHS` + `EHS HQ` 배지), 메뉴 탭바(`52px`, `#1b2a57`), 좌측 사이드바(`<aside>`, `#1b2a57`, 접기·폭 조절 `ax_sidebar_w`).
- `http://localhost:3010/ax-common.js` 1줄 로드 및 `window.AX_USER`, `window.AX_LOGOUT`, `window.AX_NOTIFICATIONS`, `data-ax-tools`, `data-ax-current-menu`, `aria-current="page"` 훅 연동.
- 다크 모드(`html.ax-dark` EIS 팔레트), 최근 접속 5개, `AX-EP` 버튼, MES 홈 SVG, 4대 사용자 메뉴, 종 알림 센터를 공통 스크립트에 위임하고 모듈 내 중복 구현 금지.
- 상단 컨텍스트 바에 **사업장(법인) 전환 필터(`P01`~`P07`, 전체)**를 두어 멀티사이트 드릴다운을 지원한다.

### 7.2 대분류 6탭 메뉴 구조 (깊이 2단계 이내)

| 탭 (1차) | 하위 메뉴 (LNB, 2차) | 화면 패턴 | 우선 단계 |
|---|---|---|---|
| **① EHS 홈 (집 SVG)** | 통합 현황판 · 나의 할 일(승인/CAPA/점검) · 실시간 경보 피드 | 카드형 + KPI 그리드 | P0 골격, P1~P3 데이터 |
| **② 안전·보건** | 위험성 평가 · 일일 TBM · 고위험 작업허가(PTW) · 도급업체 관리 · 중대재해법 의무이행 | 고밀도 그리드 + Slide-over | P1~P2 |
| **③ 사고·CAPA** | 사고/아차사고 신고 · 원인 조사 · 시정조치(CAPA) 추적 | 타임라인 + 상세 패널 | P1 |
| **④ 화학물질·SDS** | 화학물질 인벤토리 · SDS/GHS 라이브러리 · 취급 대장 · RoHS/REACH 규제 | 드릴다운 + Slide-over | P2 |
| **⑤ 환경·ESG** | 폐기물 인계서(올바로) · 대기/수질 배출 · 온실가스·ESG 리포팅 · 동적 법정 서식 | 고밀도 그리드 + 폼 빌더 | P2, P4 |
| **⑥ 현장 관제·점검** | 배터리/클린룸 센서 경보 · 특수 소화설비 점검 · AI CCTV 이벤트 이력 | 실시간 관제 보드 | P3 |

### 7.3 프론트엔드 스택 확정 (C5 — 안 A 확정)
- **확정 스택** — Next.js LTS + React 19 + TypeScript(strict) + Tailwind CSS (`apps/ehs-web`, 포트 `:3014`, `STD-ARC-01` 100% 준수).
- **운영 경량화** — 배포 및 통합 기동 시 `output: 'standalone'` 빌드를 사용해 Node 메모리와 기동 시간을 최소화한다.
- **공통 셸 연동** — 루트 `app/layout.tsx`에서 `next/script`(`afterInteractive`)로 `http://localhost:3010/ax-common.js`를 로드하고 `window.AX_USER`·`window.AX_LOGOUT`·`window.AX_NOTIFICATIONS` 훅을 연결한다(`STD-UI-07`).

---

## 8. 단계별 구현 로드맵 및 검증 기준 (목표 → 검증)

### Phase 0. 착수 게이트(G0) 및 플랫폼 온보딩 기반 (1주)
- **작업** — `REQ-EHS-01`(레지스트리·Rust ADR)·`REQ-EHS-02`(Keycloak `ax-ehs-web`·역할·MDM/HRP/MES 릴레이) 승인, 프론트엔드 스택(안 A/B) 확정, `axedp.ehs` 스키마 및 Cargo Workspace 골격, `openapi.yaml` 초안, 공통 셸(`ax-common.js`) 연동.
- **검증** — `/api/v1/health/ready` 200 OK, Keycloak PKCE 로그인 성공(`ax-claims` 확인), `ax-common.js` 9대 UI 규칙 점검, `cargo clippy --workspace -- -D warnings && cargo test --workspace` 통과.

### Phase 1. 멀티사이트 코어 및 안전 기본기 (3주)
- **작업** — `ehs-master-sync`(MDM 사업장·품목·거래처, MES 공정·설비, HRP 사원·부서 Projection + 소비자 4대 불변식), 7개 사업장 프로파일(`site_profiles`), 위험성 평가, TBM, 사고·아차사고·CAPA CRUD.
- **검증** — `scripts/verify-master-sync.sh`에 `ehs` 대상 추가 후 대사 PASS, 멱등/구버전(`NOOP_STALE`) 단위·통합 테스트 통과, 국내 3공장·해외 4공장 컨텍스트 전환 확인.

### Phase 2. 화학물질·PTW·환경·동적 법정서식 엔진 (3주)
- **작업** — JSON Schema 기반 동적 서식 엔진(`ehs-forms`), 중대재해법 의무이행 체크리스트, 고위험 작업허가(PTW) 및 도급관리, 화학물질/SDS/취급대장, 폐기물 인계서(올바로 연계 대비)·대기·수질 배출 관리.
- **검증** — 국내 법정 서식 3종 + 해외 표준 체크리스트 2종을 코드 수정 없이 JSON 템플릿만으로 렌더링·제출 성공, PTW 상태 전이 및 RBAC 403 차단 테스트 통과.

### Phase 3. 배터리·클린룸 IoT 관제 및 AI CCTV 연계 (2주)
- **작업** — `ax-ehs-ingest` 비동기 스트림 Crate 구현(충방전실 온도·가스, 클린룸 온습도·차압), 임계치 초과 시 `safety_alerts` 생성 및 `AX_NOTIFICATIONS`·CloudEvents 발행, 특수 소화설비 점검, AI Platform CCTV 이벤트 구독 핸들러.
- **검증** — 모의 센서 스트림 부하 테스트 시 웹 API(`ax-ehs-api`) 응답 지연 무영향 확인, 경보 발생→알림 센터 표시→조치(Ack/Resolve)→사고 이력 연계 E2E 통과.

### Phase 4. 글로벌 ESG 리포팅·EIS 연계 및 E2E 관통 검증 (2주)
- **작업** — RoHS/REACH 고객사 감사 리포트, Scope 1·2 온실가스 집계, `AX-EIS` KPI 이벤트 발행, `AX-EP` 포털 카드·GNB 정식 배치, 전 항목 E2E 관통 테스트(`ADR-022` P-B5~P-B8 기준).
- **검증** — 우회 없는 실제 연동 관통 테스트 통과, `AX-EP-STD-001` 8장 온보딩 체크리스트 12개 항목 100% 완료 및 9장 준수 현황표 등재.

---

## 9. 잔여 리스크 및 완화 전략

| 리스크 | 영향 | 완화 방안 |
|---|---|---|
| 해외 4개 공장 현지 법규 요구사항 변동 | 서식·체크리스트 재작업 | P2 동적 JSON 템플릿 엔진(`ehs-forms`)으로 양식·검증 규칙을 데이터화 |
| IoT 센서 대량 유입으로 인한 DB 부하 | 웹 결재 API 지연 | `ax-ehs-ingest` Crate 분리 + 임계치 초과 경보 위주 PG 적재(원시 시계열은 필요 시 전용 TSDB 분리) |
| 플랫폼팀 선행 작업(Keycloak·릴레이) 지연 | 인증·동기화 통합 검증 지연 | 로컬 Keycloak 시드 및 Mock 이벤트 픽스처로 P1 병행 개발, 승인 즉시 실연동 전환 |
| 올바로시스템 등 외부 공공 API 연계 규격 미확정 | 폐기물 모듈 일정 지연 | MVP는 올바로 표준 필드를 수용한 인계서 CRUD + 엑셀/CSV 내보내기로 구축, 외부 연계 어댑터는 후속 플러그인화 |
