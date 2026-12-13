# AGENTS.md (AX-EHS)

상위 `../AGENTS.md`(AX-EP 워크스페이스 하네스)와 자동 병합된다. 이 파일은 AX-EHS의 스택·경계·규칙만 다룬다.

## 개요
국내외 7개 제조사업장 및 다품종 사업부(배터리/ESS · 의료기기/FPCB · 수처리 필터)를 통합 관리하는 스마트 EHS 시스템이다. 독립 Git 저장소(`AX-EHS`, `main` 브랜치)로 운영하며 커밋은 이 저장소에서 수행한다.

## 표준 기준선
- `AX-Platform/platform/apps/all-in-one-portal/dev-standards.md` (`AX-EP-STD-001 v1.6`)
- `Project_document/06_Platform_Standard_ADR_v1.md` (v1.12)
- `docs/orchestrator/MASTER_DATA_STANDARD.md` (v1.4)

## 목표 스택 및 경계
- Backend — **확정 (Rust + Cargo Workspace 멀티 Crate)**. Rust 2021, Axum 0.7, sqlx 0.8(PostgreSQL), Tokio. 포트 `4150`(`127.0.0.1` 바인딩). 라이브러리 Crate(`ehs-core`, `ehs-master-sync`, `ehs-forms`, `ehs-domain`)와 실행 바이너리 Crate(`ax-ehs-api`, `ax-ehs-ingest`)를 분리한다(`STD-ARC-10` 등재).
- Frontend — **확정 (안 A, `STD-ARC-01`)**. Next.js LTS + React 19 + TypeScript(strict) + Tailwind CSS (`apps/ehs-web`, 포트 `3014`, `output: 'standalone'`). 루트 `layout.tsx`에서 `http://localhost:3010/ax-common.js`를 필수로 로드한다(`STD-UI-00~09`).
- DB — 중앙 PostgreSQL(`ax-postgres :15432`) `axedp` 내 전용 스키마 `ehs`(`STD-ARC-12`). 운영 환경 SQLite 및 로컬 파일 캐시를 금지한다.
- 인증 — Keycloak(`ax-enterprise`) OIDC PKCE(`ax-ehs-web`, scope `openid email profile ax-claims`). 자체 사용자 테이블과 비밀번호 로그인을 금지한다(`STD-AUTH-01~06`).
- AI/관제 경계 — CCTV·비전 AI 모델은 AX-EHS에 내장하지 않고 AI Platform 발행 이벤트를 구독한다(`ADR-008`).

## 데이터 소유권(SSOT) 금지 규칙
- 회사·사업장·품목·거래처는 `MDM`, 공정·설비는 `MES`, 부서·사원은 `HRP`가 SSOT다(`STD-ARC-13`).
- AX-EHS는 위 마스터를 읽기 전용 Projection으로만 동기화하며 소비자 4대 불변식(`X-Internal-Event-Secret`, `event_id` 멱등, 비즈니스 코드+SSOT UUID 이중 키 Upsert, `NOOP_STALE` 단조 버전 가드, `GET /api/v1/mdm/snapshot` Pull 부트스트랩)을 준수한다.
- 타 도메인 스키마 직접 JOIN, 외부 FK, Dual Write를 금지한다(`STD-ARC-07`).

## 코딩 및 운영 규칙
- API 계약(`openapi.yaml`)과 CloudEvents 스키마를 구현 전에 먼저 커밋한다(`STD-ARC-04`, `STD-ARC-05`).
- 오류 응답은 RFC 9457(Problem Details) 형식을 따르고 DB 상세 오류를 노출하지 않는다.
- SQL은 `sqlx` 파라미터 바인딩만 사용하고 스키마 변경은 신규 마이그레이션 파일로만 추가한다.
- 법정 서식과 다국어 양식은 코드에 하드코딩하지 않고 JSON 템플릿 엔진으로 분리한다.
- 한국어 문장 끝에는 콜론을 쓰지 않는다.
- 빌드 및 테스트는 WSL 환경 내부에서 `cargo clippy --workspace -- -D warnings && cargo test --workspace`로 실행한다.
