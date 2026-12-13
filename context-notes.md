# AX-EHS 작업 컨텍스트 노트

## 1. 기준선 조사 결과 (2026-12-14)

- **최신 개발 표준 규칙집** — `AX-Platform/platform/apps/all-in-one-portal/dev-standards.md` (`AX-EP-STD-001 v1.6`, 2026-12-14).
  - `STD-ARC-11` — 회사코드 `AX`, 기본 사업장 `P01`(다사업장 확장), 법인·사업장 SSOT는 `MDM`(`mdm.companies`, `mdm.plants`).
  - `STD-ARC-12` — 전 모듈 운영 DB는 중앙 PostgreSQL(`ax-postgres :15432`) 단일화. 운영 환경 SQLite·로컬 파일 캐시 금지.
  - `STD-ARC-13` — 영역별 SSOT(MDM·WMS·MES·HRP·QMS) 및 소비자 4대 불변식(`X-Internal-Event-Secret`, `event_id` 멱등, 이중 키 Upsert, `NOOP_STALE` 단조 버전, Snapshot Pull)과 `scripts/verify-master-sync.sh` 대사.
  - `STD-ARC-10` — Rust(Axum·SQLx) 예외 적용 모듈은 IMP, AMP, HRP, FPnMRP, CRM 5종이며, AX-EHS 편입 시 표준 개정 요청 필요.
- **표준 ADR** — `Project_document/06_Platform_Standard_ADR_v1.md` (v1.12, ADR-001~025).
- **기준정보 표준** — `docs/orchestrator/MASTER_DATA_STANDARD.md` (v1.4, PASS 59 / FAIL 0).
- **유사 신규 온보딩 선례** — `AX-HRP`(벤치마킹→기능분류/개발계획→외부 요청서 X1~X3), `AX-PM`(`REQ-PM-SSO-001`), `AX-CRM`(Rust `STD-ARC-10` 편입 및 `ax-crm-web` PKCE 완료).

## 2. 포트 및 식별자 배정 근거

기존 `dev-standards.md` 3장 및 `start-wsl-all.sh` 사용 포트 대조 결과 충돌 없는 미사용 포트를 선택했다.
- 사용 중 Web 포트 — `3000`~`3013`, `5183` → **AX-EHS Web `3014` 제안**.
- 사용 중 API 포트 — `4000`~`4140`(10단위), `8000`, `8080`, `8081` → **AX-EHS API `4150` 제안**.
- DB 스키마 — `axedp.ehs` (기존 `mdm`, `erp`, `wms`, `plm`, `crm`, `qms`, `ppmrp`, `scm`, `hrp`, `amp`, `imp`, `eis`, `pm`과 비중복).
- Keycloak Client — `ax-ehs-web` (`ax-{code}-web` 규칙 준수).

## 3. 비간섭 경계 준수 사항

- `AX-Platform/platform/apps/all-in-one-portal/dev-standards.md`, `index.html`, `ax-common.js`, `infra/keycloak/seed-web-sso-clients.sh`, `start-wsl-all.sh`는 플랫폼/IMP 소유이므로 직접 수정하지 않고 `docs/requests/`에 요청서를 작성했다.
- `CLAUDE.md` 및 `.claude/`는 Claude 소유 자산이므로 `AX-EHS` 내에도 임의 생성하지 않았다(필요 시 사용자·Claude 지시에 따라 생성).

## 4. 확정 및 미해결 결정사항

### 확정
- **백엔드 개발 방식(C1)** — Rust 2021 + Cargo Workspace 멀티 Crate(`ehs-core`, `ehs-master-sync`, `ehs-forms`, `ehs-domain`, `ax-ehs-api`, `ax-ehs-ingest`) 확정(2026-12-14 사용자 지시).
- **프론트엔드 스택(C5)** — 안 A(`STD-ARC-01` 정합 Next.js LTS + React 19 + TypeScript strict + Tailwind CSS, `apps/ehs-web`, `output: 'standalone'`) 확정(2026-12-14 사용자 지시).
- **Git 저장소 전략** — `AX-EHS` 독립 Git 저장소(`main` 브랜치)로 분리 확정(2026-12-14 사용자 지시). 원격 저장소 URL 확정 시 `AX-EP` 서브모듈 등록 진행.

### 확인 필요
1. **포트·포털 배치** — Web `3014`, API `4150`, 포털 카드 배치 위치(예: 기간 업무 시스템 `QMS` 인접 배치) 최종 승인.
2. **원격 저장소 URL** — GitHub 원격 생성 후 `origin` 연결 및 `AX-EP` `.gitmodules` 등록 여부.
