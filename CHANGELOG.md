# Changelog — AX-EHS

## [v1.3.0] - 2026-12-30

### 주요 구현
- **벤치마킹 Top 4 기능 보완 100% 달성 (`202612300005_benchmark_100_completion.sql`)**
  - **이지스EHS 보완**: 중대재해처벌법(SAPA) 시행령 제4·5조 9대 의무이행 자가진단(`ehs.sapa_obligation_checks`, 증빙+점검일 기반 실시간 이행률 계산) 및 ISO 법정서류 `[검증]` 확정 해제(`POST /api/v1/ehs/compliance/iso-docs/:id/verify`), `/compliance` SAPA 패널 연동.
  - **SK쉴더스 SUMiT 보완**: 비상 대응 체크리스트·모의훈련 이력(`ehs.emergency_drills`, `/monitoring` 패널), `ax-ehs-ingest` MQTT 토픽 브리지(`POST /api/v1/ingest/mqtt-bridge`, `ehs/{plant}/{machine}/{metric}`).
  - **VelocityEHS 보완**: 사고 5-Why 원인조사·휴업일수(`root_cause_5why`, `lost_time_days`, `is_recordable`) 및 글로벌 표준 안전지표 **LTIR / TRIR** 산출 API(`GET /api/v1/ehs/analytics/safety-rates`) + `/incidents` KPI 바.
  - **SpheraCloud EHS 보완**: 고위험 작업허가(PTW) 작업 전 안전 체크리스트·도급 검증 API(`POST /api/v1/ehs/work-permits/:id/checklist`) 및 글로벌 고객사 감사 대응 RoHS/REACH·ISO·폐기물·배출 통합 매트릭스(`GET /api/v1/ehs/analytics/esg-audit`) + `/environment` 요약 바.
- **OpenAPI `v1.5.0`** (총 62개 라우트) 및 버전관리 진척 리포트 `v1.3.0` 스냅샷 추가.

## [v1.2.0] - 2026-12-30

### 주요 구현
- **법령 개정 자동 확인 & ISO 45001/14001 법정서류 주기 알림 (`/compliance`, `929b70d`)** — PostgreSQL `ehs` 5개 테이블 신설, 국내 공장(`P01`–`P03`) 15종 ISO 초안 서류 시드, 정책 (B) 고정 주기 만기 재계산, `notified_stage` 중복 방지·7일 지연 재알림, `law.go.kr` 단건·배열 JSON 정규화 및 `GEMINI_API_KEY` 마스킹, `alerts/feed` 연동, `ISO_DOC` 증빙 첨부 지원.
- **2단계 3축 통합 상태 봉투·위험성평가 8단계·QR 공개 MSDS·사용자 승인 (`0b3a02a`)** — `workflow_state`/`flags[]`/`rev` 통합 상태, `ehs.risk_criteria`·`ehs.user_change_requests` 신설, 8단계 위험성평가 상태머신(`DRAFT → ... → CLOSED`, `baseRev` 409 충돌, 가드 강제, SoD 작성자≠승인자, 시뮬레이션 AI 초안), 무인증 QR 공개 MSDS 화이트리스트(`GET /api/v1/public/msds/:qr_token`, IP당 분당 60회 제한), `/msds-view` 안전 렌더링 화면 및 `scripts/verify-offline-assets.sh` 외부 CDN 0건 검증.
- **UI 워크플로우 연결** — `/safety` 위험성평가 테이블 8단계 조작 패널(`AI 초안`, `→ 다음단계`, `rev`, 가드/충돌 메시지), `/chemicals` `QR 라벨 열기` 링크(`/msds-view?t=...`) 및 `QR 재발급` 버튼.

## [v1.1.0] - 2026-12-30

### 주요 구현
- **Keycloak 실토큰 E2E 관통 스위트 (`scripts/e2e-keycloak-flow.sh`)** — `ax-ehs-web` PKCE `S256` 실토큰 기반 전 도메인 15개 시나리오 자동 검증 및 `ehs-core` `JwtVerifier` `RwLock` 데드락 버그 수정.
- **법정 증적 첨부파일 모듈 (`ehs.attachments`)** — SDS PDF·사고 현장 사진·도급 서류 멀티파트 업로드·다운로드 API(MIME 화이트리스트·10MiB 제한·SHA-256 해시·경로 탐색 차단) 및 공통 `AttachmentPanel` UI.
- **실시간 경보 알림 피드 & `AX-AMP` 위임 어댑터** — `GET /api/v1/ehs/alerts/feed`(15초 주기 `window.AX_NOTIFICATIONS` 동기화) 및 `GET /api/v1/ehs/approvals/delegate`(AMP 미기동 시 안전 폴백).
- **글로벌 5개국어 다국어(`ko`/`en`/`zh`/`vi`/`es`) & IoT 배치 수집** — 국내 3·해외 4(중국·베트남·미국·멕시코) 사업장 5개 언어 전환·`ax-prefs-change` 연동·키 정합성 테스트, `ax-ehs-ingest` `POST /api/v1/ingest/readings/batch`(최대 500건/요청).

## [v1.0.0] - 2026-12-30

### 주요 구현
- **P0 기반 구축** — Rust 2021 6-Crate Cargo Workspace(`ehs-core`, `ehs-master-sync`, `ehs-forms`, `ehs-domain`, `ax-ehs-api`, `ax-ehs-ingest`), Next.js 16 standalone 웹 셸(`STD-UI-00~09`, `ax-common.js`), 중앙 PostgreSQL(`axedp.ehs`, `STD-ARC-12`).
- **P1 멀티사이트 코어·안전** — 국내 3·해외 4 총 7개 제조사업장 프로파일 시드, MDM·HRP 마스터 Projection 동기화(소비자 4대 불변식 + Snapshot Pull), 위험성 평가(승인·마감 포함), 일일 TBM, 사고·아차사고(Outbox 발행)·CAPA 할당·완료.
- **P2 화학물질·PTW·환경·동적 서식** — JSON Schema 동적 서식 엔진(국내 3종·해외 2종 템플릿 + 제출 이력/검토), 고위험 작업허가(PTW) 상태 머신 및 Outbox 발행, 화학물질·SDS·RoHS/REACH 규제 및 유해화학물질 입출고·취급 대장, 폐기물 인계서(올바로 연계 대비).
- **P3 IoT 관제·AI CCTV** — `ax-ehs-ingest`(:4151) 배터리·클린룸 비동기 임계치 경보 및 Outbox 적재, 경보 Ack/Resolve, 특수 소화설비 점검(부적합 시 자동 경보 폐루프), AI Platform CCTV 이벤트 멱등 수신(`ADR-008`).
- **P4 ESG·EIS·표준 온보딩·운영** — Scope 1·2 배출·EHS/ESG 통합 KPI 집계 및 Outbox HTTP 릴레이 워커, Keycloak PKCE `S256` `/auth/callback`, 전 탭 UTF-8 BOM CSV 내보내기, `STD-ARC-04` `Idempotency-Key` 멱등 캐시, OpenAPI `v1.0.0` (30개 라우트 계약 테스트), 운영 Dockerfile 2종 및 GitHub Actions CI.

### 검증 요약
- Rust `cargo clippy --workspace --all-targets -- -D warnings` (Zero Warnings) 및 `cargo test --workspace` (12 passed / 0 failed).
- Next.js `npm test` (1/1 PASS), `tsc --noEmit` (0 errors), `next build` (10/10 페이지 PASS).
- 전사 마스터 동기화 대사 `scripts/verify-master-sync.sh` (`PASS=63 FAIL=0`) 및 `scripts/smoke-ehs.sh` (`PASS=12 FAIL=0`).
