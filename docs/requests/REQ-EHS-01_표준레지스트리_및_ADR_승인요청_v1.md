# AX-EHS 표준 레지스트리 등록 및 ADR 편입 요청

| 항목 | 내용 |
|---|---|
| 문서 ID | REQ-EHS-01 |
| 버전 | v1.0 (2026-12-14) |
| 요청 주체 | AX-EHS |
| 수신 | 플랫폼팀(EA) · AX-IMP(전산팀 MIS) |
| 근거 규칙 | `AX-EP-STD-001 v1.6` 1장·2장(`STD-ARC-10`~`13`)·3장·8장, `06_Platform_Standard_ADR_v1.md` |

---

## 1. 요청 배경

국내외 7개 제조사업장(배터리/ESS · 의료기기/FPCB · 수처리 필터) 통합 관리를 위한 신규 모듈 **AX-EHS** 착수에 앞서 `AX-EP-STD-001 v1.6` 3장 레지스트리 선등록과 아키텍처 경계 ADR 편입을 요청한다.

## 2. 플랫폼 레지스트리 등록 요청 (`dev-standards.md` 3장 · 9장)

| 모듈 | Web | API | Keycloak client | DB / 스키마 | 이벤트 토큰 | 비고 |
|---|---|---|---|---|---|---|
| **AX-EHS** | `3014` | `4150` | `ax-ehs-web` | PG `axedp.ehs` | `ehs` | Next.js LTS(`STD-ARC-01`) + Rust Cargo Workspace(`STD-ARC-10`) · 독립 Git |

- **포털 카드 배치 제안** — `all-in-one-portal/index.html` 기간 업무 시스템 그룹 내 `AX-QMS` 인접 배치(품질·환경·안전 연계 동선 고려).
- **접근 목록** — `ax-common.js` `MODULE_ACCESS_LIST`에 `EHS` 추가 요청.

## 3. 표준 개정 및 ADR 편입 요청 (ADR-026 후보)

### 3.1 `STD-ARC-10` Rust 적용 대상 확대 (확정 반영)
- 사용자 지시(2026-12-14)에 따라 AX-EHS는 **Rust 2021 + Cargo Workspace 멀티 Crate**(`ehs-core`, `ehs-master-sync`, `ehs-forms`, `ehs-domain`, `ax-ehs-api`, `ax-ehs-ingest`)로 개발을 확정했다.
- `AX-CRM`, `AX-HRP`, `AX-IMP`, `AX-AMP`, `AX-FPnMRP`와 동일하게 `STD-ARC-10`(Rust · Axum · sqlx, `STD-ARC-02` 예외) 적용 대상에 **AX-EHS** 등재를 요청한다.

### 3.2 EHS 데이터 소유권 경계 확정
- **읽기 전용 Projection 소비** — 회사·사업장·품목·거래처(`MDM`), 공정·설비(`MES`), 부서·사원(`HRP`).
- **AX-EHS 단일 소유(SoR)** — 사업장 EHS 법규 프로파일(`site_profiles`), 위험성 평가·TBM, 사고·아차사고·CAPA, 화학물질 SDS/GHS/규제 프로파일, 고위험 작업허가(PTW), 폐기물 인계서·환경 배출·ESG 지표, 안전 경보·설비 점검 이력.
- **AI CCTV 비전 경계(`ADR-008`)** — 모델 추론은 AI Platform 소유, AX-EHS는 `com.ax.ai.ehs-vision-alert.detected.v1` 구독만 수행.

### 3.3 신규 CloudEvents 카탈로그 등록 (`packages/event-schema`)
- `com.ax.ehs.incident.reported.v1`
- `com.ax.ehs.safety-alert.triggered.v1`
- `com.ax.ehs.work-permit.approved.v1`
- `com.ax.ehs.chemical.regulated.v1`
- `com.ax.ehs.kpi.aggregated.v1`

## 4. 회신 필요 항목

1. Web `3014` · API `4150` 포트 및 `axedp.ehs` 스키마 확정 여부.
2. `STD-ARC-10` Rust 적용 대상에 `AX-EHS` 등재 승인 여부(프론트엔드는 `STD-ARC-01` Next.js LTS 확정).
