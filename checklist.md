# AX-EHS 온보딩 및 단계별 체크리스트

근거 기준은 `AX-EP-STD-001 v1.7` 8장(신규 모듈 온보딩 체크리스트) 및 [01_AX-EHS_프로젝트_개발계획서_v1.md](docs/01_AX-EHS_프로젝트_개발계획서_v1.md)다.

## A. 착수 게이트(G0) 및 플랫폼 선행 요청

- [x] `REQ-EHS-01` 승인 — 레지스트리 등록(Web `3014`, API `4150`, `ax-ehs-web`, 스키마 `ehs`, 이벤트 토큰 `ehs`) 및 `STD-ARC-10`(Rust) 편입 완료 (`dev-standards.md v1.7`)
- [x] `REQ-EHS-02` 승인 — Keycloak `ax-ehs-web`(PKCE `S256`)·`ehs:*` 5종 역할·MDM/HRP 릴레이 맵 반영 완료
- [x] 프론트엔드 스택 확정 — 안 A(Next.js LTS + React 19 + TS + Tailwind, `STD-ARC-01`) 확정 (2026-12-14)
- [x] 독립 Git 저장소 분리 — `AX-EHS` 로컬 독립 Git 저장소 초기화 완료 (원격 URL 확정 시 서브모듈 등록)
- [x] `AX-EP` 포털(`all-in-one-portal/index.html`) 및 `ax-common.js` `MODULE_ACCESS_LIST`에 `EHS` 배치 완료

## B. AX-EP-STD-001 8장 신규 모듈 온보딩 체크리스트 (12개 필수)

- [x] 3장 레지스트리에 포트(`3014`/`4150`), 클라이언트 ID(`ax-ehs-web`), 스키마(`ehs`), 이벤트 토큰(`ehs`)을 등록했다.
- [x] Keycloak client(`ax-ehs-web`, PKCE `S256`)를 `seed-web-sso-clients.sh`에 반영했다.
- [x] 루트 레이아웃에 `http://localhost:3010/ax-common.js` 한 줄을 추가했다(`STD-UI-07`).
- [x] 헤더는 `<header>`, 메뉴 탭은 `<nav>`로 구성하고 홈 탭(MES 집 SVG)을 첫 항목에 두었다(`STD-UI-00`, `STD-UI-05`).
- [x] `window.AX_USER`, `window.AX_LOGOUT` 훅을 구현했다(`STD-UI-06`).
- [x] 사이드바(`<aside>`) 머리글 구조와 공지·알람 훅(`window.AX_NOTIFICATIONS`)을 확인하고, 자체 최근 바·알람 종·사용자 표시·로그아웃 버튼을 중복 배치하지 않았다(`STD-UI-01`, `STD-UI-08`, `STD-UI-09`).
- [x] 로그인 화면은 Keycloak 로그인 버튼 한 개로 구성했다(`STD-AUTH-01`).
- [x] OpenAPI 3.1 계약(`openapi.yaml v0.5.0`)과 CloudEvents 1.0 스키마를 코드보다 먼저 커밋했다(`STD-ARC-04`, `STD-ARC-05`).
- [x] 관통 테스트를 우회 없이 실제 연동으로 수행하고 결과를 기록했다(`STD-ARC-08`).
- [x] `ax-postgres :15432` 전용 스키마 `axedp.ehs`를 구성하고 운영 환경에서 SQLite·파일 캐시 의존을 제거했다(`STD-ARC-12`).
- [x] 표준 마스터데이터 SSOT 이벤트 수신 4대 불변식(`company_code=AX`, 이중 키, 멱등, 단조 버전)을 구현하고 `scripts/verify-master-sync.sh` 대사를 통과했다(`PASS=63 FAIL=0`, `STD-ARC-11`, `STD-ARC-13`).
- [x] `dev-standards.md` 9장 준수 현황표에 `AX-EHS` 행을 `적용`으로 갱신했다.

## C. Phase별 개발 마일스톤

### P0. 기반 구축
- [x] `AX-EHS/services/` Cargo Workspace(`ehs-core`, `ehs-master-sync`, `ehs-forms`, `ehs-domain`, `ax-ehs-api`, `ax-ehs-ingest`) 초기화
- [x] `axedp.ehs` 초기 마이그레이션(`202612140001_init_ehs_schema.sql`) 및 `openapi.yaml` 초안 커밋
- [x] Keycloak JWT 검증 미들웨어 및 RFC 9457 오류 모델 구현
- [x] 공통 UI 셸(`apps/ehs-web`, 6탭·LNB·사업장 컨텍스트 전환 필터·`ax-common.js`·Keycloak 단일 로그인) 골격 구축

### P1. 멀티사이트 코어 및 안전 기본기
- [x] MDM(사업장·품목·거래처)·HRP(사원) Projection 실 DB 동기화(소비자 4대 불변식) 구현 및 통합 검증
- [x] 7개 사업장 `site_profiles` 시드(`202612140002_p1_safety_core.sql`) 및 컨텍스트 필터 연동
- [x] 위험성 평가·TBM·사고/아차사고(Outbox 발행)·CAPA API 및 Next.js 화면(`/safety`, `/incidents`) 구현

### P2. 화학물질·PTW·환경·동적 서식
- [x] `ehs-forms` JSON Schema 동적 서식 엔진 실 DB 연동(국내 3종 + 해외 2종 템플릿 시드 `202612140003`)
- [x] 고위험 작업허가(PTW) 상태 머신 및 `APPROVED` Outbox 발행 API 구현
- [x] 화학물질 인벤토리·SDS·RoHS/REACH API(`Outbox` 포함) 및 `/chemicals` 화면 구현
- [x] 폐기물 인계서(올바로 대비)·동적 서식 `/environment` 화면 및 API 구현

### P3. IoT 관제 및 AI CCTV 연계
- [x] `ax-ehs-ingest`(:4151) 비동기 스트림 수집기·임계치 마스터(`202612140004`)·PG 경보/Outbox 적재 구현
- [x] 배터리 충방전실·클린룸 경보 대시보드(`/monitoring`) 및 Ack/Resolve API 구현
- [x] 특수 소화설비·클린룸 점검 API 및 화면 구현
- [x] AI Platform CCTV 이벤트(`com.ax.ai.ehs-vision-alert.detected.v1`) 멱등 수신 핸들러 구현(ADR-008)

### P4. ESG·EIS 연계 및 E2E 완료
- [x] RoHS/REACH·Scope 1·2 온실가스 배출 API(`/emissions`) 및 전사·사업장별 EHS·ESG KPI 집계 API(`/analytics/kpi`) 구현
- [x] `AX-EIS`/Archive 연계용 KPI 이벤트 발행(`/analytics/kpi/publish`) 및 `ehs.outbox_events` HTTP 릴레이 워커 구현·검증
- [x] Frontend ↔ Backend 실 API 관통 및 Keycloak PKCE `/auth/callback` 구현 (Phase 4B)
- [x] `start-wsl-all.sh` 기동 편입(`:4150`·`:4151`·`:3014`) 및 전사 마스터 동기화 대사 완료 (`PASS=63 FAIL=0`, Phase 4C)
