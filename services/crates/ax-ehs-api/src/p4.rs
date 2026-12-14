// AX-EHS Phase 4A 온실가스(Scope 1·2)·배출 실적 및 EIS 연계용 EHS·ESG KPI 집계 API 핸들러다.

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use ehs_core::{
    events::{CloudEvent, EVT_KPI_AGGREGATED},
    problem::ProblemDetail,
    ApiResponse,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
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
const ENV_WRITE_ROLES: &[&str] = &["ehs:admin", "ehs:site_manager", "ehs:env_officer"];
const ADMIN_ROLES: &[&str] = &["ehs:admin"];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmissionRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub category: String,
    pub metric_name: String,
    pub measured_value: f64,
    pub unit: String,
    pub recorded_month: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateEmissionReq {
    pub plant_code: String,
    pub category: String,
    pub metric_name: String,
    pub measured_value: f64,
    pub unit: String,
    pub recorded_month: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EhsKpiSummary {
    pub company_code: String,
    pub plant_code: Option<String>,
    pub total_sites: i64,
    pub total_risk_assessments: i64,
    pub total_incidents: i64,
    pub serious_incidents: i64,
    pub open_safety_alerts: i64,
    pub active_work_permits: i64,
    pub regulated_chemicals: i64,
    pub total_waste_kg: f64,
    pub ghg_scope1_total: f64,
    pub ghg_scope2_total: f64,
}

pub async fn list_emissions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<Vec<EmissionRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, category, metric_name, measured_value, unit, recorded_month
         FROM ehs.emission_records
         WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)
         ORDER BY recorded_month DESC, created_at DESC LIMIT 200",
    )
    .bind(company)
    .bind(filter.plant_code.as_deref())
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list emission_records");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| EmissionRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            category: r.get("category"),
            metric_name: r.get("metric_name"),
            measured_value: r.get("measured_value"),
            unit: r.get("unit"),
            recorded_month: r.get("recorded_month"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn create_emission(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateEmissionReq>,
) -> Result<(StatusCode, Json<ApiResponse<EmissionRow>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, ENV_WRITE_ROLES).await?;
    if !matches!(
        req.category.as_str(),
        "AIR" | "WATER" | "GHG_SCOPE1" | "GHG_SCOPE2"
    ) {
        return Err(ProblemDetail::bad_request(
            "category must be AIR, WATER, GHG_SCOPE1, or GHG_SCOPE2.",
        ));
    }
    if req.measured_value < 0.0 || req.recorded_month.len() != 7 {
        return Err(ProblemDetail::bad_request(
            "measuredValue must be non-negative and recordedMonth must be YYYY-MM.",
        ));
    }

    let id = Uuid::new_v4();
    let company = user.company_code_or_default().to_string();
    sqlx::query(
        "INSERT INTO ehs.emission_records
            (id, company_code, plant_code, category, metric_name, measured_value, unit, recorded_month)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(&company)
    .bind(&req.plant_code)
    .bind(&req.category)
    .bind(req.metric_name.trim())
    .bind(req.measured_value)
    .bind(req.unit.trim())
    .bind(&req.recorded_month)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert emission_record");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(EmissionRow {
            id,
            company_code: company,
            plant_code: req.plant_code,
            category: req.category,
            metric_name: req.metric_name,
            measured_value: req.measured_value,
            unit: req.unit,
            recorded_month: req.recorded_month,
        })),
    ))
}

async fn compute_kpi(
    db: &PgPool,
    company: &str,
    plant: Option<&str>,
) -> Result<EhsKpiSummary, ProblemDetail> {
    let row = sqlx::query(
        "SELECT
            (SELECT COUNT(*) FROM ehs.site_profiles WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)) AS total_sites,
            (SELECT COUNT(*) FROM ehs.risk_assessments WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)) AS total_risks,
            (SELECT COUNT(*) FROM ehs.incidents WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)) AS total_incidents,
            (SELECT COUNT(*) FROM ehs.incidents WHERE company_code = $1 AND is_serious = TRUE AND ($2::text IS NULL OR plant_code = $2)) AS serious_incidents,
            (SELECT COUNT(*) FROM ehs.safety_alerts WHERE company_code = $1 AND status IN ('OPEN','ACK') AND ($2::text IS NULL OR plant_code = $2)) AS open_alerts,
            (SELECT COUNT(*) FROM ehs.work_permits WHERE company_code = $1 AND status = 'APPROVED' AND ($2::text IS NULL OR plant_code = $2)) AS active_ptws,
            (SELECT COUNT(*) FROM ehs.chemical_profiles WHERE company_code = $1 AND (rohs_compliant = FALSE OR reach_svhc = TRUE) AND ($2::text IS NULL OR plant_code = $2)) AS regulated_chems,
            (SELECT COALESCE(SUM(quantity_kg), 0)::double precision FROM ehs.waste_manifests WHERE company_code = $1 AND ($2::text IS NULL OR plant_code = $2)) AS total_waste_kg,
            (SELECT COALESCE(SUM(measured_value), 0)::double precision FROM ehs.emission_records WHERE company_code = $1 AND category = 'GHG_SCOPE1' AND ($2::text IS NULL OR plant_code = $2)) AS ghg_scope1,
            (SELECT COALESCE(SUM(measured_value), 0)::double precision FROM ehs.emission_records WHERE company_code = $1 AND category = 'GHG_SCOPE2' AND ($2::text IS NULL OR plant_code = $2)) AS ghg_scope2",
    )
    .bind(company)
    .bind(plant)
    .fetch_one(db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to compute EHS KPI summary");
        ProblemDetail::internal()
    })?;

    Ok(EhsKpiSummary {
        company_code: company.to_string(),
        plant_code: plant.map(String::from),
        total_sites: row.get("total_sites"),
        total_risk_assessments: row.get("total_risks"),
        total_incidents: row.get("total_incidents"),
        serious_incidents: row.get("serious_incidents"),
        open_safety_alerts: row.get("open_alerts"),
        active_work_permits: row.get("active_ptws"),
        regulated_chemicals: row.get("regulated_chems"),
        total_waste_kg: row.get("total_waste_kg"),
        ghg_scope1_total: row.get("ghg_scope1"),
        ghg_scope2_total: row.get("ghg_scope2"),
    })
}

pub async fn get_kpi_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<Json<ApiResponse<EhsKpiSummary>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let summary = compute_kpi(
        &state.db,
        user.company_code_or_default(),
        filter.plant_code.as_deref(),
    )
    .await?;
    Ok(Json(ApiResponse::ok(summary)))
}

pub async fn publish_kpi_event(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<PlantFilter>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, ADMIN_ROLES).await?;
    let summary = compute_kpi(
        &state.db,
        user.company_code_or_default(),
        filter.plant_code.as_deref(),
    )
    .await?;

    let evt = CloudEvent::new(EVT_KPI_AGGREGATED, &summary);
    let payload = serde_json::to_value(&evt).map_err(|_| ProblemDetail::internal())?;
    let outbox_id = Uuid::new_v4();
    let agg_id = summary
        .plant_code
        .clone()
        .unwrap_or_else(|| summary.company_code.clone());

    sqlx::query(
        "INSERT INTO ehs.outbox_events (id, event_type, aggregate_type, aggregate_id, payload, status)
         VALUES ($1, $2, 'EHS_KPI', $3, $4, 'PENDING')",
    )
    .bind(outbox_id)
    .bind(EVT_KPI_AGGREGATED)
    .bind(&agg_id)
    .bind(payload)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert kpi outbox event");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(json!({
            "outboxId": outbox_id,
            "eventType": EVT_KPI_AGGREGATED,
            "summary": summary
        }))),
    ))
}
