// AX-EHS 2단계: 위험성평가 8단계 워크플로우(rev 충돌·가드·AI 초안), QR 공개 MSDS(화이트리스트·속도제한), 사용자 승인 워크플로우 API다.

use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::{NaiveDate, Utc};
use ehs_core::{problem::ProblemDetail, ApiResponse};
use ehs_domain::risk_flow::{
    check_risk_guards, compute_risk_level, is_transition_allowed, is_valid_qr_token, suggest_role,
    RiskCriteria, RiskLevelRule,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::AppState;

const READ_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
    "ehs:inspector",
    "platform:executive",
];
const RISK_WRITE_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
];
const APPROVE_ROLES: &[&str] = &["ehs:admin", "ehs:site_manager"];

/// IP당 분당 60회 인메모리 속도 제한기 (QR 공개 API용).
#[derive(Clone, Default)]
pub struct RateLimiter {
    buckets: Arc<Mutex<HashMap<String, u32>>>,
}

impl RateLimiter {
    pub fn check_ok(&self, ip: &str, limit: u32) -> bool {
        let minute = Utc::now().format("%Y%m%d%H%M").to_string();
        let key = format!("{ip}|{minute}");
        let Ok(mut map) = self.buckets.lock() else {
            return true;
        };
        if map.len() > 5000 {
            map.clear();
        }
        let entry = map.entry(key).or_insert(0);
        *entry = entry.saturating_add(1);
        *entry <= limit
    }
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
    if let Err(e) = sqlx::query(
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
    .await
    {
        tracing::warn!(error = %e, %entity_type, %action, "failed to write phase2 audit log");
    }
}

async fn load_risk_criteria(db: &PgPool, site_code: &str) -> Result<RiskCriteria, ProblemDetail> {
    let row = sqlx::query(
        "SELECT site_code, freq_min, freq_max, sev_min, sev_max, levels_json, retention_years
         FROM ehs.risk_criteria WHERE site_code = $1",
    )
    .bind(site_code)
    .fetch_optional(db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load risk_criteria");
        ProblemDetail::internal()
    })?;

    if let Some(r) = row {
        let levels_val: Value = r.get("levels_json");
        let levels: Vec<RiskLevelRule> = serde_json::from_value(levels_val).unwrap_or_default();
        return Ok(RiskCriteria {
            site_code: r.get("site_code"),
            freq_min: r.get::<i16, _>("freq_min") as i32,
            freq_max: r.get::<i16, _>("freq_max") as i32,
            sev_min: r.get::<i16, _>("sev_min") as i32,
            sev_max: r.get::<i16, _>("sev_max") as i32,
            levels,
            retention_years: r.get::<i16, _>("retention_years").max(1) as u32,
        });
    }

    // 해외/미등록 사업장 기본 5x5 기준표
    Ok(RiskCriteria {
        site_code: site_code.to_string(),
        freq_min: 1,
        freq_max: 5,
        sev_min: 1,
        sev_max: 5,
        levels: vec![
            RiskLevelRule { max_score: 6, level: "ACCEPTABLE".to_string(), action_required: false },
            RiskLevelRule { max_score: 14, level: "MODERATE".to_string(), action_required: true },
            RiskLevelRule { max_score: 25, level: "HIGH".to_string(), action_required: true },
        ],
        retention_years: 3,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteQuery {
    pub site_code: Option<String>,
}

/// 1. GET /api/v1/ehs/risk-workflow/criteria
pub async fn get_risk_criteria(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<SiteQuery>,
) -> Result<Json<ApiResponse<RiskCriteria>>, ProblemDetail> {
    let _user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let site = q.site_code.as_deref().unwrap_or("P01");
    let crit = load_risk_criteria(&state.db, site).await?;
    Ok(Json(ApiResponse::ok(crit)))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRiskItemsReq {
    pub base_rev: i32,
    pub items: Option<Vec<Value>>,
    pub participation: Option<Vec<Value>>,
    pub mark_shared: Option<bool>,
}

/// 2. POST /api/v1/ehs/risk-workflow/:id/items (optimistic rev 충돌 시 409 반환)
pub async fn update_risk_items(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(risk_id): Path<Uuid>,
    Json(req): Json<UpdateRiskItemsReq>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, RISK_WRITE_ROLES).await?;
    let company = user.company_code_or_default();

    let row = sqlx::query(
        "SELECT plant_code, items, participation, rev, workflow_state FROM ehs.risk_assessments
         WHERE id = $1 AND company_code = $2",
    )
    .bind(risk_id)
    .bind(company)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load risk_assessment");
        ProblemDetail::internal()
    })?
    .ok_or_else(|| {
        ProblemDetail::new(StatusCode::NOT_FOUND, "risk-not-found", "Not Found", "Risk assessment not found.")
    })?;

    let current_rev: i32 = row.get("rev");
    if req.base_rev != current_rev {
        return Err(ProblemDetail::new(
            StatusCode::CONFLICT,
            "rev-conflict",
            "Revision Conflict",
            format!("baseRev({}) does not match server rev({current_rev}).", req.base_rev),
        ));
    }

    // 승인 후에는 결과 공유 기록만, 종결·취소 후에는 아무것도 바꿀 수 없다.
    let workflow_state: String = row.get("workflow_state");
    let edits_content = req.items.is_some() || req.participation.is_some();
    if matches!(workflow_state.as_str(), "CLOSED" | "CANCELLED")
        || (workflow_state == "APPROVED" && edits_content)
    {
        return Err(ProblemDetail::new(
            StatusCode::CONFLICT,
            "record-locked",
            "Record Locked",
            format!("{workflow_state} 상태의 평가는 수정할 수 없습니다."),
        ));
    }

    let site_code: String = row.get("plant_code");
    let crit = load_risk_criteria(&state.db, &site_code).await?;

    // 서버가 사업장 기준표로 위험성 점수·등급을 항상 재계산한다.
    let items_val = if let Some(mut items) = req.items {
        for item in &mut items {
            if let (Some(f), Some(s)) = (
                item.get("frequency").and_then(Value::as_i64),
                item.get("severity").and_then(Value::as_i64),
            ) {
                if let Ok((score, level, action)) = compute_risk_level(&crit, f as i32, s as i32) {
                    if let Some(obj) = item.as_object_mut() {
                        obj.insert("riskScore".to_string(), json!(score));
                        obj.insert("riskLevel".to_string(), json!(level));
                        obj.insert("actionRequired".to_string(), json!(action));
                    }
                }
            }
        }
        json!(items)
    } else {
        row.get("items")
    };

    let part_val = req.participation.map(|p| json!(p)).unwrap_or_else(|| row.get("participation"));
    let mark_shared = req.mark_shared.unwrap_or(false);

    sqlx::query(
        "UPDATE ehs.risk_assessments
         SET items = $1,
             participation = $2,
             shared_at = CASE WHEN $3 THEN COALESCE(shared_at, NOW()) ELSE shared_at END,
             rev = rev + 1,
             updated_at = NOW()
         WHERE id = $4 AND company_code = $5 AND rev = $6",
    )
    .bind(&items_val)
    .bind(&part_val)
    .bind(mark_shared)
    .bind(risk_id)
    .bind(company)
    .bind(current_rev)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to update risk items");
        ProblemDetail::internal()
    })?;

    Ok(Json(ApiResponse::ok(json!({
        "id": risk_id,
        "rev": current_rev + 1,
        "items": items_val,
        "participation": part_val
    }))))
}

/// 3. POST /api/v1/ehs/risk-workflow/:id/ai-draft (API 키 미연동 상태: 구조화 시뮬레이션 초안 반환)
pub async fn generate_risk_ai_draft(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(risk_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, RISK_WRITE_ROLES).await?;
    let company = user.company_code_or_default();

    let row = sqlx::query(
        "SELECT plant_code, title, hazard_factor, items, rev FROM ehs.risk_assessments
         WHERE id = $1 AND company_code = $2",
    )
    .bind(risk_id)
    .bind(company)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load risk_assessment for ai draft");
        ProblemDetail::internal()
    })?
    .ok_or_else(|| {
        ProblemDetail::new(StatusCode::NOT_FOUND, "risk-not-found", "Not Found", "Risk assessment not found.")
    })?;

    let site_code: String = row.get("plant_code");
    let title: String = row.get("title");
    let hazard_factor: String = row.get("hazard_factor");
    let mut existing_items: Vec<Value> = serde_json::from_value(row.get("items")).unwrap_or_default();
    let crit = load_risk_criteria(&state.db, &site_code).await?;

    let freq = 3;
    let sev = 3;
    let (score, level, action) = compute_risk_level(&crit, freq, sev).unwrap_or((9, "MODERATE".to_string(), true));
    let draft_id = format!("AI-{}", existing_items.len() + 1);
    let ai_item = json!({
        "itemId": draft_id,
        "source": "AI",
        "review": "PENDING",
        "hazard": format!("{title} 관련 유해위험요인 ({hazard_factor})"),
        "hazardType": "기타",
        "cause": "설비·작업 조건 기반 초안 제안 (근로자 현장 확인 필수)",
        "currentMeasure": "기존 표준작업절차서(SOP) 준수",
        "frequency": freq,
        "severity": sev,
        "riskScore": score,
        "riskLevel": level,
        "actionRequired": action,
        "countermeasure": "공학적 방호장치 점검 및 작업자 안전교육 강화",
        "measureHierarchy": "ENGINEERING",
        "ownerEmpNo": null,
        "dueDate": null,
        "actionState": "OPEN",
        "evidenceRef": null,
        "residualFrequency": null,
        "residualSeverity": null,
        "aiMeta": {
            "mode": "simulation_deferred_key",
            "model": "deferred",
            "generatedAt": Utc::now(),
            "confidence": "low",
            "needsWorkerCheck": true
        }
    });

    existing_items.push(ai_item.clone());
    let next_rev = row.get::<i32, _>("rev") + 1;

    sqlx::query(
        "UPDATE ehs.risk_assessments SET items = $1, rev = $2, updated_at = NOW()
         WHERE id = $3 AND company_code = $4",
    )
    .bind(json!(existing_items))
    .bind(next_rev)
    .bind(risk_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to save ai draft item");
        ProblemDetail::internal()
    })?;

    Ok(Json(ApiResponse::ok(json!({
        "id": risk_id,
        "rev": next_rev,
        "mode": "simulation",
        "notice": "AI 초안은 참고용이며 review=PENDING 상태에서는 다음 단계 전이가 차단됩니다.",
        "addedItem": ai_item
    }))))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskTransitionReq {
    pub to: String,
    pub base_rev: i32,
    pub comment: Option<String>,
}

/// 4. POST /api/v1/ehs/risk-workflow/:id/transition (8단계 상태 전이 + 가드 + rev 충돌 + 감사로그)
pub async fn transition_risk_workflow(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(risk_id): Path<Uuid>,
    Json(req): Json<RiskTransitionReq>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let to = req.to.trim().to_ascii_uppercase();
    let required_roles = if matches!(to.as_str(), "APPROVED" | "CLOSED") {
        APPROVE_ROLES
    } else {
        RISK_WRITE_ROLES
    };
    let user = state.jwt.verify_headers(&headers, required_roles).await?;
    let company = user.company_code_or_default();

    let row = sqlx::query(
        "SELECT plant_code, assessment_type, workflow_state, items, participation,
                assessor_emp_no, shared_at, rev
         FROM ehs.risk_assessments WHERE id = $1 AND company_code = $2",
    )
    .bind(risk_id)
    .bind(company)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load risk_assessment for transition");
        ProblemDetail::internal()
    })?
    .ok_or_else(|| {
        ProblemDetail::new(StatusCode::NOT_FOUND, "risk-not-found", "Not Found", "Risk assessment not found.")
    })?;

    let current_rev: i32 = row.get("rev");
    if req.base_rev != current_rev {
        return Err(ProblemDetail::new(
            StatusCode::CONFLICT,
            "rev-conflict",
            "Revision Conflict",
            format!("baseRev({}) does not match server rev({current_rev}).", req.base_rev),
        ));
    }

    let from: String = row.get("workflow_state");
    if !is_transition_allowed(&from, &to) {
        return Err(ProblemDetail::new(
            StatusCode::CONFLICT,
            "transition-not-allowed",
            "Transition Not Allowed",
            format!("Transition {from} -> {to} is not allowed."),
        ));
    }

    let site_code: String = row.get("plant_code");
    let assessment_type: String = row.get("assessment_type");
    let author: String = row.get("assessor_emp_no");
    let actor = user.sub.as_str();
    let shared_at: Option<chrono::DateTime<Utc>> = row.get("shared_at");
    let items: Vec<Value> = serde_json::from_value(row.get("items")).unwrap_or_default();
    let participation: Vec<Value> = serde_json::from_value(row.get("participation")).unwrap_or_default();
    let crit = load_risk_criteria(&state.db, &site_code).await?;

    let errs = check_risk_guards(
        &to,
        &items,
        &participation,
        &author,
        actor,
        shared_at.is_some(),
        &crit,
    );
    if !errs.is_empty() {
        return Err(ProblemDetail::new(
            StatusCode::CONFLICT,
            "guard-failed",
            "Guard Failed",
            errs.join(" | "),
        ));
    }

    let today = (Utc::now() + chrono::Duration::hours(9)).date_naive();
    let retention_until: Option<NaiveDate> = if to == "CLOSED" {
        today.checked_add_months(chrono::Months::new(crit.retention_years * 12))
    } else {
        None
    };
    let next_due_date: Option<NaiveDate> = if to == "CLOSED" && matches!(assessment_type.as_str(), "FIRST" | "PERIODIC") {
        today.checked_add_months(chrono::Months::new(12))
    } else {
        None
    };
    let legacy_status = match to.as_str() {
        "APPROVED" => "APPROVED",
        "CLOSED" => "CLOSED",
        _ => "DRAFT",
    };

    sqlx::query(
        "UPDATE ehs.risk_assessments
         SET workflow_state = $1,
             status = $2,
             approver_emp_no = CASE WHEN $1 = 'APPROVED' THEN $3 ELSE approver_emp_no END,
             retention_until = COALESCE($4, retention_until),
             next_due_date = COALESCE($5, next_due_date),
             rev = rev + 1,
             updated_at = NOW()
         WHERE id = $6 AND company_code = $7 AND rev = $8",
    )
    .bind(&to)
    .bind(legacy_status)
    .bind(actor)
    .bind(retention_until)
    .bind(next_due_date)
    .bind(risk_id)
    .bind(company)
    .bind(current_rev)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to transition risk_assessment");
        ProblemDetail::internal()
    })?;

    write_audit(
        &state.db,
        "RISK_ASSESSMENT",
        &risk_id.to_string(),
        &format!("TRANSITION_{from}_TO_{to}"),
        &user.sub,
        user.name.as_deref().unwrap_or(&user.sub),
        Some(json!({ "workflowState": from, "rev": current_rev })),
        Some(json!({ "workflowState": to, "rev": current_rev + 1, "retentionUntil": retention_until, "nextDueDate": next_due_date })),
        req.comment.as_deref().unwrap_or(""),
    )
    .await;

    Ok(Json(ApiResponse::ok(json!({
        "id": risk_id,
        "from": from,
        "workflowState": to,
        "rev": current_rev + 1,
        "retentionUntil": retention_until,
        "nextDueDate": next_due_date
    }))))
}

/// 5. GET /api/v1/public/msds/:qr_token (인증 불필요, 최소 필드 화이트리스트, IP당 분당 60회)
pub async fn get_public_msds(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Path(qr_token): Path<String>,
) -> impl IntoResponse {
    if !state.rate_limiter.check_ok(&addr.ip().to_string(), 60) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({ "error": "RATE_LIMIT" })),
        )
            .into_response();
    }
    if !is_valid_qr_token(&qr_token) {
        return (
            StatusCode::NOT_FOUND,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({ "error": "NOT_FOUND" })),
        )
            .into_response();
    }

    let row = sqlx::query(
        "SELECT chemical_name, cas_no, signal_word, ghs_codes, h_statements, p_statements,
                emergency_action, supplier, revision_date, sds_version, plant_code
         FROM ehs.chemical_profiles
         WHERE qr_token = $1 AND workflow_state = 'ACTIVE'",
    )
    .bind(&qr_token)
    .fetch_optional(&state.db)
    .await;

    match row {
        Ok(Some(r)) => {
            // 화이트리스트: 사번·이메일·내부 사용자 ID는 절대 포함하지 않는다.
            let body = json!({
                "chemicalName": r.get::<String, _>("chemical_name"),
                "casNo": r.get::<String, _>("cas_no"),
                "signalWord": r.get::<String, _>("signal_word"),
                "ghsCodes": r.get::<Vec<String>, _>("ghs_codes"),
                "hStatements": r.get::<Value, _>("h_statements"),
                "pStatements": r.get::<Value, _>("p_statements"),
                "emergencyAction": r.get::<String, _>("emergency_action"),
                "supplier": r.get::<String, _>("supplier"),
                "revisionDate": r.get::<Option<NaiveDate>, _>("revision_date"),
                "sdsVersion": r.get::<String, _>("sds_version"),
                "siteCode": r.get::<String, _>("plant_code")
            });
            (
                StatusCode::OK,
                [(header::CACHE_CONTROL, "public, max-age=300")],
                Json(body),
            )
                .into_response()
        }
        _ => (
            StatusCode::NOT_FOUND,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({ "error": "NOT_FOUND" })),
        )
            .into_response(),
    }
}

/// 6. POST /api/v1/ehs/chemicals/:id/rotate-qr (분실·유출 라벨 무효화용 QR 토큰 재발급)
pub async fn rotate_chemical_qr(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(chem_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, RISK_WRITE_ROLES).await?;
    let company = user.company_code_or_default();
    let new_token = Uuid::new_v4().simple().to_string();

    let updated = sqlx::query(
        "UPDATE ehs.chemical_profiles SET qr_token = $1, updated_at = NOW()
         WHERE id = $2 AND company_code = $3",
    )
    .bind(&new_token)
    .bind(chem_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to rotate qr_token");
        ProblemDetail::internal()
    })?;
    if updated.rows_affected() == 0 {
        return Err(ProblemDetail::new(StatusCode::NOT_FOUND, "chemical-not-found", "Not Found", "Chemical not found."));
    }

    write_audit(
        &state.db,
        "CHEMICAL_QR",
        &chem_id.to_string(),
        "ROTATE_QR_TOKEN",
        &user.sub,
        user.name.as_deref().unwrap_or(&user.sub),
        None,
        Some(json!({ "qrTokenRotated": true })),
        "MSDS QR 토큰 재발급",
    )
    .await;

    Ok(Json(ApiResponse::ok(json!({ "id": chem_id, "qrToken": new_token }))))
}

/// 7. GET /api/v1/ehs/users/pending
pub async fn list_pending_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<Vec<Value>>>, ProblemDetail> {
    let _user = state.jwt.verify_headers(&headers, APPROVE_ROLES).await?;
    let rows = sqlx::query(
        "SELECT change_id, emp_no, change_type, site_code, workflow_state,
                suggested_role, final_role, reason, before_json, after_json, created_at
         FROM ehs.user_change_requests
         WHERE workflow_state IN ('PENDING','HOLD')
         ORDER BY created_at DESC LIMIT 100",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list pending user changes");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| {
            json!({
                "changeId": r.get::<String, _>("change_id"),
                "empNo": r.get::<String, _>("emp_no"),
                "changeType": r.get::<String, _>("change_type"),
                "siteCode": r.get::<Option<String>, _>("site_code"),
                "workflowState": r.get::<String, _>("workflow_state"),
                "suggestedRole": r.get::<String, _>("suggested_role"),
                "finalRole": r.get::<String, _>("final_role"),
                "reason": r.get::<String, _>("reason"),
                "before": r.get::<Option<Value>, _>("before_json"),
                "after": r.get::<Option<Value>, _>("after_json"),
                "createdAt": r.get::<chrono::DateTime<Utc>, _>("created_at")
            })
        })
        .collect();
    Ok(Json(ApiResponse::ok(items)))
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomingEmp {
    pub emp_no: String,
    pub name: String,
    pub site_code: Option<String>,
    pub department: String,
    pub job_title: String,
    pub retired: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncDiffReq {
    pub employees: Vec<IncomingEmp>,
    pub min_ratio_guard: Option<f64>,
}

/// 8. POST /api/v1/ehs/users/sync-diff (ERP/HRP 수신분 diff -> 승인 대기 생성, 권한 자동 부여 금지)
pub async fn sync_user_diff(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SyncDiffReq>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, &["ehs:admin"]).await?;
    let company = user.company_code_or_default();
    let ratio = req.min_ratio_guard.unwrap_or(0.8);

    let active_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ehs.employee_projections WHERE company_code = $1 AND status = 'ACTIVE'",
    )
    .bind(company)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let inc_active = req.employees.iter().filter(|e| !e.retired).count() as i64;
    if active_count > 20 && (inc_active as f64) < (active_count as f64 * ratio) {
        return Err(ProblemDetail::new(
            StatusCode::CONFLICT,
            "sync-aborted-ratio-guard",
            "Sync Aborted",
            format!("수신 활성 인원({inc_active})이 기존({active_count})의 {ratio:.0}% 미만입니다."),
        ));
    }

    let mut created = 0usize;
    let mut hold = 0usize;
    let mut deactivated = 0usize;

    for emp in &req.employees {
        if emp.retired {
            let res = sqlx::query(
                "UPDATE ehs.employee_projections SET status = 'INACTIVE', updated_at = NOW()
                 WHERE emp_no = $1 AND status = 'ACTIVE'",
            )
            .bind(&emp.emp_no)
            .execute(&state.db)
            .await;
            if res.map(|r| r.rows_affected() > 0).unwrap_or(false) {
                deactivated += 1;
                write_audit(&state.db, "USER_CHANGE", &emp.emp_no, "RETIRED_IMMEDIATE", &user.sub, "SYNC", None, Some(json!({"status":"INACTIVE"})), "ERP 퇴직 즉시 비활성화").await;
            }
            continue;
        }

        let Some(site) = emp.site_code.as_deref().filter(|s| !s.trim().is_empty()) else {
            let cid = format!("UC-{}", &Uuid::new_v4().simple().to_string()[..10]);
            let _ = sqlx::query(
                "INSERT INTO ehs.user_change_requests
                    (change_id, company_code, emp_no, change_type, site_code, workflow_state, suggested_role, final_role, reason, after_json)
                 VALUES ($1,$2,$3,'HOLD',NULL,'HOLD','ehs:inspector','ehs:inspector','사업장명 매핑 실패',$4)",
            )
            .bind(&cid)
            .bind(company)
            .bind(&emp.emp_no)
            .bind(json!(emp))
            .execute(&state.db)
            .await;
            hold += 1;
            continue;
        };

        let existing: Option<String> = sqlx::query_scalar(
            "SELECT full_name FROM ehs.employee_projections WHERE emp_no = $1",
        )
        .bind(&emp.emp_no)
        .fetch_optional(&state.db)
        .await
        .unwrap_or(None);

        let change_type = if existing.is_none() { "ADD" } else { "UPDATE" };
        let sug = suggest_role(site, &emp.department, &emp.job_title);
        let cid = format!("UC-{}", &Uuid::new_v4().simple().to_string()[..10]);
        let _ = sqlx::query(
            "INSERT INTO ehs.user_change_requests
                (change_id, company_code, emp_no, change_type, site_code, workflow_state, suggested_role, final_role, reason, after_json)
             VALUES ($1,$2,$3,$4,$5,'PENDING',$6,'ehs:inspector','ERP 동기화 승인 대기',$7)",
        )
        .bind(&cid)
        .bind(company)
        .bind(&emp.emp_no)
        .bind(change_type)
        .bind(site)
        .bind(sug)
        .bind(json!(emp))
        .execute(&state.db)
        .await;
        created += 1;
    }

    Ok(Json(ApiResponse::ok(json!({
        "created": created,
        "hold": hold,
        "deactivated": deactivated
    }))))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApproveUserReq {
    pub change_id: String,
    pub decision: String, // APPROVE | REJECT
    pub role_override: Option<String>,
}

/// 9. POST /api/v1/ehs/users/approve (본인 승인 금지, 상위 권한은 ehs:admin 필수)
pub async fn approve_user_change(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ApproveUserReq>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, APPROVE_ROLES).await?;
    let decision = req.decision.trim().to_ascii_uppercase();
    if !matches!(decision.as_str(), "APPROVE" | "REJECT") {
        return Err(ProblemDetail::bad_request("decision must be APPROVE or REJECT."));
    }

    let row = sqlx::query(
        "SELECT emp_no, change_type, site_code, workflow_state, final_role, after_json
         FROM ehs.user_change_requests WHERE change_id = $1",
    )
    .bind(req.change_id.trim())
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load user_change_request");
        ProblemDetail::internal()
    })?
    .ok_or_else(|| {
        ProblemDetail::new(StatusCode::NOT_FOUND, "change-not-found", "Not Found", "Change request not found.")
    })?;

    let state_str: String = row.get("workflow_state");
    if !matches!(state_str.as_str(), "PENDING" | "HOLD") {
        return Err(ProblemDetail::new(StatusCode::CONFLICT, "already-processed", "Already Processed", "Request already processed."));
    }
    let target_emp: String = row.get("emp_no");
    let actor = user.sub.as_str();
    if target_emp == actor {
        return Err(ProblemDetail::forbidden("SELF_APPROVAL_FORBIDDEN"));
    }

    let change_type: String = row.get("change_type");
    if change_type == "HOLD" && decision == "APPROVE" {
        return Err(ProblemDetail::new(StatusCode::CONFLICT, "hold-requires-fix", "Hold Requires Fix", "HOLD request requires site mapping fix before approval."));
    }

    let role = req
        .role_override
        .unwrap_or_else(|| row.get::<String, _>("final_role"));
    let is_elevated = matches!(role.as_str(), "ehs:admin" | "ehs:site_manager");
    if is_elevated && !user.roles.iter().any(|r| r == "ehs:admin") {
        return Err(ProblemDetail::forbidden("Only ehs:admin can grant elevated roles."));
    }

    let next_state = if decision == "APPROVE" { "APPLIED" } else { "REJECTED" };
    if decision == "APPROVE" {
        let after: Option<Value> = row.get("after_json");
        let name = after
            .as_ref()
            .and_then(|v| v.get("name"))
            .and_then(Value::as_str)
            .unwrap_or(&target_emp);
        let site: Option<String> = row.get("site_code");
        let status = if change_type == "DEACTIVATE" { "INACTIVE" } else { "ACTIVE" };
        let _ = sqlx::query(
            "INSERT INTO ehs.employee_projections (emp_no, company_code, plant_code, full_name, status, updated_at)
             VALUES ($1,$2,$3,$4,$5,NOW())
             ON CONFLICT (emp_no) DO UPDATE SET
                plant_code = COALESCE(EXCLUDED.plant_code, ehs.employee_projections.plant_code),
                full_name = EXCLUDED.full_name,
                status = EXCLUDED.status,
                updated_at = NOW()",
        )
        .bind(&target_emp)
        .bind(user.company_code_or_default())
        .bind(site.as_deref())
        .bind(name)
        .bind(status)
        .execute(&state.db)
        .await;
    }

    sqlx::query(
        "UPDATE ehs.user_change_requests
         SET workflow_state = $1, final_role = $2, decided_by = $3, decided_at = NOW()
         WHERE change_id = $4",
    )
    .bind(next_state)
    .bind(&role)
    .bind(actor)
    .bind(req.change_id.trim())
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to finalize user_change_request");
        ProblemDetail::internal()
    })?;

    write_audit(
        &state.db,
        "USER_CHANGE",
        &target_emp,
        &format!("USER_CHANGE_{decision}"),
        &user.sub,
        user.name.as_deref().unwrap_or(&user.sub),
        Some(json!({ "changeId": req.change_id, "type": change_type })),
        Some(json!({ "workflowState": next_state, "finalRole": role })),
        "사용자 변경 승인 워크플로우 처리",
    )
    .await;

    Ok(Json(ApiResponse::ok(json!({
        "changeId": req.change_id,
        "empNo": target_emp,
        "workflowState": next_state,
        "finalRole": role
    }))))
}
