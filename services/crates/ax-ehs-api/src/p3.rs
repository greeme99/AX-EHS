// AX-EHS Phase 3 실시간 경보(Ack/Resolve), 특수 소화설비 점검, AI Platform CCTV 이벤트 수신 핸들러다.

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use ehs_core::{
    events::{CloudEvent, EVT_SAFETY_ALERT_TRIGGERED},
    problem::ProblemDetail,
    ApiResponse,
};
use ehs_master_sync::verify_internal_secret;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use crate::{safety::PlantFilter, AppState};

const READ_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
    "ehs:inspector",
    "platform:executive",
];
const FIELD_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
    "ehs:inspector",
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyAlertRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub machine_code: Option<String>,
    pub source_type: String,
    pub metric: String,
    pub measured_value: Option<f64>,
    pub severity: String,
    pub status: String,
    pub ack_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectionRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub machine_code: String,
    pub facility_type: String,
    pub inspected_at: NaiveDate,
    pub result: String,
    pub notes: Option<String>,
    pub inspector_emp_no: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInspectionReq {
    pub plant_code: String,
    pub machine_code: String,
    pub facility_type: String,
    pub inspected_at: NaiveDate,
    pub result: String,
    pub notes: Option<String>,
}

/// AI Platform CCTV 비전 이상 감지 이벤트 페이로드 (ADR-008 분리 계층).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiVisionAlertPayload {
    pub company_code: String,
    pub plant_code: String,
    pub camera_zone: String,
    pub violation_type: String,
    pub confidence: f64,
    pub severity: String,
}

pub async fn list_alerts(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<SafetyAlertRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, machine_code, source_type, metric,
                measured_value, severity, status, ack_by, created_at, resolved_at
         FROM ehs.safety_alerts
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY created_at DESC LIMIT 100",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list safety_alerts");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| SafetyAlertRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            machine_code: r.get("machine_code"),
            source_type: r.get("source_type"),
            metric: r.get("metric"),
            measured_value: r.get("measured_value"),
            severity: r.get("severity"),
            status: r.get("status"),
            ack_by: r.get("ack_by"),
            created_at: r.get("created_at"),
            resolved_at: r.get("resolved_at"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

/// STD-UI-09: window.AX_NOTIFICATIONS 표준 스키마로 활성 안전 경보 피드를 반환한다.
pub async fn list_alert_feed(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<Value>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, plant_code, machine_code, source_type, metric, severity, created_at
         FROM ehs.safety_alerts
         WHERE company_code = $1 AND status IN ('OPEN','ACK')
           AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY created_at DESC LIMIT 10",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load alert feed");
        ProblemDetail::internal()
    })?;

    let mut feed: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let id: Uuid = r.get("id");
            let plant: String = r.get("plant_code");
            let machine: Option<String> = r.get("machine_code");
            let source: String = r.get("source_type");
            let metric: String = r.get("metric");
            let severity: String = r.get("severity");
            let created_at: DateTime<Utc> = r.get("created_at");
            json!({
                "id": format!("ehs-alert-{id}"),
                "kind": "alert",
                "tag": format!("EHS-{severity}"),
                "title": format!("[{plant}] {} {metric}", machine.unwrap_or(source)),
                "desc": "현장 관제·점검 화면에서 확인 및 조치하세요.",
                "time": created_at.format("%m-%d %H:%M").to_string(),
                "url": "/monitoring"
            })
        })
        .collect();

    if let Ok(doc_rows) = sqlx::query(
        "SELECT id, site_code, doc_code, title, base_status, law_flag, updated_at
         FROM ehs.iso_docs
         WHERE company_code = $1
           AND (base_status = 'OVERDUE' OR law_flag = 'LAW_CHANGED')
           AND ($2::text IS NULL OR site_code = $2)
         ORDER BY CASE WHEN base_status = 'OVERDUE' THEN 0 ELSE 1 END, updated_at DESC
         LIMIT 5",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    {
        for r in doc_rows {
            let id: Uuid = r.get("id");
            let site: String = r.get("site_code");
            let doc_code: String = r.get("doc_code");
            let title: String = r.get("title");
            let base: String = r.get("base_status");
            let flag: String = r.get("law_flag");
            let updated_at: DateTime<Utc> = r.get("updated_at");
            let tag = if base == "OVERDUE" { "ISO-OVERDUE" } else { "LAW-CHANGED" };
            let desc = if flag == "LAW_CHANGED" {
                "법령 개정 감지 — 법령·ISO 화면에서 재검토하세요."
            } else {
                "법정서류 만기 경과 — 완료 처리를 진행하세요."
            };
            feed.push(json!({
                "id": format!("ehs-iso-{id}"),
                "kind": "compliance",
                "tag": tag,
                "title": format!("[{site}] {doc_code} {title}"),
                "desc": desc,
                "time": updated_at.format("%m-%d %H:%M").to_string(),
                "url": "/compliance"
            }));
        }
    }

    Ok(Json(ApiResponse::ok(feed)))
}

pub async fn ack_alert(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(alert_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, FIELD_ROLES).await?;
    let company = user.company_code_or_default();

    let affected = sqlx::query(
        "UPDATE ehs.safety_alerts SET status = 'ACK', ack_by = $1
         WHERE id = $2 AND company_code = $3 AND status = 'OPEN'",
    )
    .bind(&user.sub)
    .bind(alert_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to ack alert");
        ProblemDetail::internal()
    })?
    .rows_affected();

    if affected == 0 {
        return Err(ProblemDetail::bad_request(
            "Open alert not found for acknowledgement.",
        ));
    }

    Ok(Json(ApiResponse::ok(json!({
        "alertId": alert_id,
        "status": "ACK",
        "ackBy": user.sub
    }))))
}

pub async fn resolve_alert(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(alert_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, FIELD_ROLES).await?;
    let company = user.company_code_or_default();

    let affected = sqlx::query(
        "UPDATE ehs.safety_alerts
         SET status = 'RESOLVED', ack_by = COALESCE(ack_by, $1), resolved_at = NOW()
         WHERE id = $2 AND company_code = $3 AND status IN ('OPEN', 'ACK')",
    )
    .bind(&user.sub)
    .bind(alert_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to resolve alert");
        ProblemDetail::internal()
    })?
    .rows_affected();

    if affected == 0 {
        return Err(ProblemDetail::bad_request(
            "Active alert not found for resolution.",
        ));
    }

    Ok(Json(ApiResponse::ok(json!({
        "alertId": alert_id,
        "status": "RESOLVED"
    }))))
}

pub async fn list_inspections(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<InspectionRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, machine_code, facility_type,
                inspected_at, result, notes, inspector_emp_no
         FROM ehs.facility_inspections
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY inspected_at DESC LIMIT 100",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list facility_inspections");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| InspectionRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            machine_code: r.get("machine_code"),
            facility_type: r.get("facility_type"),
            inspected_at: r.get("inspected_at"),
            result: r.get("result"),
            notes: r.get("notes"),
            inspector_emp_no: r.get("inspector_emp_no"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn create_inspection(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateInspectionReq>,
) -> Result<(StatusCode, Json<ApiResponse<InspectionRow>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, FIELD_ROLES).await?;
    if !matches!(
        req.facility_type.as_str(),
        "FIRE_SUPPRESSION" | "CLEANROOM_HVAC" | "GAS_DETECTOR"
    ) || !matches!(req.result.as_str(), "PASS" | "FAIL")
    {
        return Err(ProblemDetail::bad_request(
            "Invalid facilityType or result value.",
        ));
    }

    let id = Uuid::new_v4();
    let company = user.company_code_or_default().to_string();
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "failed to begin inspection tx");
        ProblemDetail::internal()
    })?;

    sqlx::query(
        "INSERT INTO ehs.facility_inspections
            (id, company_code, plant_code, machine_code, facility_type, inspected_at, result, notes, inspector_emp_no)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(&company)
    .bind(&req.plant_code)
    .bind(req.machine_code.trim())
    .bind(&req.facility_type)
    .bind(req.inspected_at)
    .bind(&req.result)
    .bind(&req.notes)
    .bind(&user.sub)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert facility_inspection");
        ProblemDetail::internal()
    })?;

    // 현장 안전 폐루프: 특수 소화설비·클린룸 점검 부적합(FAIL) 시 자동 안전 경보 + Outbox 발행
    if req.result == "FAIL" {
        let alert_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO ehs.safety_alerts
                (id, company_code, plant_code, machine_code, source_type, metric, severity, status)
             VALUES ($1, $2, $3, $4, 'INSPECTION', $5, 'WARNING', 'OPEN')",
        )
        .bind(alert_id)
        .bind(&company)
        .bind(&req.plant_code)
        .bind(req.machine_code.trim())
        .bind(format!("{}_FAIL", req.facility_type))
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to auto-create inspection failure alert");
            ProblemDetail::internal()
        })?;

        let evt = CloudEvent::new(
            EVT_SAFETY_ALERT_TRIGGERED,
            json!({
                "alertId": alert_id,
                "companyCode": company,
                "plantCode": req.plant_code,
                "machineCode": req.machine_code,
                "sourceType": "INSPECTION",
                "facilityType": req.facility_type,
                "severity": "WARNING"
            }),
        );
        let payload = serde_json::to_value(&evt).map_err(|_| ProblemDetail::internal())?;
        sqlx::query(
            "INSERT INTO ehs.outbox_events (id, event_type, aggregate_type, aggregate_id, payload, status)
             VALUES ($1, $2, 'SAFETY_ALERT', $3, $4, 'PENDING')",
        )
        .bind(Uuid::new_v4())
        .bind(EVT_SAFETY_ALERT_TRIGGERED)
        .bind(alert_id.to_string())
        .bind(payload)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to insert inspection alert outbox");
            ProblemDetail::internal()
        })?;
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "failed to commit inspection tx");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(InspectionRow {
            id,
            company_code: company,
            plant_code: req.plant_code,
            machine_code: req.machine_code,
            facility_type: req.facility_type,
            inspected_at: req.inspected_at,
            result: req.result,
            notes: req.notes,
            inspector_emp_no: user.sub,
        })),
    ))
}

/// ADR-008: AI Platform이 발행한 CCTV 비전 경보 이벤트를 멱등 수신해 safety_alerts로 적재한다.
pub async fn handle_ai_vision_alert(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(event): Json<CloudEvent<AiVisionAlertPayload>>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    let provided = headers
        .get("X-Internal-Event-Secret")
        .and_then(|v| v.to_str().ok());
    if !verify_internal_secret(&state.internal_event_secret, provided) {
        return Err(ProblemDetail::unauthorized("Invalid internal event secret."));
    }

    let mut tx = state.db.begin().await.map_err(|_| ProblemDetail::internal())?;
    let dup: Option<String> =
        sqlx::query_scalar("SELECT event_id FROM ehs.processed_events WHERE event_id = $1")
            .bind(&event.id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| ProblemDetail::internal())?;

    if dup.is_some() {
        return Ok((
            StatusCode::OK,
            Json(ApiResponse::ok(json!({
                "eventId": event.id,
                "decision": "NOOP_DUPLICATE_EVENT"
            }))),
        ));
    }

    let alert_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ehs.safety_alerts
            (id, company_code, plant_code, machine_code, source_type, metric, measured_value, severity, status)
         VALUES ($1, $2, $3, $4, 'AI_CCTV', $5, $6, $7, 'OPEN')",
    )
    .bind(alert_id)
    .bind(&event.data.company_code)
    .bind(&event.data.plant_code)
    .bind(&event.data.camera_zone)
    .bind(&event.data.violation_type)
    .bind(event.data.confidence)
    .bind(&event.data.severity)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert ai vision alert");
        ProblemDetail::internal()
    })?;

    sqlx::query("INSERT INTO ehs.processed_events (event_id, event_type) VALUES ($1, $2)")
        .bind(&event.id)
        .bind(&event.event_type)
        .execute(&mut *tx)
        .await
        .map_err(|_| ProblemDetail::internal())?;

    tx.commit().await.map_err(|_| ProblemDetail::internal())?;

    Ok((
        StatusCode::OK,
        Json(ApiResponse::ok(json!({
            "eventId": event.id,
            "alertId": alert_id,
            "decision": "APPLY"
        }))),
    ))
}
