# AX-EHS Keycloak SSO·역할 및 마스터 이벤트 릴레이 프로비저닝 요청

| 항목 | 내용 |
|---|---|
| 문서 ID | REQ-EHS-02 |
| 버전 | v1.0 (2026-12-14) |
| 요청 주체 | AX-EHS |
| 수신 | 플랫폼팀 · AX-IMP(전산팀 MIS) |
| 근거 규칙 | `AX-EP-STD-001 v1.6` 5장(`STD-AUTH-01~06`) · `STD-ARC-13` · `MASTER_DATA_STANDARD.md v1.4` |

---

## 1. Keycloak 클라이언트 프로비저닝 (`ax-ehs-web`)

- Realm — `ax-enterprise`
- Client ID — `ax-ehs-web` (공개 클라이언트, Authorization Code + PKCE `S256`)
- Default Client Scope — `openid`, `email`, `profile`, `ax-claims`
- Valid Redirect URIs — `http://localhost:3014/auth/callback` (운영 도메인 추가 예정)
- Post Logout Redirect URIs — `http://localhost:3014`
- Web Origins — `http://localhost:3014`, `http://localhost:3010`
- 반영 위치 — `AX-Platform/platform/infra/keycloak/seed-web-sso-clients.sh` 및 realm export

## 2. Keycloak Realm 역할 추가 (`ehs:*`)

| 역할명 | 설명 | 비고 |
|---|---|---|
| `ehs:admin` | 본사 EHS 총괄 관리자 (전 7개 사업장·서식 템플릿·ESG 마감) | 신규 |
| `ehs:site_manager` | 사업장 안전보건관리책임자 (소속 `plant_code` 최종 승인) | 신규 |
| `ehs:safety_officer` | 안전·보건 담당자 (위험성평가·TBM·PTW·사고조사·CAPA) | 신규 |
| `ehs:env_officer` | 환경·화학물질 담당자 (SDS·폐기물·대기/수질·GHG) | 신규 |
| `ehs:inspector` | 현장 순찰자·작업반장 (현장 점검·TBM·아차사고 신고·경보 확인) | 신규 |
| `platform:executive` | 경영진 (전 사업장 EHS/ESG KPI 조회) | 기존 재사용 |

- `ax-claims` 스코프에 `company_code`(`AX`), `plant_code`(`P01`~`P07`), `roles` 클레임이 정상 포함되는지 확인을 요청한다.

## 3. 마스터데이터 이벤트 릴레이 추가 (`start-wsl-all.sh`)

AX-EHS가 `STD-ARC-13` 소비자 4대 불변식을 충족하도록 아래 릴레이 맵에 `ehs` 대상 추가를 요청한다.

| 원천 | 이벤트 | AX-EHS 수신 엔드포인트 (`X-Internal-Event-Secret` 검증) |
|---|---|---|
| `MDM` | `com.ax.mdm.org.updated.v1` | `http://127.0.0.1:4150/api/v1/internal/events/mdm-org-updated` |
| `MDM` | `com.ax.mdm.item.created.v1`, `updated.v1` | `http://127.0.0.1:4150/api/v1/internal/events/mdm-item-upserted` |
| `MDM` | `com.ax.mdm.item.deactivated.v1` | `http://127.0.0.1:4150/api/v1/internal/events/mdm-item-deactivated` |
| `MDM` | `com.ax.mdm.partner.created.v1`, `updated.v1` | `http://127.0.0.1:4150/api/v1/internal/events/mdm-partner-upserted` |
| `HRP` | `com.ax.hrp.employee.synced.v1` | `http://127.0.0.1:4150/api/v1/internal/events/hrp-employee-synced` |
| `HRP` | `com.ax.hrp.department.synced.v1` | `http://127.0.0.1:4150/api/v1/internal/events/hrp-department-synced` |
| `MES` | `com.ax.mes.resource.synced.v1` | `http://127.0.0.1:4150/api/v1/internal/events/mes-resource-synced` |

## 4. 검증 기준 (프로비저닝 완료 후)

- `ax-ehs-web` PKCE 로그인 시 `openid email profile ax-claims` 토큰 발급 및 `ehs:*` 역할 검증 성공.
- 포털(`:3010`)에서 AX-EHS 카드 클릭 시 `:3014` 진입 및 `ax-common.js` 공통 헤더·알림·사용자 메뉴 정상 표시.
- `scripts/verify-master-sync.sh`에 `ehs` 대사 항목 편입 후 PASS 확인.
