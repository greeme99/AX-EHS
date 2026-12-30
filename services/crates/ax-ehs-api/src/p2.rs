// AX-EHS Phase 2 동적 법정 서식, 고위험 작업허가(PTW), 화학물질/SDS, 폐기물 인계서 API 핸들러다.

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use ehs_core::{
    events::{CloudEvent, EVT_CHEMICAL_REGULATED, EVT_WORK_PERMIT_APPROVED},
    problem::ProblemDetail,
    ApiResponse,
};
use ehs_domain::PermitStatus;
use ehs_forms::{validate_submission, FormTemplateSpec};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    idempotency::{
        extract_idempotency_key, lookup_idempotent_response, store_idempotent_response,
    },
    safety::PlantFilter,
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
const PTW_APPROVE_ROLES: &[&str] = &["ehs:admin", "ehs:site_manager", "ehs:safety_officer"];
const ENV_WRITE_ROLES: &[&str] = &["ehs:admin", "ehs:site_manager", "ehs:env_officer"];
const FIELD_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
    "ehs:inspector",
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormTemplateRow {
    pub id: Uuid,
    pub template_code: String,
    pub regime: String,
    pub version: i32,
    pub schema_json: Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitFormReq {
    pub plant_code: String,
    pub template_code: String,
    pub template_version: i32,
    pub payload_json: Value,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormSubmissionRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub template_code: String,
    pub template_version: i32,
    pub approval_status: String,
    pub submitted_by: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewFormReq {
    pub decision: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkPermitRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub permit_type: String,
    pub work_location: String,
    pub contractor_partner_code: Option<String>,
    pub valid_from: DateTime<Utc>,
    pub valid_to: DateTime<Utc>,
    pub status: String,
    pub requester_emp_no: String,
    pub approver_emp_no: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorkPermitReq {
    pub plant_code: String,
    pub permit_type: String,
    pub work_location: String,
    pub contractor_partner_code: Option<String>,
    pub valid_from: DateTime<Utc>,
    pub valid_to: DateTime<Utc>,
    #[serde(default)]
    pub safety_checklist: Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionPermitReq {
    pub next_status: PermitStatus,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChemicalRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub item_code: String,
    pub chemical_name: String,
    pub cas_no: String,
    pub ghs_codes: Vec<String>,
    pub sds_version: String,
    pub rohs_compliant: bool,
    pub reach_svhc: bool,
    pub storage_location: Option<String>,
    pub qr_token: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateChemicalReq {
    pub plant_code: String,
    pub item_code: String,
    pub mdm_item_id: Option<Uuid>,
    pub chemical_name: String,
    pub cas_no: String,
    #[serde(default)]
    pub ghs_codes: Vec<String>,
    pub sds_version: String,
    pub rohs_compliant: bool,
    pub reach_svhc: bool,
    pub storage_location: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChemicalUsageRow {
    pub id: Uuid,
    pub chemical_id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub tx_type: String,
    pub quantity: f64,
    pub unit: String,
    pub handler_emp_no: String,
    pub work_note: Option<String>,
    pub logged_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateChemicalUsageReq {
    pub tx_type: String,
    pub quantity: f64,
    pub unit: String,
    pub work_note: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WasteManifestRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub waste_code: String,
    pub waste_name: String,
    pub quantity_kg: f64,
    pub vendor_partner_code: String,
    pub allbaro_slip_no: Option<String>,
    pub disposed_at: NaiveDate,
    pub status: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWasteManifestReq {
    pub plant_code: String,
    pub waste_code: String,
    pub waste_name: String,
    pub quantity_kg: f64,
    pub vendor_partner_code: String,
    pub allbaro_slip_no: Option<String>,
    pub disposed_at: NaiveDate,
}

fn parse_permit_status(s: &str) -> Option<PermitStatus> {
    match s {
        "DRAFT" => Some(PermitStatus::Draft),
        "SUBMITTED" => Some(PermitStatus::Submitted),
        "APPROVED" => Some(PermitStatus::Approved),
        "REJECTED" => Some(PermitStatus::Rejected),
        "CLOSED" => Some(PermitStatus::Closed),
        _ => None,
    }
}

fn permit_status_str(s: PermitStatus) -> &'static str {
    match s {
        PermitStatus::Draft => "DRAFT",
        PermitStatus::Submitted => "SUBMITTED",
        PermitStatus::Approved => "APPROVED",
        PermitStatus::Rejected => "REJECTED",
        PermitStatus::Closed => "CLOSED",
    }
}

pub async fn list_form_templates(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<Vec<FormTemplateRow>>>, ProblemDetail> {
    state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let rows = sqlx::query(
        "SELECT id, template_code, regime, version, schema_json
         FROM ehs.form_templates
         WHERE is_active = TRUE
         ORDER BY template_code ASC, version DESC",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list form_templates");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| FormTemplateRow {
            id: r.get("id"),
            template_code: r.get("template_code"),
            regime: r.get("regime"),
            version: r.get("version"),
            schema_json: r.get("schema_json"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn submit_form(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SubmitFormReq>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, FIELD_ROLES).await?;
    let row = sqlx::query(
        "SELECT regime, schema_json FROM ehs.form_templates
         WHERE template_code = $1 AND version = $2 AND is_active = TRUE",
    )
    .bind(&req.template_code)
    .bind(req.template_version)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to query form_template");
        ProblemDetail::internal()
    })?;

    let Some(row) = row else {
        return Err(ProblemDetail::bad_request("Active form template not found."));
    };
    let regime: String = row.get("regime");
    let schema_json: Value = row.get("schema_json");
    let required_fields = schema_json
        .get("required")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let spec = FormTemplateSpec {
        template_code: req.template_code.clone(),
        regime,
        version: req.template_version,
        required_fields,
    };
    if let Err(missing) = validate_submission(&spec, &req.payload_json) {
        return Err(ProblemDetail::bad_request(format!(
            "Missing required form fields: {}",
            missing.join(", ")
        )));
    }

    let id = Uuid::new_v4();
    let company = user.company_code_or_default().to_string();
    sqlx::query(
        "INSERT INTO ehs.form_submissions
            (id, company_code, plant_code, template_code, template_version, payload_json, approval_status, submitted_by)
         VALUES ($1, $2, $3, $4, $5, $6, 'SUBMITTED', $7)",
    )
    .bind(id)
    .bind(&company)
    .bind(&req.plant_code)
    .bind(&req.template_code)
    .bind(req.template_version)
    .bind(&req.payload_json)
    .bind(&user.sub)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert form_submission");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(json!({
            "id": id,
            "templateCode": req.template_code,
            "approvalStatus": "SUBMITTED"
        }))),
    ))
}

pub async fn list_form_submissions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<FormSubmissionRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, template_code, template_version,
                approval_status, submitted_by, created_at
         FROM ehs.form_submissions
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY created_at DESC LIMIT 100",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list form_submissions");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| FormSubmissionRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            template_code: r.get("template_code"),
            template_version: r.get("template_version"),
            approval_status: r.get("approval_status"),
            submitted_by: r.get("submitted_by"),
            created_at: r.get("created_at"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn review_form_submission(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(submission_id): Path<Uuid>,
    Json(req): Json<ReviewFormReq>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state
        .jwt
        .verify_headers(&headers, PTW_APPROVE_ROLES)
        .await?;
    if req.decision != "APPROVED" && req.decision != "REJECTED" {
        return Err(ProblemDetail::bad_request(
            "decision must be APPROVED or REJECTED.",
        ));
    }
    let company = user.company_code_or_default();

    let affected = sqlx::query(
        "UPDATE ehs.form_submissions
         SET approval_status = $1
         WHERE id = $2 AND company_code = $3 AND approval_status = 'SUBMITTED'",
    )
    .bind(&req.decision)
    .bind(submission_id)
    .bind(company)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to review form_submission");
        ProblemDetail::internal()
    })?
    .rows_affected();

    if affected == 0 {
        return Err(ProblemDetail::bad_request(
            "Submitted form not found for review.",
        ));
    }

    Ok(Json(ApiResponse::ok(json!({
        "submissionId": submission_id,
        "approvalStatus": req.decision
    }))))
}

pub async fn list_work_permits(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<WorkPermitRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, permit_type, work_location, contractor_partner_code,
                valid_from, valid_to, status, requester_emp_no, approver_emp_no
         FROM ehs.work_permits
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY created_at DESC LIMIT 100",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list work_permits");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| WorkPermitRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            permit_type: r.get("permit_type"),
            work_location: r.get("work_location"),
            contractor_partner_code: r.get("contractor_partner_code"),
            valid_from: r.get("valid_from"),
            valid_to: r.get("valid_to"),
            status: r.get("status"),
            requester_emp_no: r.get("requester_emp_no"),
            approver_emp_no: r.get("approver_emp_no"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn create_work_permit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateWorkPermitReq>,
) -> Result<(StatusCode, Json<Value>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, FIELD_ROLES).await?;
    let idem_key = extract_idempotency_key(&headers)?;
    if let Some(key) = idem_key.as_deref() {
        if let Some((status, cached)) = lookup_idempotent_response(&state.db, key).await? {
            return Ok((status, Json(cached)));
        }
    }
    if req.valid_to <= req.valid_from || req.work_location.trim().is_empty() {
        return Err(ProblemDetail::bad_request(
            "workLocation is required and validTo must be after validFrom.",
        ));
    }

    let id = Uuid::new_v4();
    let company = user.company_code_or_default().to_string();
    sqlx::query(
        "INSERT INTO ehs.work_permits
            (id, company_code, plant_code, permit_type, work_location, contractor_partner_code,
             valid_from, valid_to, safety_checklist, status, requester_emp_no)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'DRAFT', $10)",
    )
    .bind(id)
    .bind(&company)
    .bind(&req.plant_code)
    .bind(&req.permit_type)
    .bind(req.work_location.trim())
    .bind(&req.contractor_partner_code)
    .bind(req.valid_from)
    .bind(req.valid_to)
    .bind(if req.safety_checklist.is_null() {
        json!({})
    } else {
        req.safety_checklist
    })
    .bind(&user.sub)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert work_permit");
        ProblemDetail::internal()
    })?;

    let resp_body = serde_json::to_value(ApiResponse::ok(WorkPermitRow {
        id,
        company_code: company,
        plant_code: req.plant_code,
        permit_type: req.permit_type,
        work_location: req.work_location,
        contractor_partner_code: req.contractor_partner_code,
        valid_from: req.valid_from,
        valid_to: req.valid_to,
        status: "DRAFT".to_string(),
        requester_emp_no: user.sub,
        approver_emp_no: None,
    }))
    .map_err(|_| ProblemDetail::internal())?;

    if let Some(key) = idem_key.as_deref() {
        store_idempotent_response(
            &state.db,
            key,
            "POST",
            "/api/v1/ehs/work-permits",
            StatusCode::CREATED,
            &resp_body,
        )
        .await?;
    }

    Ok((StatusCode::CREATED, Json(resp_body)))
}

pub async fn transition_work_permit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(permit_id): Path<Uuid>,
    Json(req): Json<TransitionPermitReq>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let required = match req.next_status {
        PermitStatus::Approved | PermitStatus::Rejected => PTW_APPROVE_ROLES,
        _ => FIELD_ROLES,
    };
    let user = state.jwt.verify_headers(&headers, required).await?;
    let company = user.company_code_or_default().to_string();

    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "failed to begin ptw tx");
        ProblemDetail::internal()
    })?;

    let row = sqlx::query(
        "SELECT plant_code, permit_type, status FROM ehs.work_permits
         WHERE id = $1 AND company_code = $2 FOR UPDATE",
    )
    .bind(permit_id)
    .bind(&company)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to lock work_permit");
        ProblemDetail::internal()
    })?;

    let Some(row) = row else {
        return Err(ProblemDetail::bad_request("Work permit not found."));
    };
    let cur_str: String = row.get("status");
    let current = parse_permit_status(&cur_str).ok_or_else(ProblemDetail::internal)?;
    if !current.can_transition_to(req.next_status) {
        return Err(ProblemDetail::bad_request(format!(
            "Invalid PTW status transition from {cur_str}."
        )));
    }

    let next_str = permit_status_str(req.next_status);
    let approver = if matches!(req.next_status, PermitStatus::Approved | PermitStatus::Rejected) {
        Some(user.sub.clone())
    } else {
        None
    };

    sqlx::query(
        "UPDATE ehs.work_permits
         SET status = $1, approver_emp_no = COALESCE($2, approver_emp_no), updated_at = NOW()
         WHERE id = $3",
    )
    .bind(next_str)
    .bind(&approver)
    .bind(permit_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to update work_permit status");
        ProblemDetail::internal()
    })?;

    if req.next_status == PermitStatus::Approved {
        let plant_code: String = row.get("plant_code");
        let permit_type: String = row.get("permit_type");
        let evt = CloudEvent::new(
            EVT_WORK_PERMIT_APPROVED,
            json!({
                "permitId": permit_id,
                "companyCode": company,
                "plantCode": plant_code,
                "permitType": permit_type,
                "approverEmpNo": user.sub
            }),
        );
        let payload = serde_json::to_value(&evt).map_err(|_| ProblemDetail::internal())?;
        sqlx::query(
            "INSERT INTO ehs.outbox_events (id, event_type, aggregate_type, aggregate_id, payload, status)
             VALUES ($1, $2, 'WORK_PERMIT', $3, $4, 'PENDING')",
        )
        .bind(Uuid::new_v4())
        .bind(EVT_WORK_PERMIT_APPROVED)
        .bind(permit_id.to_string())
        .bind(payload)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to insert ptw outbox event");
            ProblemDetail::internal()
        })?;
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "failed to commit ptw tx");
        ProblemDetail::internal()
    })?;

    Ok(Json(ApiResponse::ok(json!({
        "permitId": permit_id,
        "status": next_str
    }))))
}

pub async fn list_chemicals(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<ChemicalRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, item_code, chemical_name, cas_no, ghs_codes,
                sds_version, rohs_compliant, reach_svhc, storage_location, qr_token
         FROM ehs.chemical_profiles
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY updated_at DESC LIMIT 100",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list chemical_profiles");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| ChemicalRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            item_code: r.get("item_code"),
            chemical_name: r.get("chemical_name"),
            cas_no: r.get("cas_no"),
            ghs_codes: r.get("ghs_codes"),
            sds_version: r.get("sds_version"),
            rohs_compliant: r.get("rohs_compliant"),
            reach_svhc: r.get("reach_svhc"),
            storage_location: r.get("storage_location"),
            qr_token: r.get("qr_token"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn create_chemical(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateChemicalReq>,
) -> Result<(StatusCode, Json<ApiResponse<ChemicalRow>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, ENV_WRITE_ROLES).await?;
    if req.item_code.trim().is_empty() || req.cas_no.trim().is_empty() {
        return Err(ProblemDetail::bad_request(
            "itemCode and casNo are required.",
        ));
    }

    let id = Uuid::new_v4();
    let qr_token = Uuid::new_v4().simple().to_string();
    let company = user.company_code_or_default().to_string();
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "failed to begin chemical tx");
        ProblemDetail::internal()
    })?;

    sqlx::query(
        "INSERT INTO ehs.chemical_profiles
            (id, company_code, plant_code, item_code, mdm_item_id, chemical_name, cas_no,
             ghs_codes, sds_version, rohs_compliant, reach_svhc, storage_location, qr_token)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(id)
    .bind(&company)
    .bind(&req.plant_code)
    .bind(req.item_code.trim())
    .bind(req.mdm_item_id)
    .bind(req.chemical_name.trim())
    .bind(req.cas_no.trim())
    .bind(&req.ghs_codes)
    .bind(req.sds_version.trim())
    .bind(req.rohs_compliant)
    .bind(req.reach_svhc)
    .bind(&req.storage_location)
    .bind(&qr_token)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert chemical_profile");
        ProblemDetail::internal()
    })?;

    if !req.rohs_compliant || req.reach_svhc {
        let evt = CloudEvent::new(
            EVT_CHEMICAL_REGULATED,
            json!({
                "chemicalId": id,
                "companyCode": company,
                "plantCode": req.plant_code,
                "itemCode": req.item_code,
                "casNo": req.cas_no,
                "rohsCompliant": req.rohs_compliant,
                "reachSvhc": req.reach_svhc
            }),
        );
        let payload = serde_json::to_value(&evt).map_err(|_| ProblemDetail::internal())?;
        sqlx::query(
            "INSERT INTO ehs.outbox_events (id, event_type, aggregate_type, aggregate_id, payload, status)
             VALUES ($1, $2, 'CHEMICAL', $3, $4, 'PENDING')",
        )
        .bind(Uuid::new_v4())
        .bind(EVT_CHEMICAL_REGULATED)
        .bind(id.to_string())
        .bind(payload)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to insert chemical outbox event");
            ProblemDetail::internal()
        })?;
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "failed to commit chemical tx");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(ChemicalRow {
            id,
            company_code: company,
            plant_code: req.plant_code,
            item_code: req.item_code,
            chemical_name: req.chemical_name,
            cas_no: req.cas_no,
            ghs_codes: req.ghs_codes,
            sds_version: req.sds_version,
            rohs_compliant: req.rohs_compliant,
            reach_svhc: req.reach_svhc,
            storage_location: req.storage_location,
            qr_token: Some(qr_token),
        })),
    ))
}

pub async fn list_chemical_usage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(chemical_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<ChemicalUsageRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, chemical_id, company_code, plant_code, tx_type, quantity, unit,
                handler_emp_no, work_note, logged_at
         FROM ehs.chemical_usage_logs
         WHERE company_code = $1 AND chemical_id = $2
         ORDER BY logged_at DESC LIMIT 100",
    )
    .bind(company)
    .bind(chemical_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list chemical_usage_logs");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| ChemicalUsageRow {
            id: r.get("id"),
            chemical_id: r.get("chemical_id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            tx_type: r.get("tx_type"),
            quantity: r.get("quantity"),
            unit: r.get("unit"),
            handler_emp_no: r.get("handler_emp_no"),
            work_note: r.get("work_note"),
            logged_at: r.get("logged_at"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn create_chemical_usage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(chemical_id): Path<Uuid>,
    Json(req): Json<CreateChemicalUsageReq>,
) -> Result<(StatusCode, Json<ApiResponse<ChemicalUsageRow>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, FIELD_ROLES).await?;
    if !matches!(req.tx_type.as_str(), "IN" | "USE" | "DISPOSE") || req.quantity <= 0.0 {
        return Err(ProblemDetail::bad_request(
            "txType must be IN, USE, or DISPOSE and quantity must be positive.",
        ));
    }

    let company = user.company_code_or_default().to_string();
    let plant_code: Option<String> = sqlx::query_scalar(
        "SELECT plant_code FROM ehs.chemical_profiles WHERE id = $1 AND company_code = $2",
    )
    .bind(chemical_id)
    .bind(&company)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to find chemical for usage log");
        ProblemDetail::internal()
    })?;

    let Some(plant_code) = plant_code else {
        return Err(ProblemDetail::bad_request("Referenced chemical not found."));
    };

    let id = Uuid::new_v4();
    let logged_at: DateTime<Utc> = sqlx::query_scalar(
        "INSERT INTO ehs.chemical_usage_logs
            (id, chemical_id, company_code, plant_code, tx_type, quantity, unit, handler_emp_no, work_note)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING logged_at",
    )
    .bind(id)
    .bind(chemical_id)
    .bind(&company)
    .bind(&plant_code)
    .bind(&req.tx_type)
    .bind(req.quantity)
    .bind(req.unit.trim())
    .bind(&user.sub)
    .bind(&req.work_note)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert chemical_usage_log");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(ChemicalUsageRow {
            id,
            chemical_id,
            company_code: company,
            plant_code,
            tx_type: req.tx_type,
            quantity: req.quantity,
            unit: req.unit,
            handler_emp_no: user.sub,
            work_note: req.work_note,
            logged_at,
        })),
    ))
}

pub async fn list_waste_manifests(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<WasteManifestRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, waste_code, waste_name, quantity_kg,
                vendor_partner_code, allbaro_slip_no, disposed_at, status
         FROM ehs.waste_manifests
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY disposed_at DESC LIMIT 100",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list waste_manifests");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| WasteManifestRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            waste_code: r.get("waste_code"),
            waste_name: r.get("waste_name"),
            quantity_kg: r.get("quantity_kg"),
            vendor_partner_code: r.get("vendor_partner_code"),
            allbaro_slip_no: r.get("allbaro_slip_no"),
            disposed_at: r.get("disposed_at"),
            status: r.get("status"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn create_waste_manifest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateWasteManifestReq>,
) -> Result<(StatusCode, Json<Value>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, ENV_WRITE_ROLES).await?;
    let idem_key = extract_idempotency_key(&headers)?;
    if let Some(key) = idem_key.as_deref() {
        if let Some((status, cached)) = lookup_idempotent_response(&state.db, key).await? {
            return Ok((status, Json(cached)));
        }
    }
    if req.quantity_kg <= 0.0 || req.waste_code.trim().is_empty() {
        return Err(ProblemDetail::bad_request(
            "wasteCode is required and quantityKg must be positive.",
        ));
    }

    let id = Uuid::new_v4();
    let company = user.company_code_or_default().to_string();
    sqlx::query(
        "INSERT INTO ehs.waste_manifests
            (id, company_code, plant_code, waste_code, waste_name, quantity_kg,
             vendor_partner_code, allbaro_slip_no, disposed_at, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'ISSUED')",
    )
    .bind(id)
    .bind(&company)
    .bind(&req.plant_code)
    .bind(req.waste_code.trim())
    .bind(req.waste_name.trim())
    .bind(req.quantity_kg)
    .bind(req.vendor_partner_code.trim())
    .bind(&req.allbaro_slip_no)
    .bind(req.disposed_at)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert waste_manifest");
        ProblemDetail::internal()
    })?;

    let resp_body = serde_json::to_value(ApiResponse::ok(WasteManifestRow {
        id,
        company_code: company,
        plant_code: req.plant_code,
        waste_code: req.waste_code,
        waste_name: req.waste_name,
        quantity_kg: req.quantity_kg,
        vendor_partner_code: req.vendor_partner_code,
        allbaro_slip_no: req.allbaro_slip_no,
        disposed_at: req.disposed_at,
        status: "ISSUED".to_string(),
    }))
    .map_err(|_| ProblemDetail::internal())?;

    if let Some(key) = idem_key.as_deref() {
        store_idempotent_response(
            &state.db,
            key,
            "POST",
            "/api/v1/ehs/waste-manifests",
            StatusCode::CREATED,
            &resp_body,
        )
        .await?;
    }

    Ok((StatusCode::CREATED, Json(resp_body)))
}
