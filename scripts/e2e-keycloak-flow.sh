#!/usr/bin/env bash
# Keycloak OIDC PKCE(S256) 실토큰 발급 및 AX-EHS 전 6대 도메인 실 DB E2E 관통 검증 스크립트다 (ADR-022 준수).
set -euo pipefail

python3 - <<'PY'
import base64, hashlib, http.cookiejar, json, os, re, secrets, sys, urllib.error, urllib.parse, urllib.request

KC = os.environ.get("KEYCLOAK_BASE", "http://localhost:8081")
REALM = os.environ.get("KEYCLOAK_REALM", "ax-enterprise")
API = os.environ.get("EHS_API_BASE", "http://127.0.0.1:4150")
ADMIN_USER = os.environ.get("KEYCLOAK_ADMIN", "admin")
ADMIN_PW = os.environ.get("KEYCLOAK_ADMIN_PASSWORD", "admin")

E2E_USER = f"ehs-e2e-{secrets.token_hex(4)}"
E2E_PW = f"Ehs!{secrets.token_hex(8)}"
E2E_TAG = f"E2E-{secrets.token_hex(4)}"

passed = 0
failed = 0
created = {}

def check(label, cond, detail=""):
    global passed, failed
    if cond:
        print(f"[PASS] {label}")
        passed += 1
    else:
        print(f"[FAIL] {label} :: {detail}")
        failed += 1

def http_json(url, method="GET", data=None, headers=None, form=False):
    hdrs = dict(headers or {})
    body = None
    if data is not None:
        if form:
            body = urllib.parse.urlencode(data).encode()
            hdrs.setdefault("Content-Type", "application/x-www-form-urlencoded")
        else:
            body = json.dumps(data).encode()
            hdrs.setdefault("Content-Type", "application/json")
    req = urllib.request.Request(url, data=body, headers=hdrs, method=method)
    try:
        with urllib.request.urlopen(req, timeout=15) as resp:
            raw = resp.read().decode()
            return resp.status, (json.loads(raw) if raw else None)
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, raw

# 1. Keycloak Admin 토큰 발급 및 임시 E2E 사용자 생성 (STD-AUTH-05: 종료 시 삭제)
st, tok = http_json(
    f"{KC}/realms/master/protocol/openid-connect/token",
    method="POST",
    data={"client_id": "admin-cli", "username": ADMIN_USER, "password": ADMIN_PW, "grant_type": "password"},
    form=True,
)
assert st == 200, f"admin token failed: {st} {tok}"
admin_hdr = {"Authorization": f"Bearer {tok['access_token']}"}

user_id = None
try:
    st, _ = http_json(
        f"{KC}/admin/realms/{REALM}/users",
        method="POST",
        headers=admin_hdr,
        data={
            "username": E2E_USER,
            "email": f"{E2E_USER}@ax.local",
            "enabled": True,
            "emailVerified": True,
            "firstName": "EHS",
            "lastName": "E2E",
            "attributes": {"company_code": ["AX"], "plant_code": ["P01"]},
            "credentials": [{"type": "password", "value": E2E_PW, "temporary": False}],
        },
    )
    assert st == 201, f"create E2E user failed: {st}"
    _, users = http_json(f"{KC}/admin/realms/{REALM}/users?username={E2E_USER}&exact=true", headers=admin_hdr)
    user_id = users[0]["id"]

    # ehs:admin 역할 부여
    _, role_obj = http_json(f"{KC}/admin/realms/{REALM}/roles/ehs:admin", headers=admin_hdr)
    st, _ = http_json(
        f"{KC}/admin/realms/{REALM}/users/{user_id}/role-mappings/realm",
        method="POST",
        headers=admin_hdr,
        data=[{"id": role_obj["id"], "name": role_obj["name"]}],
    )
    assert st in (200, 204), f"assign role failed: {st}"

    # 2. 실제 Authorization Code + PKCE S256 플로우 수행 (ax-ehs-web)
    verifier = base64.urlsafe_b64encode(secrets.token_bytes(32)).rstrip(b"=").decode()
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=").decode()
    redirect_uri = "http://localhost:3014/auth/callback"

    class NoRedirect(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, req, fp, code, msg, headers, newurl):
            return None

    cj = http.cookiejar.CookieJar()
    opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj), NoRedirect())

    auth_qs = urllib.parse.urlencode({
        "client_id": "ax-ehs-web",
        "response_type": "code",
        "scope": "openid email profile ax-claims",
        "redirect_uri": redirect_uri,
        "code_challenge": challenge,
        "code_challenge_method": "S256",
    })
    with opener.open(f"{KC}/realms/{REALM}/protocol/openid-connect/auth?{auth_qs}", timeout=15) as r:
        login_html = r.read().decode()
        set_cookies = r.headers.get_all("Set-Cookie") or []
    cookie_hdr = "; ".join(c.split(";", 1)[0] for c in set_cookies)

    m = re.search(r'id="kc-form-login"[^>]*action="([^"]+)"', login_html) or re.search(r'action="([^"]+login-actions/authenticate[^"]*)"', login_html)
    assert m, "Keycloak login form action not found"
    action_url = m.group(1).replace("&amp;", "&")

    login_req = urllib.request.Request(
        action_url,
        data=urllib.parse.urlencode({"username": E2E_USER, "password": E2E_PW, "credentialId": ""}).encode(),
        headers={"Content-Type": "application/x-www-form-urlencoded", "Cookie": cookie_hdr},
        method="POST",
    )
    try:
        resp = opener.open(login_req, timeout=15)
        raise AssertionError(f"Expected 302 redirect, got HTTP {resp.status}: {resp.read().decode()[:300]}")
    except urllib.error.HTTPError as e:
        if e.code not in (302, 303):
            raise AssertionError(f"Expected redirect, got {e.code}: {e.read().decode()[:400]}")
        loc = e.headers.get("Location", "")
    code = urllib.parse.parse_qs(urllib.parse.urlparse(loc).query).get("code", [""])[0]
    check("Keycloak PKCE S256 Authorization Code 발급", bool(code), loc)

    st, token_resp = http_json(
        f"{KC}/realms/{REALM}/protocol/openid-connect/token",
        method="POST",
        data={
            "grant_type": "authorization_code",
            "client_id": "ax-ehs-web",
            "code": code,
            "redirect_uri": redirect_uri,
            "code_verifier": verifier,
        },
        form=True,
    )
    check("Keycloak PKCE S256 Access Token 교환", st == 200 and "access_token" in token_resp, str(token_resp))
    auth_hdr = {"Authorization": f"Bearer {token_resp['access_token']}"}

    # 3. 전 6대 도메인 실 DB 관통 검증
    st, res = http_json(f"{API}/api/v1/ehs/sites", headers=auth_hdr)
    check("1. GET /ehs/sites (7개 사업장)", st == 200 and len(res["data"]) == 7, str(res))

    idem = f"idem-{E2E_TAG}"
    st1, r1 = http_json(
        f"{API}/api/v1/ehs/risk-assessments",
        method="POST",
        headers={**auth_hdr, "Idempotency-Key": idem},
        data={
            "plantCode": "P01", "workCenterCode": "BAT-AGE-01", "title": f"{E2E_TAG} 열폭주 평가",
            "hazardFactor": "셀 단락", "likelihood": 3, "severity": 5, "mitigationPlan": "온도 인터락",
        },
    )
    st2, r2 = http_json(
        f"{API}/api/v1/ehs/risk-assessments",
        method="POST",
        headers={**auth_hdr, "Idempotency-Key": idem},
        data={
            "plantCode": "P01", "workCenterCode": "BAT-AGE-01", "title": f"{E2E_TAG} 열폭주 평가",
            "hazardFactor": "셀 단락", "likelihood": 3, "severity": 5, "mitigationPlan": "온도 인터락",
        },
    )
    check("2. POST /risk-assessments + Idempotency-Key 멱등", st1 == 201 and st2 == 201 and r1["data"]["id"] == r2["data"]["id"], f"{st1}/{st2}")
    created["risk_id"] = r1["data"]["id"]

    st, rev = http_json(
        f"{API}/api/v1/ehs/risk-assessments/{created['risk_id']}/review",
        method="POST", headers=auth_hdr, data={"nextStatus": "APPROVED"},
    )
    check("3. POST /risk-assessments/:id/review (APPROVED)", st == 200 and rev["data"]["status"] == "APPROVED", str(rev))

    st, inc = http_json(
        f"{API}/api/v1/ehs/incidents",
        method="POST", headers=auth_hdr,
        data={
            "plantCode": "P01", "incidentType": "NEAR_MISS", "isSerious": False,
            "title": f"{E2E_TAG} 케이블 마모", "description": "사전 발견",
            "occurredAt": "2026-12-30T01:00:00Z",
        },
    )
    check("4. POST /incidents (+Outbox)", st == 201, str(inc))
    created["incident_id"] = inc["data"]["id"]

    st, capa = http_json(
        f"{API}/api/v1/ehs/incidents/{created['incident_id']}/capas",
        method="POST", headers=auth_hdr,
        data={"actionTitle": f"{E2E_TAG} 케이블 교체", "ownerEmpNo": "EMP-001", "dueDate": "2026-12-31"},
    )
    check("5. POST /incidents/:id/capas", st == 201, str(capa))
    st, done = http_json(f"{API}/api/v1/ehs/capas/{capa['data']['id']}/complete", method="POST", headers=auth_hdr)
    check("6. POST /capas/:id/complete (CLOSED)", st == 200 and done["data"]["status"] == "CLOSED", str(done))

    st, ptw = http_json(
        f"{API}/api/v1/ehs/work-permits",
        method="POST", headers=auth_hdr,
        data={
            "plantCode": "P01", "permitType": "HIGH_VOLTAGE_BATTERY", "workLocation": f"{E2E_TAG} B동",
            "validFrom": "2026-12-30T01:00:00Z", "validTo": "2026-12-30T09:00:00Z",
        },
    )
    created["ptw_id"] = ptw["data"]["id"]
    st_s, _ = http_json(f"{API}/api/v1/ehs/work-permits/{created['ptw_id']}/transition", method="POST", headers=auth_hdr, data={"nextStatus": "SUBMITTED"})
    st_a, _ = http_json(f"{API}/api/v1/ehs/work-permits/{created['ptw_id']}/transition", method="POST", headers=auth_hdr, data={"nextStatus": "APPROVED"})
    check("7. PTW 생성 → SUBMITTED → APPROVED (+Outbox)", st == 201 and st_s == 200 and st_a == 200)

    st, chem = http_json(
        f"{API}/api/v1/ehs/chemicals",
        method="POST", headers=auth_hdr,
        data={
            "plantCode": "P02", "itemCode": f"RM-{E2E_TAG}", "chemicalName": "E2E Etchant",
            "casNo": "7705-08-0", "sdsVersion": "v1.0", "rohsCompliant": True, "reachSvhc": True,
        },
    )
    created["chem_id"] = chem["data"]["id"]
    st_u, _ = http_json(
        f"{API}/api/v1/ehs/chemicals/{created['chem_id']}/usage",
        method="POST", headers=auth_hdr,
        data={"txType": "IN", "quantity": 50.0, "unit": "L", "workNote": E2E_TAG},
    )
    check("8. 화학물질(REACH SVHC) 등록 + 취급대장 IN 기록", st == 201 and st_u == 201)

    st, sub = http_json(
        f"{API}/api/v1/ehs/form-submissions",
        method="POST", headers=auth_hdr,
        data={
            "plantCode": "P01", "templateCode": "KR_SAPA_OBLIGATION", "templateVersion": 1,
            "payloadJson": {"plantCode": "P01", "inspectorEmpNo": "EMP-001", "checkedAt": "2026-12-30", "budgetExecuted": True},
        },
    )
    created["sub_id"] = sub["data"]["id"]
    st_r, _ = http_json(f"{API}/api/v1/ehs/form-submissions/{created['sub_id']}/review", method="POST", headers=auth_hdr, data={"decision": "APPROVED"})
    check("9. 동적 법정서식 검증·제출 → APPROVED", st == 201 and st_r == 200)

    st, insp = http_json(
        f"{API}/api/v1/ehs/inspections",
        method="POST", headers=auth_hdr,
        data={
            "plantCode": "P01", "machineCode": f"M-{E2E_TAG}", "facilityType": "FIRE_SUPPRESSION",
            "inspectedAt": "2026-12-30", "result": "FAIL", "notes": E2E_TAG,
        },
    )
    created["insp_id"] = insp["data"]["id"]
    _, alerts = http_json(f"{API}/api/v1/ehs/alerts?plantCode=P01", headers=auth_hdr)
    auto_alert = next((a for a in alerts["data"] if a.get("machineCode") == f"M-{E2E_TAG}"), None)
    if auto_alert:
        created["alert_id"] = auto_alert["id"]
        st_ack, _ = http_json(f"{API}/api/v1/ehs/alerts/{auto_alert['id']}/ack", method="POST", headers=auth_hdr)
        st_res, _ = http_json(f"{API}/api/v1/ehs/alerts/{auto_alert['id']}/resolve", method="POST", headers=auth_hdr)
        check("10. 설비점검 FAIL → 자동경보 → ACK → RESOLVED 폐루프", st == 201 and st_ack == 200 and st_res == 200)
    else:
        check("10. 설비점검 FAIL → 자동경보 → ACK → RESOLVED 폐루프", False, "auto alert not found")

    st, kpi = http_json(f"{API}/api/v1/ehs/analytics/kpi", headers=auth_hdr)
    check("11. GET /analytics/kpi 전사 집계", st == 200 and kpi["data"]["totalSites"] == 7, str(kpi))

    # 12. 법정 증적 첨부파일(SDS PDF) multipart 업로드 → 다운로드 바이트 일치 검증
    boundary = "----AxEhsE2eBoundary"
    pdf_bytes = b"%PDF-1.4 AX-EHS E2E SDS SAMPLE\n%%EOF"
    mp_parts = [
        f"--{boundary}\r\nContent-Disposition: form-data; name=\"plantCode\"\r\n\r\nP02\r\n".encode(),
        f"--{boundary}\r\nContent-Disposition: form-data; name=\"entityType\"\r\n\r\nCHEMICAL_SDS\r\n".encode(),
        f"--{boundary}\r\nContent-Disposition: form-data; name=\"entityId\"\r\n\r\n{created['chem_id']}\r\n".encode(),
        f"--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"sds-{E2E_TAG}.pdf\"\r\nContent-Type: application/pdf\r\n\r\n".encode() + pdf_bytes + b"\r\n",
        f"--{boundary}--\r\n".encode(),
    ]
    up_req = urllib.request.Request(
        f"{API}/api/v1/ehs/attachments",
        data=b"".join(mp_parts),
        headers={**auth_hdr, "Content-Type": f"multipart/form-data; boundary={boundary}"},
        method="POST",
    )
    with urllib.request.urlopen(up_req, timeout=15) as r:
        up_res = json.loads(r.read().decode())
        up_st = r.status
    att_id = up_res["data"]["id"]
    created["att_id"] = att_id
    dl_req = urllib.request.Request(f"{API}/api/v1/ehs/attachments/{att_id}/download", headers=auth_hdr)
    with urllib.request.urlopen(dl_req, timeout=15) as r:
        dl_bytes = r.read()
    check("12. 법정 증적 SDS PDF 업로드 → SHA256·다운로드 바이트 일치", up_st == 201 and dl_bytes == pdf_bytes, f"st={up_st}")

    st_f, feed = http_json(f"{API}/api/v1/ehs/alerts/feed?plantCode=P01", headers=auth_hdr)
    st_d, dlg = http_json(f"{API}/api/v1/ehs/approvals/delegate?empNo=EMP-001", headers=auth_hdr)
    check(
        "13. /alerts/feed (STD-UI-09) 및 /approvals/delegate (AMP 안전 폴백)",
        st_f == 200 and isinstance(feed["data"], list) and st_d == 200 and dlg["data"]["effectiveApproverEmpNo"] == "EMP-001",
        f"{st_f}/{st_d} {dlg}",
    )

finally:
    if user_id:
        http_json(f"{KC}/admin/realms/{REALM}/users/{user_id}", method="DELETE", headers=admin_hdr)

# 테스트 데이터 정리 SQL 출력용 파일 기록
with open("/tmp/ehs-e2e-cleanup.json", "w") as f:
    json.dump({"tag": E2E_TAG, "created": created}, f)

print(f"=== KEYCLOAK E2E SUMMARY: PASS={passed} FAIL={failed} ===")
sys.exit(0 if failed == 0 else 1)
PY

# 테스트 데이터 중앙 PG 정리
PG_CID=$(docker ps --format '{{.ID}} {{.Ports}}' | grep 15432 | awk '{print $1}' | head -n 1)
python3 - <<'PY' | docker exec -i "$PG_CID" psql -U greeme -d axedp >/dev/null
import json
d = json.load(open("/tmp/ehs-e2e-cleanup.json"))
c = d["created"]
tag = d["tag"]
stmts = [
    f"DELETE FROM ehs.idempotency_keys WHERE idempotency_key = 'idem-{tag}';",
]
if c.get("risk_id"): stmts.append(f"DELETE FROM ehs.risk_assessments WHERE id = '{c['risk_id']}';")
if c.get("incident_id"):
    stmts.append(f"DELETE FROM ehs.incidents WHERE id = '{c['incident_id']}';")
    stmts.append(f"DELETE FROM ehs.outbox_events WHERE aggregate_id = '{c['incident_id']}';")
if c.get("ptw_id"):
    stmts.append(f"DELETE FROM ehs.work_permits WHERE id = '{c['ptw_id']}';")
    stmts.append(f"DELETE FROM ehs.outbox_events WHERE aggregate_id = '{c['ptw_id']}';")
if c.get("chem_id"):
    stmts.append(f"DELETE FROM ehs.chemical_profiles WHERE id = '{c['chem_id']}';")
    stmts.append(f"DELETE FROM ehs.outbox_events WHERE aggregate_id = '{c['chem_id']}';")
if c.get("sub_id"): stmts.append(f"DELETE FROM ehs.form_submissions WHERE id = '{c['sub_id']}';")
if c.get("insp_id"): stmts.append(f"DELETE FROM ehs.facility_inspections WHERE id = '{c['insp_id']}';")
if c.get("alert_id"):
    stmts.append(f"DELETE FROM ehs.safety_alerts WHERE id = '{c['alert_id']}';")
    stmts.append(f"DELETE FROM ehs.outbox_events WHERE aggregate_id = '{c['alert_id']}';")
if c.get("att_id"):
    stmts.append(f"DELETE FROM ehs.attachments WHERE id = '{c['att_id']}';")
print("\n".join(stmts))
PY
rm -f /tmp/ehs-e2e-cleanup.json
echo "[CLEANUP] PG E2E 테스트 데이터 정리 완료"
