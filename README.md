# AX-EHS

AX-EHS는 국내외 7개 제조사업장(국내 3 · 해외 4)과 다품종 사업부(배터리/ESS · 의료기기/FPCB · 환경/수처리 필터)의 환경(Environment)·보건(Health)·안전(Safety) 업무를 통합 관리하는 스마트 EHS 시스템이다.

본 시스템은 `AX-EP-STD-001 v1.6`, `06_Platform_Standard_ADR_v1.md (v1.12)`, `docs/orchestrator/MASTER_DATA_STANDARD.md (v1.4)` 기준선을 준수하여 설계·구축한다.

## 표준 배치 요약 (승인 요청 대상)

| 항목 | 표준안 | 근거 |
|---|---|---|
| 모듈 코드 | `AX-EHS` | 신규 기간 업무 시스템 |
| Web 포트 | `3014` (Next.js LTS · `apps/ehs-web`, `output: 'standalone'`) | `STD-ARC-01` · 사용자 확정 |
| API 포트 | `4150` (`127.0.0.1`) | `AX-EP-STD-001` 3장 미사용 포트 |
| Keycloak Client | `ax-ehs-web` (Authorization Code + PKCE `S256`) | `STD-AUTH-01` |
| 데이터베이스 | 중앙 PostgreSQL(`ax-postgres :15432`) `axedp` 내 전용 스키마 `ehs` | `STD-ARC-12` |
| 이벤트 토큰 | `ehs` (`com.ax.ehs.{entity}.{action}.v1`) | `STD-ARC-05` |
| 기준정보 회사코드 | `company_code = AX`, 기본 사업장 `P01` (다사업장 `P01`~`P07` 확장) | `STD-ARC-11`, `STD-ARC-13` |
| 백엔드 스택 | **확정** — Rust 2021 · Cargo Workspace 멀티 Crate (`ehs-core`, `ehs-master-sync`, `ehs-forms`, `ehs-domain`, `ax-ehs-api`, `ax-ehs-ingest`) · Axum 0.7 · sqlx 0.8 · Tokio | 사용자 확정 (`STD-ARC-10` 등재) |
| 저장소 전략 | 독립 Git 저장소 (https://github.com/greeme99/AX-EHS · `main` 브랜치 · GitHub Actions CI) | 사용자 확정 |

## 실행 및 검증 명령

```bash
# 1. Rust 6-Crate Zero-Warning 린트 및 단위 테스트 (12 tests)
cd services && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace

# 2. Next.js 16 타입체크 및 standalone 프로덕션 빌드
cd apps/ehs-web && npm run typecheck && npm run build

# 3. 전 구간(:4150 API · :4151 Ingest · :3014 Web · STD-UI-07) 원클릭 E2E 스모크 검증
bash scripts/smoke-ehs.sh
```

## 사용자 가이드

상단 `사용자 가이드` 버튼에서 **E2E 시나리오 · Playbook · 사용설명서** 3탭을 본다(`STD-UI-10`). 플레이북 체크 진도는 로그인 계정에 저장한다(`GET/PATCH /api/v1/me/playbook-progress`).

- 진도 테이블: `services/crates/ax-ehs-api/migrations/202701010001_playbook_progress.sql` 적용이 필요하다.
- E2E 결과는 개발 환경 기준이다. 법령 동기화(`LAW_OC`), IoT MQTT 경보, 위험성평가 최종 승인·종결은 미확인이다.

## 위험성평가 승인 통제

- 승인 경로는 8단계 상태 전이(`POST /api/v1/ehs/risk-workflow/{id}/transition`)뿐이다. 우회하던 `/risk-assessments/{id}/review` API와 `빠른승인` 버튼은 삭제했다.
- `상세 입력`에서 AI 제안 검토, 대책·담당자·기한·증빙, 잔여 위험, 근로자 참여를 저장한다.
- 작성자는 자기 평가를 승인할 수 없다. 승인 후에는 결과 공유 기록만 가능하고, 종결·취소 후에는 수정할 수 없다.

## 프로젝트 문서

- [00. 벤치마킹 및 구성 요구사항](docs/00_벤치마킹_및_구성요구사항.md)
- [01. AX-EHS 프로젝트 개발계획서 v1.0](docs/01_AX-EHS_프로젝트_개발계획서_v1.md)
- [온보딩 및 단계별 체크리스트](checklist.md)
- [작업 컨텍스트 노트](context-notes.md)
- [요청서 1. 표준 레지스트리 및 ADR 승인 요청](docs/requests/REQ-EHS-01_표준레지스트리_및_ADR_승인요청_v1.md)
- [요청서 2. Keycloak SSO 및 역할·릴레이 프로비저닝 요청](docs/requests/REQ-EHS-02_Keycloak_SSO_및_역할_프로비저닝_요청_v1.md)

## 단계별 추진 현황

| 단계 | 범위 | 상태 |
|---|---|---|
| P0 | 기획·표준 정합성 확정, 레지스트리·Keycloak·ADR 요청, 스캐폴딩 | 완료 |
| P1 | 멀티사이트 코어(7개 사업장 프로파일, 마스터 동기화, 사고·아차사고, 위험성평가·TBM) | 완료 |
| P2 | 화학물질/SDS, 고위험작업허가(PTW), 동적 법정서식 엔진, 환경·폐기물(올바로 연계 대비) | 완료 |
| P3 | 배터리/클린룸 IoT 비동기 관제(`ax-ehs-ingest` :4151), AI Platform CCTV 이벤트 연동 | 완료 |
| P4 | ESG/EIS KPI 집계·Outbox 릴레이, Next.js 실 API·PKCE 관통, 전사 온보딩 (`PASS=63 FAIL=0`) | 완료 |
