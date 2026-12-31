// 법령 개정 자동 확인(law.go.kr + Gemini 요약) 및 ISO 45001/14001 법정서류 주기 알림 API와 스케줄러다.

use std::time::Duration;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{DateTime, NaiveDate, Timelike, Utc};
use ehs_core::{problem::ProblemDetail, ApiResponse};
use ehs_domain::compliance::{
    classify_law_change, display_priority, evaluate_due_status, extract_law_items,
    next_due_policy_b, parse_law_date, should_notify_stage, CycleType, LawSyncOutcome,
};
use ehs_master_sync::verify_internal_secret;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use tokio::time::sleep;
use uuid::Uuid;

use crate::{
    idempotency::{extract_idempotency_key, lookup_idempotent_response, store_idempotent_response},
    AppState,
};

const READ_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
    "ehs:inspector",
    "platform:executive",
];
const WRITE_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
];
const ADMIN_ROLES: &[&str] = &["ehs:admin"];

#[derive(Debug, Clone)]
pub struct ComplianceConfig {
    pub law_oc: Option<String>,
    pub law_api_base_url: String,
    pub gemini_api_key: Option<String>,
    pub gemini_model: String,
    pub sync_enabled: bool,
    pub sync_hour_kst: u32,
}

impl ComplianceConfig {
    pub fn from_env() -> Self {
        let law_oc = std::env::var("LAW_OC").ok().filter(|s| !s.trim().is_empty());
        let gemini_api_key = std::env::var("GEMINI_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let sync_enabled = std::env::var("COMPLIANCE_SYNC_ENABLED")
            .ok()
            .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);
        let sync_hour_kst = std::env::var("COMPLIANCE_SYNC_HOUR_KST")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|h| *h < 24)
            .unwrap_or(8);
        Self {
            law_oc,
            law_api_base_url: std::env::var("LAW_API_BASE_URL")
                .unwrap_or_else(|_| "http://www.law.go.kr/DRF".to_string())
                .trim_end_matches('/')
                .to_string(),
            gemini_api_key,
            gemini_model: std::env::var("GEMINI_MODEL")
                .unwrap_or_else(|_| "gemini-3.5-flash".to_string()),
            sync_enabled,
            sync_hour_kst,
        }
    }
}

/// 로그 및 DB 오류 메시지에 API 키가 노출되지 않도록 마스킹한다.
fn mask_secret(text: &str, cfg: &ComplianceConfig) -> String {
    let mut masked = text.to_string();
    if let Some(oc) = &cfg.law_oc {
        if !oc.is_empty() {
            masked = masked.replace(oc, "***");
        }
    }
    if let Some(key) = &cfg.gemini_api_key {
        if !key.is_empty() {
            masked = masked.replace(key, "***");
        }
    }
    masked
}

fn kst_today() -> NaiveDate {
    (Utc::now() + chrono::Duration::hours(9)).date_naive()
}

fn percent_encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() * 3);
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
async fn write_audit(
    db: &PgPool,
    entity_type: &str,
    entity_id: &str,
    action: &str,
    actor_sub: &str,
    actor_name: &str,
    before_json: Option<Value>,
    after_json: Option<Value>,
    comment: &str,
) {
    let _ = sqlx::query(
        "INSERT INTO ehs.compliance_audit_logs
            (id, entity_type, entity_id, action, actor_sub, actor_name, before_json, after_json, comment)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(Uuid::new_v4())
    .bind(entity_type)
    .bind(entity_id)
    .bind(action)
    .bind(actor_sub)
    .bind(actor_name)
    .bind(before_json)
    .bind(after_json)
    .bind(comment)
    .execute(db)
    .await;
}

async fn emit_outbox(
    db: &PgPool,
    event_type: &str,
    aggregate_type: &str,
    aggregate_id: &str,
    payload: Value,
) {
    if let Err(e) = sqlx::query(
        "INSERT INTO ehs.outbox_events (id, event_type, aggregate_type, aggregate_id, payload, status)
         VALUES ($1,$2,$3,$4,$5,'PENDING')",
    )
    .bind(Uuid::new_v4())
    .bind(event_type)
    .bind(aggregate_type)
    .bind(aggregate_id)
    .bind(payload)
    .execute(db)
    .await
    {
        tracing::warn!(error = %e, %event_type, "failed to emit compliance outbox event");
    }
}

/// Admin JWT 또는 X-Internal-Event-Secret 으로 호출자를 인증한다.
async fn authorize_admin_or_internal(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(String, String, String), ProblemDetail> {
    let provided = headers
        .get("X-Internal-Event-Secret")
        .and_then(|v| v.to_str().ok());
    if verify_internal_secret(&state.internal_event_secret, provided) {
        return Ok(("AX".to_string(), "system-scheduler".to_string(), "Scheduler".to_string()));
    }
    let user = state.jwt.verify_headers(headers, ADMIN_ROLES).await?;
    Ok((
        user.company_code_or_default().to_string(),
        user.sub.clone(),
        user.name.clone().unwrap_or_else(|| user.sub.clone()),
    ))
}

async fn fetch_json_with_retry(
    client: &reqwest::Client,
    url: &str,
    cfg: &ComplianceConfig,
) -> Result<Value, String> {
    let mut last_err = String::new();
    for attempt in 1..=3u32 {
        match client
            .get(url)
            .timeout(Duration::from_secs(20))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                let bytes = resp
                    .bytes()
                    .await
                    .map_err(|e| mask_secret(&e.to_string(), cfg))?;
                let txt = String::from_utf8_lossy(&bytes);
                return serde_json::from_str::<Value>(&txt)
                    .map_err(|e| format!("JSON parse error: {}", mask_secret(&e.to_string(), cfg)));
            }
            Ok(resp) => {
                last_err = format!("HTTP {}", resp.status());
            }
            Err(e) => {
                last_err = mask_secret(&e.to_string(), cfg);
            }
        }
        if attempt < 3 {
            sleep(Duration::from_secs(2u64.pow(attempt))).await;
        }
    }
    Err(mask_secret(&last_err, cfg))
}

async fn generate_gemini_summary(
    client: &reqwest::Client,
    cfg: &ComplianceConfig,
    law_name: &str,
    detected_status: &str,
    effective_date: Option<NaiveDate>,
    original_url: &str,
) -> Option<Value> {
    let api_key = cfg.gemini_api_key.as_deref()?;
    let eff = effective_date
        .map(|d| d.to_string())
        .unwrap_or_else(|| "미정".to_string());
    let prompt = format!(
        "역할: 제조사업장 안전보건·환경 담당자를 돕는 법령 분석 보조.\n\
         입력: [법령명]{law_name} [상태]{detected_status} [시행일]{eff} [원문]{original_url}\n\
         출력(JSON만 반환): {{\"summary\":[\"핵심 변경 3줄 이내\"],\"obligations\":[\"신규/변경 의무\"],\"doc_impact\":[\"영향 받는 사내 서류/절차\"],\"confidence\":\"high|medium|low\"}}\n\
         규칙: 입력에 없는 내용은 추측하지 말 것. 조문 원문이 없으면 confidence=low로 표기할 것."
    );
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={api_key}",
        cfg.gemini_model
    );
    let body = json!({
        "contents": [{ "parts": [{ "text": prompt }] }],
        "generationConfig": { "responseMimeType": "application/json", "temperature": 0.1 }
    });
    let resp = client
        .post(&url)
        .timeout(Duration::from_secs(20))
        .json(&body)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        tracing::warn!(status = %resp.status(), "gemini summary request failed");
        return None;
    }
    let data: Value = resp.json().await.ok()?;
    let text = data
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(Value::as_str)?;
    serde_json::from_str::<Value>(text).ok()
}

fn str_field(item: &Value, key: &str) -> String {
    item.get(key)
        .and_then(|v| match v {
            Value::String(s) => Some(s.trim().to_string()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .unwrap_or_default()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LawFilter {
    pub update_status: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsoDocFilter {
    pub site_code: Option<String>,
    pub base_status: Option<String>,
    pub law_flag: Option<String>,
    pub iso_std: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchLawReq {
    pub query: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmLawReq {
    pub law_id: String,
    pub law_name: String,
    pub kind: Option<String>,
    pub ministry: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertIsoDocReq {
    pub doc_code: String,
    pub site_code: String,
    pub title: String,
    pub iso_std: String,
    pub iso_clause: String,
    pub legal_basis: Option<String>,
    pub cycle_type: String,
    pub next_due_date: Option<NaiveDate>,
    pub owner_emp_no: Option<String>,
    pub manager_emp_no: Option<String>,
    pub needs_verification: Option<bool>,
    pub related_law_ids: Option<Vec<String>>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompleteDocReq {
    pub completed_date: Option<NaiveDate>,
    pub evidence_attachment_id: Option<Uuid>,
    pub comment: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AckLawReq {
    pub decision: String, // NO_IMPACT | REVISED
    pub comment: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IsoDocView {
    pub id: Uuid,
    pub doc_code: String,
    pub site_code: String,
    pub title: String,
    pub iso_std: String,
    pub iso_clause: String,
    pub legal_basis: String,
    pub cycle_type: String,
    pub last_completed_date: Option<NaiveDate>,
    pub next_due_date: Option<NaiveDate>,
    pub d_day: Option<i64>,
    pub owner_emp_no: String,
    pub manager_emp_no: String,
    pub base_status: String,
    pub law_flag: String,
    pub notified_stage: i16,
    pub priority: u8,
    pub needs_verification: bool,
    pub evidence_attachment_id: Option<Uuid>,
    pub related_law_ids: Vec<String>,
    pub note: String,
}

/// 1. GET /api/v1/ehs/compliance/dashboard
pub async fn get_dashboard(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let row = sqlx::query(
        "SELECT
            (SELECT COUNT(*) FROM ehs.iso_docs WHERE company_code = $1) AS total_docs,
            (SELECT COUNT(*) FROM ehs.iso_docs WHERE company_code = $1 AND base_status = 'OVERDUE') AS overdue_docs,
            (SELECT COUNT(*) FROM ehs.iso_docs WHERE company_code = $1 AND law_flag = 'LAW_CHANGED') AS law_changed_docs,
            (SELECT COUNT(*) FROM ehs.iso_docs WHERE company_code = $1 AND base_status = 'DUE_SOON') AS due_soon_docs,
            (SELECT COUNT(*) FROM ehs.iso_docs WHERE company_code = $1 AND needs_verification = TRUE) AS draft_docs,
            (SELECT COUNT(*) FROM ehs.laws_master) AS total_laws,
            (SELECT COUNT(*) FROM ehs.laws_master WHERE update_status IN ('PROMULGATED','ENFORCED')) AS changed_laws,
            (SELECT COUNT(*) FROM ehs.laws_master WHERE update_status = 'CHECK_FAILED') AS failed_laws",
    )
    .bind(company)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load compliance dashboard");
        ProblemDetail::internal()
    })?;

    Ok(Json(ApiResponse::ok(json!({
        "todayKst": kst_today(),
        "lawApiConfigured": state.compliance.law_oc.is_some(),
        "geminiConfigured": state.compliance.gemini_api_key.is_some(),
        "schedulerEnabled": state.compliance.sync_enabled,
        "syncHourKst": state.compliance.sync_hour_kst,
        "totalDocs": row.get::<i64, _>("total_docs"),
        "overdueDocs": row.get::<i64, _>("overdue_docs"),
        "lawChangedDocs": row.get::<i64, _>("law_changed_docs"),
        "dueSoonDocs": row.get::<i64, _>("due_soon_docs"),
        "draftDocs": row.get::<i64, _>("draft_docs"),
        "totalLaws": row.get::<i64, _>("total_laws"),
        "changedLaws": row.get::<i64, _>("changed_laws"),
        "failedLaws": row.get::<i64, _>("failed_laws"),
    }))))
}

/// 2. GET /api/v1/ehs/compliance/laws
pub async fn list_laws(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<LawFilter>,
) -> Result<Json<ApiResponse<Vec<Value>>>, ProblemDetail> {
    let _user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let rows = sqlx::query(
        "SELECT law_id, law_name, kind, ministry, category, known_mst, known_effective_date,
                known_pending_mst, known_pending_effective, update_status, is_confirmed,
                last_checked_at, last_ok_at, last_error
         FROM ehs.laws_master
         WHERE ($1::text IS NULL OR update_status = $1)
           AND ($2::text IS NULL OR category = $2)
         ORDER BY CASE update_status
             WHEN 'CHECK_FAILED' THEN 0
             WHEN 'ENFORCED' THEN 1
             WHEN 'PROMULGATED' THEN 2
             ELSE 3 END, law_name ASC",
    )
    .bind(filter.update_status.as_deref())
    .bind(filter.category.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list laws_master");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| {
            json!({
                "lawId": r.get::<String, _>("law_id"),
                "lawName": r.get::<String, _>("law_name"),
                "kind": r.get::<String, _>("kind"),
                "ministry": r.get::<String, _>("ministry"),
                "category": r.get::<String, _>("category"),
                "knownMst": r.get::<Option<String>, _>("known_mst"),
                "knownEffectiveDate": r.get::<Option<NaiveDate>, _>("known_effective_date"),
                "knownPendingMst": r.get::<Option<String>, _>("known_pending_mst"),
                "knownPendingEffective": r.get::<Option<NaiveDate>, _>("known_pending_effective"),
                "updateStatus": r.get::<String, _>("update_status"),
                "isConfirmed": r.get::<bool, _>("is_confirmed"),
                "lastCheckedAt": r.get::<Option<DateTime<Utc>>, _>("last_checked_at"),
                "lastOkAt": r.get::<Option<DateTime<Utc>>, _>("last_ok_at"),
                "lastError": r.get::<Option<String>, _>("last_error"),
            })
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

/// 3. POST /api/v1/ehs/compliance/laws/search
pub async fn search_law_candidates(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SearchLawReq>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let _user = state.jwt.verify_headers(&headers, WRITE_ROLES).await?;
    let query = req.query.trim();
    if query.is_empty() {
        return Err(ProblemDetail::bad_request("query is required."));
    }

    let Some(oc) = state.compliance.law_oc.as_deref() else {
        return Ok(Json(ApiResponse::ok(json!({
            "mode": "simulation",
            "message": "LAW_OC 환경변수가 설정되지 않았습니다. 실연동 시 open.law.go.kr 인증키를 설정하세요.",
            "items": []
        }))));
    };

    let url = format!(
        "{}/lawSearch.do?OC={}&target=law&type=JSON&query={}&display=20",
        state.compliance.law_api_base_url,
        percent_encode(oc),
        percent_encode(query)
    );
    let data = fetch_json_with_retry(&state.http, &url, &state.compliance)
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "law.go.kr search failed");
            ProblemDetail::new(
                StatusCode::BAD_GATEWAY,
                "law-api-error",
                "Law API Error",
                format!("법령 검색 API 호출 실패 ({e})"),
            )
        })?;

    let target_norm = query.replace(' ', "");
    let items: Vec<Value> = extract_law_items(&data)
        .into_iter()
        .map(|item| {
            let name = str_field(item, "법령명한글");
            let exact = name.replace(' ', "") == target_norm;
            json!({
                "match": if exact { "EXACT" } else { "SIMILAR" },
                "lawId": str_field(item, "법령ID"),
                "mst": str_field(item, "법령일련번호"),
                "lawName": name,
                "kind": str_field(item, "법령구분명"),
                "ministry": str_field(item, "소관부처명"),
                "effectiveDate": str_field(item, "시행일자"),
            })
        })
        .collect();

    Ok(Json(ApiResponse::ok(json!({
        "mode": "live",
        "items": items
    }))))
}

/// 4. POST /api/v1/ehs/compliance/laws/confirm
pub async fn confirm_law(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ConfirmLawReq>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, WRITE_ROLES).await?;
    let law_id = req.law_id.trim();
    let law_name = req.law_name.trim();
    if law_id.is_empty() || law_name.is_empty() {
        return Err(ProblemDetail::bad_request("lawId and lawName are required."));
    }
    let kind = req.kind.as_deref().unwrap_or("");
    let ministry = req.ministry.as_deref().unwrap_or("");
    let category = req.category.as_deref().unwrap_or("안전보건");

    sqlx::query(
        "INSERT INTO ehs.laws_master (law_id, law_name, kind, ministry, category, is_confirmed, update_status)
         VALUES ($1,$2,$3,$4,$5,TRUE,'NORMAL')
         ON CONFLICT (law_id) DO UPDATE SET
            law_name = EXCLUDED.law_name,
            kind = EXCLUDED.kind,
            ministry = EXCLUDED.ministry,
            category = EXCLUDED.category,
            is_confirmed = TRUE,
            updated_at = NOW()",
    )
    .bind(law_id)
    .bind(law_name)
    .bind(kind)
    .bind(ministry)
    .bind(category)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to confirm law");
        ProblemDetail::internal()
    })?;

    write_audit(
        &state.db,
        "LAW_MASTER",
        law_id,
        "CONFIRM",
        &user.sub,
        user.name.as_deref().unwrap_or(&user.sub),
        None,
        Some(json!({ "lawId": law_id, "lawName": law_name, "category": category })),
        "법령ID 사람 검수 확정",
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(json!({ "lawId": law_id, "lawName": law_name }))),
    ))
}

/// 5. GET /api/v1/ehs/compliance/laws/updates
pub async fn list_law_updates(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<Vec<Value>>>, ProblemDetail> {
    let _user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let rows = sqlx::query(
        "SELECT u.id, u.law_id, m.law_name, u.detected_status, u.prev_mst, u.new_mst,
                u.effective_date, u.original_url, u.ai_summary, u.ai_generated_at, u.created_at
         FROM ehs.law_updates u
         JOIN ehs.laws_master m ON m.law_id = u.law_id
         ORDER BY u.created_at DESC
         LIMIT 50",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list law updates");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "lawId": r.get::<String, _>("law_id"),
                "lawName": r.get::<String, _>("law_name"),
                "detectedStatus": r.get::<String, _>("detected_status"),
                "prevMst": r.get::<Option<String>, _>("prev_mst"),
                "newMst": r.get::<String, _>("new_mst"),
                "effectiveDate": r.get::<Option<NaiveDate>, _>("effective_date"),
                "originalUrl": r.get::<String, _>("original_url"),
                "aiSummary": r.get::<Option<Value>, _>("ai_summary"),
                "aiGeneratedAt": r.get::<Option<DateTime<Utc>>, _>("ai_generated_at"),
                "createdAt": r.get::<DateTime<Utc>, _>("created_at"),
                "disclaimer": "AI 요약 · 원문 확인 필수"
            })
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

/// 6. GET /api/v1/ehs/compliance/iso-docs
pub async fn list_iso_docs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<IsoDocFilter>,
) -> Result<Json<ApiResponse<Vec<IsoDocView>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();
    let today = kst_today();

    let rows = sqlx::query(
        "SELECT d.id, d.doc_code, d.site_code, d.title, d.iso_std, d.iso_clause, d.legal_basis,
                d.cycle_type, d.last_completed_date, d.next_due_date, d.owner_emp_no, d.manager_emp_no,
                d.base_status, d.law_flag, d.notified_stage, d.needs_verification,
                d.evidence_attachment_id, d.note,
                COALESCE(ARRAY_AGG(l.law_id) FILTER (WHERE l.law_id IS NOT NULL), '{}') AS related_law_ids
         FROM ehs.iso_docs d
         LEFT JOIN ehs.iso_doc_law_links l ON l.iso_doc_id = d.id
         WHERE d.company_code = $1
           AND ($2::text IS NULL OR d.site_code = $2)
           AND ($3::text IS NULL OR d.base_status = $3)
           AND ($4::text IS NULL OR d.law_flag = $4)
           AND ($5::text IS NULL OR d.iso_std = $5)
         GROUP BY d.id",
    )
    .bind(company)
    .bind(filter.site_code.as_deref())
    .bind(filter.base_status.as_deref())
    .bind(filter.law_flag.as_deref())
    .bind(filter.iso_std.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list iso_docs");
        ProblemDetail::internal()
    })?;

    let mut items: Vec<IsoDocView> = rows
        .into_iter()
        .map(|r| {
            let base_status: String = r.get("base_status");
            let law_flag: String = r.get("law_flag");
            let next_due_date: Option<NaiveDate> = r.get("next_due_date");
            let d_day = next_due_date.map(|d| (d - today).num_days());
            let priority = display_priority(&base_status, &law_flag);
            IsoDocView {
                id: r.get("id"),
                doc_code: r.get("doc_code"),
                site_code: r.get("site_code"),
                title: r.get("title"),
                iso_std: r.get("iso_std"),
                iso_clause: r.get("iso_clause"),
                legal_basis: r.get("legal_basis"),
                cycle_type: r.get("cycle_type"),
                last_completed_date: r.get("last_completed_date"),
                next_due_date,
                d_day,
                owner_emp_no: r.get("owner_emp_no"),
                manager_emp_no: r.get("manager_emp_no"),
                base_status,
                law_flag,
                notified_stage: r.get("notified_stage"),
                priority,
                needs_verification: r.get("needs_verification"),
                evidence_attachment_id: r.get("evidence_attachment_id"),
                related_law_ids: r.get("related_law_ids"),
                note: r.get("note"),
            }
        })
        .collect();

    items.sort_by_key(|d| (d.priority, d.d_day.unwrap_or(9999), d.doc_code.clone()));
    Ok(Json(ApiResponse::ok(items)))
}

/// 7. POST /api/v1/ehs/compliance/iso-docs
pub async fn upsert_iso_doc(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpsertIsoDocReq>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, WRITE_ROLES).await?;
    let company = user.company_code_or_default();
    let cycle = CycleType::from_db(req.cycle_type.trim())
        .ok_or_else(|| ProblemDetail::bad_request("invalid cycleType."))?;
    if !matches!(req.iso_std.as_str(), "45001" | "14001") {
        return Err(ProblemDetail::bad_request("isoStd must be 45001 or 14001."));
    }
    let (base_status, _) = evaluate_due_status(cycle, req.next_due_date, kst_today());
    let id = Uuid::new_v4();

    let saved_id: Uuid = sqlx::query_scalar(
        "INSERT INTO ehs.iso_docs (
            id, company_code, doc_code, site_code, title, iso_std, iso_clause,
            legal_basis, cycle_type, next_due_date, owner_emp_no, manager_emp_no,
            base_status, needs_verification, note
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)
         ON CONFLICT (company_code, doc_code, site_code) DO UPDATE SET
            title = EXCLUDED.title,
            iso_std = EXCLUDED.iso_std,
            iso_clause = EXCLUDED.iso_clause,
            legal_basis = EXCLUDED.legal_basis,
            cycle_type = EXCLUDED.cycle_type,
            next_due_date = EXCLUDED.next_due_date,
            owner_emp_no = EXCLUDED.owner_emp_no,
            manager_emp_no = EXCLUDED.manager_emp_no,
            base_status = EXCLUDED.base_status,
            needs_verification = EXCLUDED.needs_verification,
            note = EXCLUDED.note,
            updated_at = NOW()
         RETURNING id",
    )
    .bind(id)
    .bind(company)
    .bind(req.doc_code.trim())
    .bind(req.site_code.trim())
    .bind(req.title.trim())
    .bind(req.iso_std.as_str())
    .bind(req.iso_clause.trim())
    .bind(req.legal_basis.as_deref().unwrap_or(""))
    .bind(cycle.as_db())
    .bind(req.next_due_date)
    .bind(req.owner_emp_no.as_deref().unwrap_or(""))
    .bind(req.manager_emp_no.as_deref().unwrap_or(""))
    .bind(base_status.as_db())
    .bind(req.needs_verification.unwrap_or(false))
    .bind(req.note.as_deref().unwrap_or(""))
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to upsert iso_doc");
        ProblemDetail::internal()
    })?;

    if let Some(law_ids) = req.related_law_ids {
        let _ = sqlx::query("DELETE FROM ehs.iso_doc_law_links WHERE iso_doc_id = $1")
            .bind(saved_id)
            .execute(&state.db)
            .await;
        for lid in law_ids {
            let trimmed = lid.trim();
            if !trimmed.is_empty() {
                let _ = sqlx::query(
                    "INSERT INTO ehs.iso_doc_law_links (iso_doc_id, law_id)
                     VALUES ($1,$2) ON CONFLICT DO NOTHING",
                )
                .bind(saved_id)
                .bind(trimmed)
                .execute(&state.db)
                .await;
            }
        }
    }

    write_audit(
        &state.db,
        "ISO_DOC",
        &saved_id.to_string(),
        "UPSERT",
        &user.sub,
        user.name.as_deref().unwrap_or(&user.sub),
        None,
        Some(json!({ "docCode": req.doc_code, "siteCode": req.site_code, "title": req.title })),
        "ISO 법정서류 등록/수정",
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(json!({ "id": saved_id }))),
    ))
}

/// 8. POST /api/v1/ehs/compliance/iso-docs/:id/complete (정책 B 고정 주기)
pub async fn complete_iso_doc(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(doc_id): Path<Uuid>,
    Json(req): Json<CompleteDocReq>,
) -> Result<(StatusCode, Json<Value>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, WRITE_ROLES).await?;
    let company = user.company_code_or_default();
    let idem_key = extract_idempotency_key(&headers)?;
    if let Some(key) = idem_key.as_deref() {
        if let Some((status, body)) = lookup_idempotent_response(&state.db, key).await? {
            return Ok((status, Json(body)));
        }
    }

    let today = kst_today();
    let completed_date = req.completed_date.unwrap_or(today);

    let row = sqlx::query(
        "SELECT cycle_type, next_due_date, last_completed_date, base_status, law_flag
         FROM ehs.iso_docs WHERE id = $1 AND company_code = $2",
    )
    .bind(doc_id)
    .bind(company)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load iso_doc");
        ProblemDetail::internal()
    })?
    .ok_or_else(|| {
        ProblemDetail::new(
            StatusCode::NOT_FOUND,
            "iso-doc-not-found",
            "Not Found",
            "ISO document not found.",
        )
    })?;

    let cycle_str: String = row.get("cycle_type");
    let cycle = CycleType::from_db(&cycle_str).unwrap_or(CycleType::Yearly);
    let old_due: Option<NaiveDate> = row.get("next_due_date");
    let old_completed: Option<NaiveDate> = row.get("last_completed_date");
    let old_base: String = row.get("base_status");
    let law_flag: String = row.get("law_flag");

    let new_due = next_due_policy_b(cycle, old_due, completed_date, today);
    let (new_base, _) = evaluate_due_status(cycle, new_due, today);

    sqlx::query(
        "UPDATE ehs.iso_docs
         SET last_completed_date = $1,
             next_due_date = $2,
             base_status = $3,
             notified_stage = -1,
             last_overdue_alert_date = NULL,
             evidence_attachment_id = COALESCE($4, evidence_attachment_id),
             updated_at = NOW()
         WHERE id = $5 AND company_code = $6",
    )
    .bind(completed_date)
    .bind(new_due)
    .bind(new_base.as_db())
    .bind(req.evidence_attachment_id)
    .bind(doc_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to complete iso_doc");
        ProblemDetail::internal()
    })?;

    write_audit(
        &state.db,
        "ISO_DOC",
        &doc_id.to_string(),
        "COMPLETE_POLICY_B",
        &user.sub,
        user.name.as_deref().unwrap_or(&user.sub),
        Some(json!({ "lastCompletedDate": old_completed, "nextDueDate": old_due, "baseStatus": old_base })),
        Some(json!({ "lastCompletedDate": completed_date, "nextDueDate": new_due, "baseStatus": new_base.as_db(), "lawFlag": law_flag })),
        req.comment.as_deref().unwrap_or("정책 B 고정 주기 완료 처리"),
    )
    .await;

    let payload = json!({
        "id": doc_id,
        "completedDate": completed_date,
        "nextDueDate": new_due,
        "baseStatus": new_base.as_db(),
        "lawFlag": law_flag,
        "policy": "B_FIXED_CYCLE"
    });
    let resp = serde_json::to_value(ApiResponse::ok(payload)).unwrap_or_default();
    if let Some(key) = idem_key.as_deref() {
        let _ = store_idempotent_response(&state.db, key, "POST", "/compliance/iso-docs/complete", StatusCode::OK, &resp).await;
    }
    Ok((StatusCode::OK, Json(resp)))
}

/// 9. POST /api/v1/ehs/compliance/iso-docs/:id/ack-law (개정 확인 플래그 수동 해제)
pub async fn ack_iso_doc_law(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(doc_id): Path<Uuid>,
    Json(req): Json<AckLawReq>,
) -> Result<(StatusCode, Json<Value>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, WRITE_ROLES).await?;
    let company = user.company_code_or_default();
    let decision = req.decision.trim().to_ascii_uppercase();
    if !matches!(decision.as_str(), "NO_IMPACT" | "REVISED") {
        return Err(ProblemDetail::bad_request("decision must be NO_IMPACT or REVISED."));
    }
    let comment = req.comment.trim();
    if comment.is_empty() {
        return Err(ProblemDetail::bad_request("comment is required for law acknowledgment."));
    }

    let idem_key = extract_idempotency_key(&headers)?;
    if let Some(key) = idem_key.as_deref() {
        if let Some((status, body)) = lookup_idempotent_response(&state.db, key).await? {
            return Ok((status, Json(body)));
        }
    }

    let updated = sqlx::query(
        "UPDATE ehs.iso_docs
         SET law_flag = 'NONE', updated_at = NOW()
         WHERE id = $1 AND company_code = $2",
    )
    .bind(doc_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to ack law flag");
        ProblemDetail::internal()
    })?;
    if updated.rows_affected() == 0 {
        return Err(ProblemDetail::new(
            StatusCode::NOT_FOUND,
            "iso-doc-not-found",
            "Not Found",
            "ISO document not found.",
        ));
    }

    write_audit(
        &state.db,
        "ISO_DOC",
        &doc_id.to_string(),
        &format!("ACK_LAW_{decision}"),
        &user.sub,
        user.name.as_deref().unwrap_or(&user.sub),
        Some(json!({ "lawFlag": "LAW_CHANGED" })),
        Some(json!({ "lawFlag": "NONE", "decision": decision })),
        comment,
    )
    .await;

    let resp = serde_json::to_value(ApiResponse::ok(json!({ "id": doc_id, "lawFlag": "NONE", "decision": decision }))).unwrap_or_default();
    if let Some(key) = idem_key.as_deref() {
        let _ = store_idempotent_response(&state.db, key, "POST", "/compliance/iso-docs/ack-law", StatusCode::OK, &resp).await;
    }
    Ok((StatusCode::OK, Json(resp)))
}

/// 10. 내부 및 API 공용 법령 동기화 실행 로직
pub async fn run_sync_laws(
    db: &PgPool,
    http: &reqwest::Client,
    cfg: &ComplianceConfig,
    actor_sub: &str,
    actor_name: &str,
) -> Result<Value, ProblemDetail> {
    let rows = sqlx::query(
        "SELECT law_id, law_name, known_mst, known_pending_mst
         FROM ehs.laws_master WHERE is_confirmed = TRUE",
    )
    .fetch_all(db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load laws for sync");
        ProblemDetail::internal()
    })?;

    let Some(oc) = cfg.law_oc.as_deref() else {
        return Ok(json!({
            "mode": "simulation",
            "message": "LAW_OC 미설정으로 실호출을 건너뛰었습니다.",
            "checked": rows.len(),
            "baselineSet": 0,
            "changed": 0,
            "failed": 0
        }));
    };

    let mut baseline_set = 0usize;
    let mut changed = 0usize;
    let mut failed = 0usize;

    for row in &rows {
        let law_id: String = row.get("law_id");
        let law_name: String = row.get("law_name");
        let known_mst: Option<String> = row.get("known_mst");
        let known_pending_mst: Option<String> = row.get("known_pending_mst");

        let url = format!(
            "{}/lawSearch.do?OC={}&target=eflaw&type=JSON&LID={}&nw=2,3&sort=ddes&display=5",
            cfg.law_api_base_url,
            percent_encode(oc),
            percent_encode(&law_id)
        );

        let result = fetch_json_with_retry(http, &url, cfg).await;
        match result {
            Err(err_msg) => {
                failed += 1;
                let _ = sqlx::query(
                    "UPDATE ehs.laws_master
                     SET update_status = 'CHECK_FAILED', last_checked_at = NOW(), last_error = $1, updated_at = NOW()
                     WHERE law_id = $2",
                )
                .bind(&err_msg)
                .bind(&law_id)
                .execute(db)
                .await;
                emit_outbox(
                    db,
                    "ehs.law.check_failed.v1",
                    "LAW_MASTER",
                    &law_id,
                    json!({ "lawId": law_id, "lawName": law_name, "error": err_msg }),
                )
                .await;
            }
            Ok(data) => {
                let items = extract_law_items(&data);
                let mut cur_mst: Option<String> = None;
                let mut cur_eff: Option<NaiveDate> = None;
                let mut pend_mst: Option<String> = None;
                let mut pend_eff: Option<NaiveDate> = None;

                for item in items {
                    let mst = str_field(item, "법령일련번호");
                    let code = str_field(item, "현행연혁코드");
                    let eff = parse_law_date(&str_field(item, "시행일자"));
                    if mst.is_empty() {
                        continue;
                    }
                    if code.contains("시행예정") || code == "2" {
                        if pend_mst.is_none() {
                            pend_mst = Some(mst);
                            pend_eff = eff;
                        }
                    } else if cur_mst.is_none() {
                        cur_mst = Some(mst);
                        cur_eff = eff;
                    }
                }

                let outcome = classify_law_change(
                    known_mst.as_deref(),
                    known_pending_mst.as_deref(),
                    cur_mst.as_deref(),
                    cur_eff,
                    pend_mst.as_deref(),
                    pend_eff,
                );

                match outcome {
                    LawSyncOutcome::BaselineSet {
                        mst,
                        effective_date,
                        pending_mst,
                        pending_effective_date,
                    } => {
                        baseline_set += 1;
                        let _ = sqlx::query(
                            "UPDATE ehs.laws_master
                             SET known_mst = $1, known_effective_date = $2,
                                 known_pending_mst = $3, known_pending_effective = $4,
                                 update_status = 'NORMAL', last_checked_at = NOW(),
                                 last_ok_at = NOW(), last_error = NULL, updated_at = NOW()
                             WHERE law_id = $5",
                        )
                        .bind(mst)
                        .bind(effective_date)
                        .bind(pending_mst)
                        .bind(pending_effective_date)
                        .bind(&law_id)
                        .execute(db)
                        .await;
                    }
                    LawSyncOutcome::NoChange => {
                        let _ = sqlx::query(
                            "UPDATE ehs.laws_master
                             SET update_status = 'NORMAL', last_checked_at = NOW(),
                                 last_ok_at = NOW(), last_error = NULL, updated_at = NOW()
                             WHERE law_id = $1",
                        )
                        .bind(&law_id)
                        .execute(db)
                        .await;
                    }
                    LawSyncOutcome::Promulgated {
                        prev_mst,
                        new_mst,
                        effective_date,
                    }
                    | LawSyncOutcome::Enforced {
                        prev_mst,
                        new_mst,
                        effective_date,
                        ..
                    } => {
                        let is_enforced = cur_mst.as_deref() == Some(new_mst.as_str());
                        let status_str = if is_enforced { "ENFORCED" } else { "PROMULGATED" };
                        changed += 1;

                        let original_url = format!(
                            "https://www.law.go.kr/lsInfoP.do?lsiSeq={new_mst}"
                        );
                        let ai_summary = generate_gemini_summary(
                            http,
                            cfg,
                            &law_name,
                            status_str,
                            effective_date,
                            &original_url,
                        )
                        .await;
                        let ai_at = ai_summary.as_ref().map(|_| Utc::now());

                        let _ = sqlx::query(
                            "INSERT INTO ehs.law_updates
                                (id, law_id, detected_status, prev_mst, new_mst, effective_date, original_url, ai_summary, ai_generated_at)
                             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
                        )
                        .bind(Uuid::new_v4())
                        .bind(&law_id)
                        .bind(status_str)
                        .bind(&prev_mst)
                        .bind(&new_mst)
                        .bind(effective_date)
                        .bind(&original_url)
                        .bind(&ai_summary)
                        .bind(ai_at)
                        .execute(db)
                        .await;

                        if is_enforced {
                            let _ = sqlx::query(
                                "UPDATE ehs.laws_master
                                 SET known_mst = $1, known_effective_date = $2,
                                     known_pending_mst = NULL, known_pending_effective = NULL,
                                     update_status = 'ENFORCED', last_checked_at = NOW(),
                                     last_ok_at = NOW(), last_error = NULL, updated_at = NOW()
                                 WHERE law_id = $3",
                            )
                            .bind(&new_mst)
                            .bind(effective_date)
                            .bind(&law_id)
                            .execute(db)
                            .await;
                        } else {
                            let _ = sqlx::query(
                                "UPDATE ehs.laws_master
                                 SET known_pending_mst = $1, known_pending_effective = $2,
                                     update_status = 'PROMULGATED', last_checked_at = NOW(),
                                     last_ok_at = NOW(), last_error = NULL, updated_at = NOW()
                                 WHERE law_id = $3",
                            )
                            .bind(&new_mst)
                            .bind(effective_date)
                            .bind(&law_id)
                            .execute(db)
                            .await;
                        }

                        // 연결된 ISO 법정서류에 law_flag = 'LAW_CHANGED' 부여
                        let _ = sqlx::query(
                            "UPDATE ehs.iso_docs
                             SET law_flag = 'LAW_CHANGED', updated_at = NOW()
                             WHERE id IN (SELECT iso_doc_id FROM ehs.iso_doc_law_links WHERE law_id = $1)",
                        )
                        .bind(&law_id)
                        .execute(db)
                        .await;

                        emit_outbox(
                            db,
                            "ehs.law.changed.v1",
                            "LAW_MASTER",
                            &law_id,
                            json!({
                                "lawId": law_id,
                                "lawName": law_name,
                                "status": status_str,
                                "newMst": new_mst,
                                "effectiveDate": effective_date,
                                "originalUrl": original_url
                            }),
                        )
                        .await;

                        write_audit(
                            db,
                            "LAW_MASTER",
                            &law_id,
                            status_str,
                            actor_sub,
                            actor_name,
                            Some(json!({ "mst": prev_mst })),
                            Some(json!({ "mst": new_mst, "effectiveDate": effective_date })),
                            "법령 개정 자동 감지",
                        )
                        .await;
                    }
                }
            }
        }
        sleep(Duration::from_millis(300)).await;
    }

    Ok(json!({
        "mode": "live",
        "checked": rows.len(),
        "baselineSet": baseline_set,
        "changed": changed,
        "failed": failed
    }))
}

pub async fn handle_sync_laws(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let (_company, sub, name) = authorize_admin_or_internal(&state, &headers).await?;
    let report = run_sync_laws(&state.db, &state.http, &state.compliance, &sub, &name).await?;
    Ok(Json(ApiResponse::ok(report)))
}

/// 11. 일일 D-Day 재계산 및 단계별 알림(중복 방지) 실행 로직
pub async fn run_daily_check(db: &PgPool, company: &str) -> Result<Value, ProblemDetail> {
    let today = kst_today();
    let rows = sqlx::query(
        "SELECT id, doc_code, site_code, title, cycle_type, next_due_date,
                owner_emp_no, manager_emp_no, notified_stage, last_overdue_alert_date
         FROM ehs.iso_docs
         WHERE company_code = $1",
    )
    .bind(company)
    .fetch_all(db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load iso_docs for daily check");
        ProblemDetail::internal()
    })?;

    let mut checked = 0usize;
    let mut notified = 0usize;
    let mut overdue = 0usize;

    for row in &rows {
        checked += 1;
        let id: Uuid = row.get("id");
        let doc_code: String = row.get("doc_code");
        let site_code: String = row.get("site_code");
        let title: String = row.get("title");
        let cycle_str: String = row.get("cycle_type");
        let cycle = CycleType::from_db(&cycle_str).unwrap_or(CycleType::Yearly);
        let next_due: Option<NaiveDate> = row.get("next_due_date");
        let owner: String = row.get("owner_emp_no");
        let manager: String = row.get("manager_emp_no");
        let prev_stage: i16 = row.get("notified_stage");
        let last_overdue_date: Option<NaiveDate> = row.get("last_overdue_alert_date");

        let (base_status, stage) = evaluate_due_status(cycle, next_due, today);
        if base_status.as_db() == "OVERDUE" {
            overdue += 1;
        }
        let notify = should_notify_stage(
            base_status,
            stage,
            prev_stage,
            next_due,
            last_overdue_date,
            today,
        );

        let new_notified_stage = if notify { stage } else { prev_stage };
        let new_overdue_date = if notify && base_status.as_db() == "OVERDUE" {
            Some(today)
        } else {
            last_overdue_date
        };

        let _ = sqlx::query(
            "UPDATE ehs.iso_docs
             SET base_status = $1, notified_stage = $2, last_overdue_alert_date = $3, updated_at = NOW()
             WHERE id = $4",
        )
        .bind(base_status.as_db())
        .bind(new_notified_stage)
        .bind(new_overdue_date)
        .bind(id)
        .execute(db)
        .await;

        if notify {
            notified += 1;
            let escalated = owner.trim().is_empty();
            emit_outbox(
                db,
                "ehs.iso_doc.due_alert.v1",
                "ISO_DOC",
                &id.to_string(),
                json!({
                    "id": id,
                    "docCode": doc_code,
                    "siteCode": site_code,
                    "title": title,
                    "baseStatus": base_status.as_db(),
                    "stage": stage,
                    "nextDueDate": next_due,
                    "ownerEmpNo": owner,
                    "managerEmpNo": manager,
                    "escalatedToManager": escalated
                }),
            )
            .await;
        }
    }

    Ok(json!({
        "todayKst": today,
        "checked": checked,
        "overdue": overdue,
        "notified": notified
    }))
}

pub async fn handle_daily_check(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let (company, _sub, _name) = authorize_admin_or_internal(&state, &headers).await?;
    let report = run_daily_check(&state.db, &company).await?;
    Ok(Json(ApiResponse::ok(report)))
}

/// 매일 KST 지정 시각에 법령 동기화 및 일일 만기 점검을 1회 실행하는 백그라운드 워커다.
pub fn spawn_compliance_worker(db: PgPool, http: reqwest::Client, cfg: ComplianceConfig) {
    if !cfg.sync_enabled {
        tracing::info!("compliance daily scheduler disabled (set COMPLIANCE_SYNC_ENABLED=true to enable)");
        return;
    }
    tokio::spawn(async move {
        let mut last_run: Option<NaiveDate> = None;
        loop {
            let now_kst = Utc::now() + chrono::Duration::hours(9);
            let today = now_kst.date_naive();
            if now_kst.hour() == cfg.sync_hour_kst && last_run != Some(today) {
                tracing::info!(%today, "running scheduled compliance sync & daily check");
                let _ = run_sync_laws(&db, &http, &cfg, "system-scheduler", "Scheduler").await;
                let _ = run_daily_check(&db, "AX").await;
                last_run = Some(today);
            }
            sleep(Duration::from_secs(60)).await;
        }
    });
}
