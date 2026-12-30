// 벤치마킹 Top 4(VelocityEHS·SpheraCloud·SK쉴더스 SUMiT·이지스EHS) 100% 기능 보완 API 핸들러다.

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use ehs_core::{problem::ProblemDetail, ApiResponse};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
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
const WRITE_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
];

/// OSHA 글로벌 표준 안전지표(LTIR / TRIR) 계산: (건수 * 200,000) / 총 노출 근로시간.
pub fn compute_incident_rate(count: i64, exposure_hours: f64) -> f64 {
    if exposure_hours <= 0.0 {
        return 0.0;
    }
    ((count as f64 * 200_000.0) / exposure_hours * 100.0).round() / 100.0
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteFilter {
    pub site_code: Option<String>,
    pub plant_code: Option<String>,
}

/// 1. GET /api/v1/ehs/compliance/sapa-checks (중대재해처벌법 시행령 제4·5조 자가진단 + 실시간 이행률)
pub async fn list_sapa_checks(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<SiteFilter>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();
    let site = filter.site_code.or(filter.plant_code);

    let rows = sqlx::query(
        "SELECT id, site_code, clause_code, title, category, check_date, evidence_ref,
                owner_emp_no, status, note, updated_at
         FROM ehs.sapa_obligation_checks
         WHERE company_code = $1 AND ($2::text IS NULL OR site_code = $2)
         ORDER BY clause_code ASC",
    )
    .bind(company)
    .bind(site.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load sapa_obligation_checks");
        ProblemDetail::internal()
    })?;

    let mut compliant = 0usize;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let check_date: Option<NaiveDate> = r.get("check_date");
            let evidence_ref: Option<String> = r.get("evidence_ref");
            let has_evidence = evidence_ref.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
            // 하드코딩 금지: 증빙 + 점검일이 모두 있어야 이행(COMPLIANT)으로 판정
            let computed_status = if has_evidence && check_date.is_some() {
                compliant += 1;
                "COMPLIANT"
            } else {
                "NON_COMPLIANT"
            };
            json!({
                "id": r.get::<Uuid, _>("id"),
                "siteCode": r.get::<String, _>("site_code"),
                "clauseCode": r.get::<String, _>("clause_code"),
                "title": r.get::<String, _>("title"),
                "category": r.get::<String, _>("category"),
                "checkDate": check_date,
                "evidenceRef": evidence_ref,
                "ownerEmpNo": r.get::<String, _>("owner_emp_no"),
                "status": computed_status,
                "note": r.get::<String, _>("note"),
                "updatedAt": r.get::<DateTime<Utc>, _>("updated_at"),
            })
        })
        .collect();

    let total = items.len();
    let rate_pct = if total == 0 {
        0.0
    } else {
        ((compliant as f64 / total as f64) * 1000.0).round() / 10.0
    };

    Ok(Json(ApiResponse::ok(json!({
        "total": total,
        "compliant": compliant,
        "complianceRatePct": rate_pct,
        "items": items
    }))))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSapaReq {
    pub check_date: Option<NaiveDate>,
    pub evidence_ref: Option<String>,
    pub note: Option<String>,
}

/// 2. POST /api/v1/ehs/compliance/sapa-checks/:id/update
pub async fn update_sapa_check(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateSapaReq>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, WRITE_ROLES).await?;
    let company = user.company_code_or_default();
    let has_ev = req.evidence_ref.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    let check_date = req.check_date.unwrap_or_else(|| (Utc::now() + chrono::Duration::hours(9)).date_naive());
    let status = if has_ev { "COMPLIANT" } else { "NON_COMPLIANT" };

    let updated = sqlx::query(
        "UPDATE ehs.sapa_obligation_checks
         SET check_date = $1, evidence_ref = $2, note = COALESCE($3, note), status = $4, updated_at = NOW()
         WHERE id = $5 AND company_code = $6",
    )
    .bind(check_date)
    .bind(req.evidence_ref.as_deref())
    .bind(req.note.as_deref())
    .bind(status)
    .bind(id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to update sapa check");
        ProblemDetail::internal()
    })?;
    if updated.rows_affected() == 0 {
        return Err(ProblemDetail::new(StatusCode::NOT_FOUND, "sapa-not-found", "Not Found", "SAPA check not found."));
    }
    Ok(Json(ApiResponse::ok(json!({ "id": id, "status": status, "checkDate": check_date }))))
}

/// 3. POST /api/v1/ehs/compliance/iso-docs/:id/verify (초안 [검증] 플래그 확정 해제)
pub async fn verify_iso_doc(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, WRITE_ROLES).await?;
    let company = user.company_code_or_default();
    let updated = sqlx::query(
        "UPDATE ehs.iso_docs SET needs_verification = FALSE, rev = rev + 1, updated_at = NOW()
         WHERE id = $1 AND company_code = $2",
    )
    .bind(id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to verify iso doc");
        ProblemDetail::internal()
    })?;
    if updated.rows_affected() == 0 {
        return Err(ProblemDetail::new(StatusCode::NOT_FOUND, "iso-doc-not-found", "Not Found", "ISO document not found."));
    }
    Ok(Json(ApiResponse::ok(json!({ "id": id, "needsVerification": false }))))
}

/// 4. GET /api/v1/ehs/emergency-drills
pub async fn list_emergency_drills(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<SiteFilter>,
) -> Result<Json<ApiResponse<Vec<Value>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();
    let plant = filter.plant_code.or(filter.site_code);
    let rows = sqlx::query(
        "SELECT id, plant_code, scenario_type, title, drill_date, participant_cnt,
                checklist_json, result, leader_emp_no, note, created_at
         FROM ehs.emergency_drills
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY drill_date DESC, created_at DESC LIMIT 50",
    )
    .bind(company)
    .bind(plant.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list emergency drills");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "plantCode": r.get::<String, _>("plant_code"),
                "scenarioType": r.get::<String, _>("scenario_type"),
                "title": r.get::<String, _>("title"),
                "drillDate": r.get::<NaiveDate, _>("drill_date"),
                "participantCnt": r.get::<i32, _>("participant_cnt"),
                "checklist": r.get::<Value, _>("checklist_json"),
                "result": r.get::<String, _>("result"),
                "leaderEmpNo": r.get::<String, _>("leader_emp_no"),
                "note": r.get::<String, _>("note"),
                "createdAt": r.get::<DateTime<Utc>, _>("created_at")
            })
        })
        .collect();
    Ok(Json(ApiResponse::ok(items)))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDrillReq {
    pub plant_code: String,
    pub scenario_type: String,
    pub title: String,
    pub drill_date: Option<NaiveDate>,
    pub participant_cnt: Option<i32>,
    pub checklist: Option<Vec<Value>>,
    pub result: Option<String>,
    pub note: Option<String>,
}

/// 5. POST /api/v1/ehs/emergency-drills
pub async fn create_emergency_drill(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateDrillReq>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, WRITE_ROLES).await?;
    let company = user.company_code_or_default();
    if !matches!(
        req.scenario_type.as_str(),
        "BATTERY_THERMAL" | "CHEMICAL_SPILL" | "FIRE" | "CONFINED_RESCUE" | "POWER_OUTAGE"
    ) {
        return Err(ProblemDetail::bad_request("invalid scenarioType."));
    }
    let result = req.result.as_deref().unwrap_or("PASS");
    if !matches!(result, "PASS" | "NEEDS_IMPROVEMENT" | "FAIL") {
        return Err(ProblemDetail::bad_request("invalid drill result."));
    }
    let id = Uuid::new_v4();
    let drill_date = req.drill_date.unwrap_or_else(|| (Utc::now() + chrono::Duration::hours(9)).date_naive());
    let checklist = json!(req.checklist.unwrap_or_default());

    sqlx::query(
        "INSERT INTO ehs.emergency_drills
            (id, company_code, plant_code, scenario_type, title, drill_date, participant_cnt, checklist_json, result, leader_emp_no, note)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
    )
    .bind(id)
    .bind(company)
    .bind(req.plant_code.trim())
    .bind(&req.scenario_type)
    .bind(req.title.trim())
    .bind(drill_date)
    .bind(req.participant_cnt.unwrap_or(1).max(1))
    .bind(&checklist)
    .bind(result)
    .bind(&user.sub)
    .bind(req.note.as_deref().unwrap_or(""))
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to create emergency drill");
        ProblemDetail::internal()
    })?;

    Ok((StatusCode::CREATED, Json(ApiResponse::ok(json!({ "id": id, "result": result, "drillDate": drill_date })))))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootCauseReq {
    pub is_recordable: Option<bool>,
    pub lost_time_days: Option<i32>,
    pub root_cause_5why: Vec<String>,
}

/// 6. POST /api/v1/ehs/incidents/:id/root-cause (5-Why 원인조사 및 LTIR/TRIR 입력)
pub async fn update_incident_root_cause(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(incident_id): Path<Uuid>,
    Json(req): Json<RootCauseReq>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, WRITE_ROLES).await?;
    let company = user.company_code_or_default();
    let updated = sqlx::query(
        "UPDATE ehs.incidents
         SET is_recordable = COALESCE($1, is_recordable),
             lost_time_days = COALESCE($2, lost_time_days),
             root_cause_5why = $3,
             updated_at = NOW()
         WHERE id = $4 AND company_code = $5",
    )
    .bind(req.is_recordable)
    .bind(req.lost_time_days.map(|d| d.max(0)))
    .bind(json!(req.root_cause_5why))
    .bind(incident_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to update incident 5-why");
        ProblemDetail::internal()
    })?;
    if updated.rows_affected() == 0 {
        return Err(ProblemDetail::new(StatusCode::NOT_FOUND, "incident-not-found", "Not Found", "Incident not found."));
    }
    Ok(Json(ApiResponse::ok(json!({ "id": incident_id, "updated": true }))))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyRateQuery {
    pub plant_code: Option<String>,
    pub exposure_hours: Option<f64>,
}

/// 7. GET /api/v1/ehs/analytics/safety-rates (VelocityEHS 글로벌 표준 LTIR / TRIR)
pub async fn get_safety_rates(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<SafetyRateQuery>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();
    // 기본값: 국내외 제조사업장 연간 추정 노출시간 500,000시간 (쿼리로 실측치 지정 가능)
    let hours = q.exposure_hours.unwrap_or(500_000.0).max(1.0);

    let row = sqlx::query(
        "SELECT
            COUNT(*) AS total_incidents,
            COUNT(*) FILTER (WHERE incident_type = 'NEAR_MISS') AS near_misses,
            COUNT(*) FILTER (WHERE is_recordable = TRUE OR is_serious = TRUE) AS recordable_cases,
            COUNT(*) FILTER (WHERE lost_time_days > 0 OR is_serious = TRUE) AS lost_time_cases,
            COALESCE(SUM(lost_time_days), 0) AS total_lost_days
         FROM ehs.incidents
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)",
    )
    .bind(company)
    .bind(q.plant_code.as_deref())
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to compute safety rates");
        ProblemDetail::internal()
    })?;

    let recordable: i64 = row.get("recordable_cases");
    let lost_time: i64 = row.get("lost_time_cases");
    let trir = compute_incident_rate(recordable, hours);
    let ltir = compute_incident_rate(lost_time, hours);

    Ok(Json(ApiResponse::ok(json!({
        "plantCode": q.plant_code.unwrap_or_else(|| "ALL".to_string()),
        "exposureHours": hours,
        "totalIncidents": row.get::<i64, _>("total_incidents"),
        "nearMisses": row.get::<i64, _>("near_misses"),
        "recordableCases": recordable,
        "lostTimeCases": lost_time,
        "totalLostDays": row.get::<i64, _>("total_lost_days"),
        "trir": trir,
        "ltir": ltir
    }))))
}

/// 8. GET /api/v1/ehs/analytics/esg-audit (SpheraCloud 고객사 감사 대응 RoHS/REACH·Scope 1·2 매트릭스)
pub async fn get_esg_audit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<SiteFilter>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();
    let plant = filter.plant_code.or(filter.site_code);

    let row = sqlx::query(
        "SELECT
            (SELECT COUNT(*) FROM ehs.chemical_profiles WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)) AS total_chemicals,
            (SELECT COUNT(*) FROM ehs.chemical_profiles WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2) AND rohs_compliant = TRUE) AS rohs_compliant,
            (SELECT COUNT(*) FROM ehs.chemical_profiles WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2) AND reach_svhc = TRUE) AS reach_svhc_count,
            (SELECT COUNT(*) FROM ehs.waste_manifests WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)) AS waste_manifests,
            (SELECT COUNT(*) FROM ehs.emission_records WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)) AS emission_records,
            (SELECT COUNT(*) FROM ehs.iso_docs WHERE company_code = $1 AND ($2::text IS NULL OR site_code = $2) AND base_status != 'OVERDUE' AND law_flag = 'NONE') AS iso_compliant_docs,
            (SELECT COUNT(*) FROM ehs.iso_docs WHERE company_code = $1 AND ($2::text IS NULL OR site_code = $2)) AS iso_total_docs",
    )
    .bind(company)
    .bind(plant.as_deref())
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load esg audit summary");
        ProblemDetail::internal()
    })?;

    let total_chem: i64 = row.get("total_chemicals");
    let rohs_ok: i64 = row.get("rohs_compliant");
    let rohs_rate = if total_chem == 0 {
        100.0
    } else {
        ((rohs_ok as f64 / total_chem as f64) * 1000.0).round() / 10.0
    };
    let iso_total: i64 = row.get("iso_total_docs");
    let iso_ok: i64 = row.get("iso_compliant_docs");
    let iso_rate = if iso_total == 0 {
        100.0
    } else {
        ((iso_ok as f64 / iso_total as f64) * 1000.0).round() / 10.0
    };

    Ok(Json(ApiResponse::ok(json!({
        "plantCode": plant.unwrap_or_else(|| "ALL".to_string()),
        "totalChemicals": total_chem,
        "rohsCompliant": rohs_ok,
        "rohsRatePct": rohs_rate,
        "reachSvhcCount": row.get::<i64, _>("reach_svhc_count"),
        "wasteManifests": row.get::<i64, _>("waste_manifests"),
        "emissionRecords": row.get::<i64, _>("emission_records"),
        "isoCompliantDocs": iso_ok,
        "isoTotalDocs": iso_total,
        "isoComplianceRatePct": iso_rate
    }))))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtwChecklistReq {
    pub prework_checklist: Vec<Value>,
    pub contractor_verified: bool,
}

/// 9. POST /api/v1/ehs/work-permits/:id/checklist (PTW 작업 전 안전 체크리스트 및 도급 검증)
pub async fn update_ptw_checklist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(permit_id): Path<Uuid>,
    Json(req): Json<PtwChecklistReq>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, WRITE_ROLES).await?;
    let company = user.company_code_or_default();
    let updated = sqlx::query(
        "UPDATE ehs.work_permits
         SET prework_checklist = $1, contractor_verified = $2, updated_at = NOW()
         WHERE id = $3 AND company_code = $4",
    )
    .bind(json!(req.prework_checklist))
    .bind(req.contractor_verified)
    .bind(permit_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to update ptw checklist");
        ProblemDetail::internal()
    })?;
    if updated.rows_affected() == 0 {
        return Err(ProblemDetail::new(StatusCode::NOT_FOUND, "ptw-not-found", "Not Found", "Work permit not found."));
    }
    Ok(Json(ApiResponse::ok(json!({ "id": permit_id, "contractorVerified": req.contractor_verified }))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incident_rate_matches_osha_formula() {
        assert_eq!(compute_incident_rate(2, 500_000.0), 0.8);
        assert_eq!(compute_incident_rate(0, 500_000.0), 0.0);
        assert_eq!(compute_incident_rate(3, 0.0), 0.0);
    }
}
