// AX-EHS Phase 1 사업장·위험성평가·TBM·사고·CAPA 실 DB REST API 핸들러다.

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use ehs_core::{
    events::{CloudEvent, EVT_INCIDENT_REPORTED},
    problem::ProblemDetail,
    ApiResponse,
};
use ehs_domain::risk_grade;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::{
    idempotency::{
        extract_idempotency_key, lookup_idempotent_response, store_idempotent_response,
    },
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
const WRITE_SAFETY_ROLES: &[&str] = &["ehs:admin", "ehs:site_manager", "ehs:safety_officer"];
const FIELD_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
    "ehs:inspector",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlantFilter {
    pub plant_code: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub country_code: String,
    pub regulatory_regime: String,
    pub timezone: String,
    pub business_unit: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskAssessmentRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub work_center_code: Option<String>,
    pub machine_code: Option<String>,
    pub title: String,
    pub hazard_factor: String,
    pub likelihood: i16,
    pub severity: i16,
    pub risk_score: i16,
    pub risk_grade: String,
    pub mitigation_plan: String,
    pub status: String,
    pub workflow_state: String,
    pub rev: i32,
    pub assessor_emp_no: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRiskAssessmentReq {
    pub plant_code: String,
    pub work_center_code: Option<String>,
    pub machine_code: Option<String>,
    pub title: String,
    pub hazard_factor: String,
    pub likelihood: i16,
    pub severity: i16,
    pub mitigation_plan: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRiskReq {
    pub next_status: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TbmRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub work_center_code: Option<String>,
    pub meeting_date: NaiveDate,
    pub topic: String,
    pub key_hazards: String,
    pub attendee_count: i32,
    pub leader_emp_no: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTbmReq {
    pub plant_code: String,
    pub work_center_code: Option<String>,
    pub meeting_date: NaiveDate,
    pub topic: String,
    pub key_hazards: String,
    pub attendee_count: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncidentRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub incident_type: String,
    pub is_serious: bool,
    pub title: String,
    pub description: String,
    pub occurred_at: DateTime<Utc>,
    pub location_detail: Option<String>,
    pub reporter_emp_no: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateIncidentReq {
    pub plant_code: String,
    pub incident_type: String,
    pub is_serious: bool,
    pub title: String,
    pub description: String,
    pub occurred_at: DateTime<Utc>,
    pub location_detail: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapaRow {
    pub id: Uuid,
    pub incident_id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub action_title: String,
    pub owner_emp_no: String,
    pub due_date: NaiveDate,
    pub status: String,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCapaReq {
    pub action_title: String,
    pub owner_emp_no: String,
    pub due_date: NaiveDate,
}

pub async fn list_sites(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<Vec<SiteRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, country_code, regulatory_regime, timezone, business_unit
         FROM ehs.site_profiles
         WHERE company_code = $1
         ORDER BY plant_code ASC",
    )
    .bind(company)
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list site_profiles");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| SiteRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            country_code: r.get("country_code"),
            regulatory_regime: r.get("regulatory_regime"),
            timezone: r.get("timezone"),
            business_unit: r.get("business_unit"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn list_risk_assessments(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<RiskAssessmentRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, work_center_code, machine_code, title, hazard_factor,
                likelihood, severity, risk_score, mitigation_plan, status, workflow_state, rev,
                assessor_emp_no, created_at
         FROM ehs.risk_assessments
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY created_at DESC
         LIMIT 100",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list risk_assessments");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| {
            let likelihood: i16 = r.get("likelihood");
            let severity: i16 = r.get("severity");
            RiskAssessmentRow {
                id: r.get("id"),
                company_code: r.get("company_code"),
                plant_code: r.get("plant_code"),
                work_center_code: r.get("work_center_code"),
                machine_code: r.get("machine_code"),
                title: r.get("title"),
                hazard_factor: r.get("hazard_factor"),
                likelihood,
                severity,
                risk_score: r.get("risk_score"),
                risk_grade: risk_grade(likelihood, severity).to_string(),
                mitigation_plan: r.get("mitigation_plan"),
                status: r.get("status"),
                workflow_state: r.get("workflow_state"),
                rev: r.get("rev"),
                assessor_emp_no: r.get("assessor_emp_no"),
                created_at: r.get("created_at"),
            }
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn create_risk_assessment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateRiskAssessmentReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), ProblemDetail> {
    let user = state
        .jwt
        .verify_headers(&headers, WRITE_SAFETY_ROLES)
        .await?;
    let idem_key = extract_idempotency_key(&headers)?;
    if let Some(key) = idem_key.as_deref() {
        if let Some((status, cached)) = lookup_idempotent_response(&state.db, key).await? {
            return Ok((status, Json(cached)));
        }
    }
    if !(1..=5).contains(&req.likelihood) || !(1..=5).contains(&req.severity) {
        return Err(ProblemDetail::bad_request(
            "likelihood and severity must be between 1 and 5.",
        ));
    }
    if req.title.trim().is_empty() || req.hazard_factor.trim().is_empty() {
        return Err(ProblemDetail::bad_request(
            "title and hazardFactor are required.",
        ));
    }

    let id = Uuid::new_v4();
    let company = user.company_code_or_default().to_string();
    let row = sqlx::query(
        "INSERT INTO ehs.risk_assessments
            (id, company_code, plant_code, work_center_code, machine_code, title, hazard_factor,
             likelihood, severity, mitigation_plan, status, assessor_emp_no)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'DRAFT', $11)
         RETURNING risk_score, created_at",
    )
    .bind(id)
    .bind(&company)
    .bind(&req.plant_code)
    .bind(&req.work_center_code)
    .bind(&req.machine_code)
    .bind(req.title.trim())
    .bind(req.hazard_factor.trim())
    .bind(req.likelihood)
    .bind(req.severity)
    .bind(req.mitigation_plan.trim())
    .bind(&user.sub)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert risk_assessment");
        ProblemDetail::internal()
    })?;

    let resp_body = serde_json::to_value(ApiResponse::ok(RiskAssessmentRow {
        id,
        company_code: company,
        plant_code: req.plant_code,
        work_center_code: req.work_center_code,
        machine_code: req.machine_code,
        title: req.title,
        hazard_factor: req.hazard_factor,
        likelihood: req.likelihood,
        severity: req.severity,
        risk_score: row.get("risk_score"),
        risk_grade: risk_grade(req.likelihood, req.severity).to_string(),
        mitigation_plan: req.mitigation_plan,
        status: "DRAFT".to_string(),
        workflow_state: "DRAFT".to_string(),
        rev: 1,
        assessor_emp_no: user.sub,
        created_at: row.get("created_at"),
    }))
    .map_err(|_| ProblemDetail::internal())?;

    if let Some(key) = idem_key.as_deref() {
        store_idempotent_response(
            &state.db,
            key,
            "POST",
            "/api/v1/ehs/risk-assessments",
            StatusCode::CREATED,
            &resp_body,
        )
        .await?;
    }

    Ok((StatusCode::CREATED, Json(resp_body)))
}

pub async fn review_risk_assessment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(risk_id): Path<Uuid>,
    Json(req): Json<ReviewRiskReq>,
) -> Result<Json<ApiResponse<serde_json::Value>>, ProblemDetail> {
    let user = state
        .jwt
        .verify_headers(&headers, WRITE_SAFETY_ROLES)
        .await?;
    if req.next_status != "APPROVED" && req.next_status != "CLOSED" {
        return Err(ProblemDetail::bad_request(
            "nextStatus must be APPROVED or CLOSED.",
        ));
    }
    let company = user.company_code_or_default();

    let affected = sqlx::query(
        "UPDATE ehs.risk_assessments
         SET status = $1, updated_at = NOW()
         WHERE id = $2 AND company_code = $3",
    )
    .bind(&req.next_status)
    .bind(risk_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to review risk_assessment");
        ProblemDetail::internal()
    })?
    .rows_affected();

    if affected == 0 {
        return Err(ProblemDetail::bad_request("Risk assessment not found."));
    }

    Ok(Json(ApiResponse::ok(json!({
        "riskId": risk_id,
        "status": req.next_status
    }))))
}

pub async fn list_tbm(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<TbmRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, work_center_code, meeting_date, topic,
                key_hazards, attendee_count, leader_emp_no, created_at
         FROM ehs.tbm_records
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY meeting_date DESC, created_at DESC
         LIMIT 100",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list tbm_records");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| TbmRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            work_center_code: r.get("work_center_code"),
            meeting_date: r.get("meeting_date"),
            topic: r.get("topic"),
            key_hazards: r.get("key_hazards"),
            attendee_count: r.get("attendee_count"),
            leader_emp_no: r.get("leader_emp_no"),
            created_at: r.get("created_at"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn create_tbm(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateTbmReq>,
) -> Result<(StatusCode, Json<ApiResponse<TbmRow>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, FIELD_ROLES).await?;
    if req.attendee_count < 1 || req.topic.trim().is_empty() {
        return Err(ProblemDetail::bad_request(
            "topic is required and attendeeCount must be at least 1.",
        ));
    }

    let id = Uuid::new_v4();
    let company = user.company_code_or_default().to_string();
    let created_at: DateTime<Utc> = sqlx::query_scalar(
        "INSERT INTO ehs.tbm_records
            (id, company_code, plant_code, work_center_code, meeting_date, topic, key_hazards, attendee_count, leader_emp_no)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING created_at",
    )
    .bind(id)
    .bind(&company)
    .bind(&req.plant_code)
    .bind(&req.work_center_code)
    .bind(req.meeting_date)
    .bind(req.topic.trim())
    .bind(req.key_hazards.trim())
    .bind(req.attendee_count)
    .bind(&user.sub)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert tbm_record");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(TbmRow {
            id,
            company_code: company,
            plant_code: req.plant_code,
            work_center_code: req.work_center_code,
            meeting_date: req.meeting_date,
            topic: req.topic,
            key_hazards: req.key_hazards,
            attendee_count: req.attendee_count,
            leader_emp_no: user.sub,
            created_at,
        })),
    ))
}

pub async fn list_incidents(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<IncidentRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, incident_type, is_serious, title, description,
                occurred_at, location_detail, reporter_emp_no, status, created_at
         FROM ehs.incidents
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY occurred_at DESC
         LIMIT 100",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list incidents");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| IncidentRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            incident_type: r.get("incident_type"),
            is_serious: r.get("is_serious"),
            title: r.get("title"),
            description: r.get("description"),
            occurred_at: r.get("occurred_at"),
            location_detail: r.get("location_detail"),
            reporter_emp_no: r.get("reporter_emp_no"),
            status: r.get("status"),
            created_at: r.get("created_at"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn create_incident(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateIncidentReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, FIELD_ROLES).await?;
    let idem_key = extract_idempotency_key(&headers)?;
    if let Some(key) = idem_key.as_deref() {
        if let Some((status, cached)) = lookup_idempotent_response(&state.db, key).await? {
            return Ok((status, Json(cached)));
        }
    }
    if req.incident_type != "ACCIDENT" && req.incident_type != "NEAR_MISS" {
        return Err(ProblemDetail::bad_request(
            "incidentType must be ACCIDENT or NEAR_MISS.",
        ));
    }
    if req.title.trim().is_empty() {
        return Err(ProblemDetail::bad_request("title is required."));
    }

    let id = Uuid::new_v4();
    let company = user.company_code_or_default().to_string();

    // STD-ARC-05: 사고 등록과 Outbox 이벤트(com.ax.ehs.incident.reported.v1)를 단일 트랜잭션으로 기록한다.
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "failed to begin incident tx");
        ProblemDetail::internal()
    })?;

    let created_at: DateTime<Utc> = sqlx::query_scalar(
        "INSERT INTO ehs.incidents
            (id, company_code, plant_code, incident_type, is_serious, title, description,
             occurred_at, location_detail, reporter_emp_no, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'REPORTED')
         RETURNING created_at",
    )
    .bind(id)
    .bind(&company)
    .bind(&req.plant_code)
    .bind(&req.incident_type)
    .bind(req.is_serious)
    .bind(req.title.trim())
    .bind(req.description.trim())
    .bind(req.occurred_at)
    .bind(&req.location_detail)
    .bind(&user.sub)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert incident");
        ProblemDetail::internal()
    })?;

    let evt = CloudEvent::new(
        EVT_INCIDENT_REPORTED,
        json!({
            "incidentId": id,
            "companyCode": company,
            "plantCode": req.plant_code,
            "incidentType": req.incident_type,
            "isSerious": req.is_serious,
            "title": req.title
        }),
    );
    let evt_json = serde_json::to_value(&evt).map_err(|_| ProblemDetail::internal())?;

    sqlx::query(
        "INSERT INTO ehs.outbox_events (id, event_type, aggregate_type, aggregate_id, payload, status)
         VALUES ($1, $2, 'INCIDENT', $3, $4, 'PENDING')",
    )
    .bind(Uuid::new_v4())
    .bind(EVT_INCIDENT_REPORTED)
    .bind(id.to_string())
    .bind(evt_json)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert outbox event");
        ProblemDetail::internal()
    })?;

    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "failed to commit incident tx");
        ProblemDetail::internal()
    })?;

    let resp_body = serde_json::to_value(ApiResponse::ok(IncidentRow {
        id,
        company_code: company,
        plant_code: req.plant_code,
        incident_type: req.incident_type,
        is_serious: req.is_serious,
        title: req.title,
        description: req.description,
        occurred_at: req.occurred_at,
        location_detail: req.location_detail,
        reporter_emp_no: user.sub,
        status: "REPORTED".to_string(),
        created_at,
    }))
    .map_err(|_| ProblemDetail::internal())?;

    if let Some(key) = idem_key.as_deref() {
        store_idempotent_response(
            &state.db,
            key,
            "POST",
            "/api/v1/ehs/incidents",
            StatusCode::CREATED,
            &resp_body,
        )
        .await?;
    }

    Ok((StatusCode::CREATED, Json(resp_body)))
}

pub async fn list_capas(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(incident_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<CapaRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, incident_id, company_code, plant_code, action_title, owner_emp_no,
                due_date, status, completed_at, created_at
         FROM ehs.corrective_actions
         WHERE company_code = $1 AND incident_id = $2
         ORDER BY due_date ASC",
    )
    .bind(company)
    .bind(incident_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list capas");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| CapaRow {
            id: r.get("id"),
            incident_id: r.get("incident_id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            action_title: r.get("action_title"),
            owner_emp_no: r.get("owner_emp_no"),
            due_date: r.get("due_date"),
            status: r.get("status"),
            completed_at: r.get("completed_at"),
            created_at: r.get("created_at"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn create_capa(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(incident_id): Path<Uuid>,
    Json(req): Json<CreateCapaReq>,
) -> Result<(StatusCode, Json<ApiResponse<CapaRow>>), ProblemDetail> {
    let user = state
        .jwt
        .verify_headers(&headers, WRITE_SAFETY_ROLES)
        .await?;
    if req.action_title.trim().is_empty() || req.owner_emp_no.trim().is_empty() {
        return Err(ProblemDetail::bad_request(
            "actionTitle and ownerEmpNo are required.",
        ));
    }

    let company = user.company_code_or_default().to_string();
    let plant_code: Option<String> = sqlx::query_scalar(
        "SELECT plant_code FROM ehs.incidents WHERE id = $1 AND company_code = $2",
    )
    .bind(incident_id)
    .bind(&company)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to find incident for capa");
        ProblemDetail::internal()
    })?;

    let Some(plant_code) = plant_code else {
        return Err(ProblemDetail::bad_request("Referenced incident not found."));
    };

    let id = Uuid::new_v4();
    let created_at: DateTime<Utc> = sqlx::query_scalar(
        "INSERT INTO ehs.corrective_actions
            (id, incident_id, company_code, plant_code, action_title, owner_emp_no, due_date, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'OPEN')
         RETURNING created_at",
    )
    .bind(id)
    .bind(incident_id)
    .bind(&company)
    .bind(&plant_code)
    .bind(req.action_title.trim())
    .bind(req.owner_emp_no.trim())
    .bind(req.due_date)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert capa");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(CapaRow {
            id,
            incident_id,
            company_code: company,
            plant_code,
            action_title: req.action_title,
            owner_emp_no: req.owner_emp_no,
            due_date: req.due_date,
            status: "OPEN".to_string(),
            completed_at: None,
            created_at,
        })),
    ))
}

pub async fn complete_capa(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(capa_id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, ProblemDetail> {
    let user = state
        .jwt
        .verify_headers(&headers, WRITE_SAFETY_ROLES)
        .await?;
    let company = user.company_code_or_default();

    let affected = sqlx::query(
        "UPDATE ehs.corrective_actions
         SET status = 'CLOSED', completed_at = NOW()
         WHERE id = $1 AND company_code = $2 AND status <> 'CLOSED'",
    )
    .bind(capa_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to complete capa");
        ProblemDetail::internal()
    })?
    .rows_affected();

    if affected == 0 {
        return Err(ProblemDetail::bad_request("Open CAPA not found."));
    }

    Ok(Json(ApiResponse::ok(json!({
        "capaId": capa_id,
        "status": "CLOSED"
    }))))
}
