# AX-EHS E2E 테스트 시나리오 북 (`v1.3.0`)

- **대상 버전**: `AX-EHS v1.3.0` (`4c0184a` 이후)
- **기계적 추출 라우트**: `apps/ehs-web/src/app/**/page.tsx` **12개** (`/`, `/safety`, `/incidents`, `/chemicals`, `/environment`, `/monitoring`, `/compliance`, `/msds-view`, `/playbooks`, `/manual`, `/login`, `/auth/callback`)
- **OpenAPI 경로 수**: `openapi.yaml` 기준 **61개 경로**(설명문 62개 표기 불일치 발견 → 본 문서에서 실제 집계치 61개로 정정)

## 1. 영역별 E2E 시나리오

| ID | 영역 | 화면 경로 | 절차 | 데이터 | 기대 결과 | 상태 |
|---|---|---|---|---|---|---|
| `SC-01` | 공통 셸/인증 | `/`, `/login`, `/auth/callback` | Keycloak PKCE `S256` 코드→토큰 교환, 7대+2 탭 및 5개 언어 전환 | `ax-ehs-web` | HTTP 200, KO→EN 실시간 변경, 심각 콘솔 오류 0건 | 통과 (`e2e-keycloak-flow.sh`, `e2e-playwright-ui.mjs`) |
| `SC-02` | 위험성평가 8단계 | `/safety` | AI 초안(`PENDING`) 추가 → 전이 차단 확인 → 리뷰/참여/SoD 승인 | `P01` 위험성평가 | `GUARD_FAILED` 409, 작성자≠승인자 강제, `rev` 증가 | 통과 (`cargo test`, 라이브 API) |
| `SC-03` | 사고·CAPA·지표 | `/incidents` | 사고 등록(+Outbox) → CAPA 할당·완료 → LTIR/TRIR 집계 | `P01` 사고 | `CLOSED`, `TRIR = (n×200000)/h` 일치 | 통과 (`e2e-keycloak-flow.sh`, `benchmark::tests`) |
| `SC-04` | 화학물질·QR MSDS | `/chemicals`, `/msds-view` | SDS PDF 첨부 → SHA-256 일치 → QR 조회 → 재발급 후 구 토큰 404 | `CAS 7705-08-0` | 화이트리스트 필드만 응답, 구 토큰 404 | 통과 (`e2e-keycloak-flow.sh`, `risk_flow::tests`) |
| `SC-05` | 환경·ESG·동적서식 | `/environment` | JSON 동적 서식 제출·승인, 배출/폐기물, RoHS/REACH 감사 바 | 5종 템플릿 | `APPROVED`, CSV(UTF-8 BOM) 출력 | 통과 (`e2e-keycloak-flow.sh`, `csv.test.mjs`) |
| `SC-06` | IoT/MQTT 관제 | `/monitoring` | `ax-mqtt` 토픽 발행(`73.4℃`) → 경보 적재 → Ack/Resolve | `ehs/P01/BAT-AGE-01/temperature_c` | `CRITICAL`/`OPEN` + Outbox 1건 자동 생성 | 통과 (`ax-mqtt` 실연동) |
| `SC-07` | 법령·ISO·SAPA | `/compliance` | `daily-check` 1·2차 호출(중복 방지), SAPA 증빙 판정, 서브탭 전환 | ISO 15종 / SAPA 9종 | 1차 6건 적재, 2차 0건, 서브탭 전환 정상 | 통과 (`daily-check` 실검증, Playwright) |
| `SC-08` | 플레이북·설명서 | `/playbooks`, `/manual` | 상단 메뉴 클릭, 메뉴 경로 링크 전수 검증, ID 유일성 검사 | `guidesRegistry.ts` | 깨진 링크 0건, 중복 ID 0건 | 통과 (`guides.test.mjs`, Playwright) |
| `SC-09` | 폐쇄망 정적 자원 | 전체 | `verify-offline-assets.sh` 실행 | `src/**` | 외부 CDN URL 참조 0건 | 통과 |
| `SC-10` | 실 외부 API 키 | `/compliance` | `LAW_OC`·`GEMINI_API_KEY` 실호출 및 기준선 0알림 | 미설정 | `simulation` 모드로 안전 동작 | **미확인** (사용자 키 연동 보류 지시) |

## 2. 발견 사항 및 조치 내역

| ID | 분류 | 화면·파일 | 현상 | 근거 | 조치 |
|---|---|---|---|---|---|
| `F-01` | 중기 | `openapi.yaml` | 설명문 "62개 라우트" vs 실제 `^  /api/` 경로 **61개** | `grep -c '^  /api/' openapi.yaml` | 시나리오 북에 실 집계치 61개 명시 |
| `F-02` | 단기 | `EhsShell.tsx` | 상단 메뉴에 플레이북/사용설명서 진입점 없음 | 코드 근거 | `/playbooks`, `/manual` 메뉴 및 5개 언어 키 추가 |
| `F-03` | 단기 | `tests/` | 레지스트리 링크/ID 정합성 회귀 테스트 없음 | 코드 근거 | `tests/guides.test.mjs` 추가 |
