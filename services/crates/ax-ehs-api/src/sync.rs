// STD-ARC-13 소비자 4대 불변식(시크릿, 멱등, 이중 키 Upsert, NOOP_STALE) 기반 마스터 이벤트 수신 핸들러다.

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use ehs_core::{events::CloudEvent, problem::ProblemDetail, ApiResponse};
use ehs_master_sync::{
    evaluate_sync_guard, verify_internal_secret, EmployeeSyncPayload, ItemSyncPayload,
    PartnerSyncPayload, PlantSyncPayload, SyncDecision,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MdmSnapshotEnvelope {
    data: MdmSnapshotData,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct MdmSnapshotData {
    #[serde(default)]
    plants: Vec<PlantSyncPayload>,
    #[serde(default)]
    items: Vec<ItemSyncPayload>,
    #[serde(default)]
    partners: Vec<PartnerSyncPayload>,
}

fn ensure_internal_secret(state: &AppState, headers: &HeaderMap) -> Result<(), ProblemDetail> {
    let provided = headers
        .get("X-Internal-Event-Secret")
        .and_then(|v| v.to_str().ok());
    if !verify_internal_secret(&state.internal_event_secret, provided) {
        return Err(ProblemDetail::unauthorized("Invalid internal event secret."));
    }
    Ok(())
}

async fn is_event_processed(
    tx: &mut Transaction<'_, Postgres>,
    event_id: &str,
) -> Result<bool, ProblemDetail> {
    let exists: Option<String> = sqlx::query_scalar(
        "SELECT event_id FROM ehs.processed_events WHERE event_id = $1",
    )
    .bind(event_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to check processed_events");
        ProblemDetail::internal()
    })?;
    Ok(exists.is_some())
}

async fn mark_event_processed(
    tx: &mut Transaction<'_, Postgres>,
    event_id: &str,
    event_type: &str,
) -> Result<(), ProblemDetail> {
    sqlx::query(
        "INSERT INTO ehs.processed_events (event_id, event_type) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(event_id)
    .bind(event_type)
    .execute(&mut **tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert processed_events");
        ProblemDetail::internal()
    })?;
    Ok(())
}

pub async fn handle_mdm_org_updated(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(event): Json<CloudEvent<PlantSyncPayload>>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    ensure_internal_secret(&state, &headers)?;
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "failed to begin tx");
        ProblemDetail::internal()
    })?;

    let processed = is_event_processed(&mut tx, &event.id).await?;
    let Some(plant_code) = event
        .data
        .plant_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        if !processed {
            mark_event_processed(&mut tx, &event.id, &event.event_type).await?;
        }
        tx.commit().await.map_err(|e| {
            tracing::error!(error = %e, "failed to commit company org sync tx");
            ProblemDetail::internal()
        })?;
        return Ok((
            StatusCode::OK,
            Json(ApiResponse::ok(json!({
                "eventId": event.id,
                "entity": event.data.entity.as_deref().unwrap_or("COMPANY"),
                "decision": "NOOP_COMPANY_ENTITY"
            }))),
        ));
    };

    let plant_id = event.data.mdm_plant_id.unwrap_or_else(|| {
        Uuid::new_v5(
            &Uuid::NAMESPACE_DNS,
            format!("ax-mdm-plant-{}-{}", event.data.company_code, plant_code).as_bytes(),
        )
    });

    let current_ver: Option<i64> = sqlx::query_scalar(
        "SELECT source_version FROM ehs.plant_projections WHERE company_code = $1 AND plant_code = $2",
    )
    .bind(&event.data.company_code)
    .bind(plant_code)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to query plant_projections");
        ProblemDetail::internal()
    })?;

    let decision = evaluate_sync_guard(processed, current_ver, event.data.version);
    if decision == SyncDecision::Apply {
        sqlx::query(
            "INSERT INTO ehs.plant_projections (mdm_plant_id, company_code, plant_code, plant_name, status, source_version, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, NOW())
             ON CONFLICT (company_code, plant_code) DO UPDATE SET
               mdm_plant_id = EXCLUDED.mdm_plant_id,
               plant_name = EXCLUDED.plant_name,
               status = EXCLUDED.status,
               source_version = EXCLUDED.source_version,
               updated_at = NOW()",
        )
        .bind(plant_id)
        .bind(&event.data.company_code)
        .bind(plant_code)
        .bind(&event.data.plant_name)
        .bind(&event.data.status)
        .bind(event.data.version)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to upsert plant_projections");
            ProblemDetail::internal()
        })?;
        mark_event_processed(&mut tx, &event.id, &event.event_type).await?;
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "failed to commit plant sync tx");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::OK,
        Json(ApiResponse::ok(json!({
            "eventId": event.id,
            "plantCode": plant_code,
            "decision": decision
        }))),
    ))
}

pub async fn handle_mdm_item_upserted(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(event): Json<CloudEvent<ItemSyncPayload>>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    ensure_internal_secret(&state, &headers)?;
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "failed to begin tx");
        ProblemDetail::internal()
    })?;

    let processed = is_event_processed(&mut tx, &event.id).await?;
    let current_ver: Option<i64> = sqlx::query_scalar(
        "SELECT source_version FROM ehs.item_projections WHERE mdm_item_id = $1",
    )
    .bind(event.data.mdm_item_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to query item_projections");
        ProblemDetail::internal()
    })?;

    let decision = evaluate_sync_guard(processed, current_ver, event.data.version);
    if decision == SyncDecision::Apply {
        sqlx::query(
            "INSERT INTO ehs.item_projections (mdm_item_id, company_code, item_code, item_name, item_type, status, source_version, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
             ON CONFLICT (mdm_item_id) DO UPDATE SET
               company_code = EXCLUDED.company_code,
               item_code = EXCLUDED.item_code,
               item_name = EXCLUDED.item_name,
               item_type = EXCLUDED.item_type,
               status = EXCLUDED.status,
               source_version = EXCLUDED.source_version,
               updated_at = NOW()",
        )
        .bind(event.data.mdm_item_id)
        .bind(&event.data.company_code)
        .bind(&event.data.item_code)
        .bind(&event.data.item_name)
        .bind(&event.data.item_type)
        .bind(&event.data.status)
        .bind(event.data.version)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to upsert item_projections");
            ProblemDetail::internal()
        })?;
        mark_event_processed(&mut tx, &event.id, &event.event_type).await?;
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "failed to commit item sync tx");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::OK,
        Json(ApiResponse::ok(json!({
            "eventId": event.id,
            "itemCode": event.data.item_code,
            "decision": decision
        }))),
    ))
}

pub async fn handle_mdm_partner_upserted(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(event): Json<CloudEvent<PartnerSyncPayload>>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    ensure_internal_secret(&state, &headers)?;
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "failed to begin tx");
        ProblemDetail::internal()
    })?;

    let processed = is_event_processed(&mut tx, &event.id).await?;
    let current_ver: Option<i64> = sqlx::query_scalar(
        "SELECT source_version FROM ehs.partner_projections WHERE mdm_partner_id = $1",
    )
    .bind(event.data.mdm_partner_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to query partner_projections");
        ProblemDetail::internal()
    })?;

    let decision = evaluate_sync_guard(processed, current_ver, event.data.version);
    let partner_role = event.data.resolved_role();
    if decision == SyncDecision::Apply {
        sqlx::query(
            "INSERT INTO ehs.partner_projections (mdm_partner_id, company_code, partner_code, partner_name, partner_role, status, source_version, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
             ON CONFLICT (mdm_partner_id) DO UPDATE SET
               company_code = EXCLUDED.company_code,
               partner_code = EXCLUDED.partner_code,
               partner_name = EXCLUDED.partner_name,
               partner_role = EXCLUDED.partner_role,
               status = EXCLUDED.status,
               source_version = EXCLUDED.source_version,
               updated_at = NOW()",
        )
        .bind(event.data.mdm_partner_id)
        .bind(&event.data.company_code)
        .bind(&event.data.partner_code)
        .bind(&event.data.partner_name)
        .bind(&partner_role)
        .bind(&event.data.status)
        .bind(event.data.version)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to upsert partner_projections");
            ProblemDetail::internal()
        })?;
        mark_event_processed(&mut tx, &event.id, &event.event_type).await?;
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "failed to commit partner sync tx");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::OK,
        Json(ApiResponse::ok(json!({
            "eventId": event.id,
            "partnerCode": event.data.partner_code,
            "decision": decision
        }))),
    ))
}

pub async fn handle_hrp_employee_synced(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(event): Json<CloudEvent<EmployeeSyncPayload>>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    ensure_internal_secret(&state, &headers)?;
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "failed to begin tx");
        ProblemDetail::internal()
    })?;

    let processed = is_event_processed(&mut tx, &event.id).await?;
    let current_ver: Option<i64> = sqlx::query_scalar(
        "SELECT source_version FROM ehs.employee_projections WHERE emp_no = $1",
    )
    .bind(&event.data.emp_no)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to query employee_projections");
        ProblemDetail::internal()
    })?;

    let decision = evaluate_sync_guard(processed, current_ver, event.data.version);
    if decision == SyncDecision::Apply {
        sqlx::query(
            "INSERT INTO ehs.employee_projections (emp_no, company_code, plant_code, dept_code, keycloak_user_id, full_name, status, source_version, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
             ON CONFLICT (emp_no) DO UPDATE SET
               company_code = EXCLUDED.company_code,
               plant_code = EXCLUDED.plant_code,
               dept_code = EXCLUDED.dept_code,
               keycloak_user_id = EXCLUDED.keycloak_user_id,
               full_name = EXCLUDED.full_name,
               status = EXCLUDED.status,
               source_version = EXCLUDED.source_version,
               updated_at = NOW()",
        )
        .bind(&event.data.emp_no)
        .bind(&event.data.company_code)
        .bind(&event.data.plant_code)
        .bind(&event.data.dept_code)
        .bind(&event.data.keycloak_user_id)
        .bind(&event.data.full_name)
        .bind(&event.data.status)
        .bind(event.data.version)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to upsert employee_projections");
            ProblemDetail::internal()
        })?;
        mark_event_processed(&mut tx, &event.id, &event.event_type).await?;
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "failed to commit employee sync tx");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::OK,
        Json(ApiResponse::ok(json!({
            "eventId": event.id,
            "empNo": event.data.emp_no,
            "decision": decision
        }))),
    ))
}

/// STD-ARC-13 Pull 부트스트랩: MDM snapshot API에서 사업장·품목·거래처를 일괄 동기화한다.
pub async fn handle_mdm_snapshot_bootstrap(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    ensure_internal_secret(&state, &headers)?;
    let url = format!(
        "{}/api/v1/mdm/snapshot?companyCode=AX",
        state.mdm_base_url.trim_end_matches('/')
    );
    let mut req = state.http.get(&url);
    if let Some(auth) = headers.get(axum::http::header::AUTHORIZATION) {
        req = req.header(axum::http::header::AUTHORIZATION, auth);
    }
    let resp = req
        .header("X-Internal-Event-Secret", &state.internal_event_secret)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, %url, "failed to reach MDM snapshot endpoint");
            ProblemDetail::internal()
        })?;
    if !resp.status().is_success() {
        return Err(ProblemDetail::bad_request(format!(
            "MDM snapshot returned HTTP {}.",
            resp.status().as_u16()
        )));
    }
    let snap: MdmSnapshotEnvelope = resp.json().await.map_err(|e| {
        tracing::error!(error = %e, "failed to decode MDM snapshot payload");
        ProblemDetail::internal()
    })?;

    let mut tx = state.db.begin().await.map_err(|_| ProblemDetail::internal())?;
    let mut plants_synced = 0usize;
    for p in &snap.data.plants {
        let Some(plant_code) = p.plant_code.as_deref() else {
            continue;
        };
        let plant_id = p.mdm_plant_id.unwrap_or_else(Uuid::new_v4);
        sqlx::query(
            "INSERT INTO ehs.plant_projections (mdm_plant_id, company_code, plant_code, plant_name, status, source_version, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, NOW())
             ON CONFLICT (company_code, plant_code) DO UPDATE SET
               plant_name = EXCLUDED.plant_name, status = EXCLUDED.status,
               source_version = GREATEST(ehs.plant_projections.source_version, EXCLUDED.source_version),
               updated_at = NOW()",
        )
        .bind(plant_id)
        .bind(&p.company_code)
        .bind(plant_code)
        .bind(&p.plant_name)
        .bind(&p.status)
        .bind(p.version)
        .execute(&mut *tx)
        .await
        .map_err(|_| ProblemDetail::internal())?;
        plants_synced += 1;
    }
    for it in &snap.data.items {
        sqlx::query(
            "INSERT INTO ehs.item_projections (mdm_item_id, company_code, item_code, item_name, item_type, status, source_version, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
             ON CONFLICT (mdm_item_id) DO UPDATE SET
               item_name = EXCLUDED.item_name, item_type = EXCLUDED.item_type, status = EXCLUDED.status,
               source_version = GREATEST(ehs.item_projections.source_version, EXCLUDED.source_version),
               updated_at = NOW()",
        )
        .bind(it.mdm_item_id)
        .bind(&it.company_code)
        .bind(&it.item_code)
        .bind(&it.item_name)
        .bind(&it.item_type)
        .bind(&it.status)
        .bind(it.version)
        .execute(&mut *tx)
        .await
        .map_err(|_| ProblemDetail::internal())?;
    }
    for pt in &snap.data.partners {
        sqlx::query(
            "INSERT INTO ehs.partner_projections (mdm_partner_id, company_code, partner_code, partner_name, partner_role, status, source_version, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
             ON CONFLICT (mdm_partner_id) DO UPDATE SET
               partner_name = EXCLUDED.partner_name, partner_role = EXCLUDED.partner_role, status = EXCLUDED.status,
               source_version = GREATEST(ehs.partner_projections.source_version, EXCLUDED.source_version),
               updated_at = NOW()",
        )
        .bind(pt.mdm_partner_id)
        .bind(&pt.company_code)
        .bind(&pt.partner_code)
        .bind(&pt.partner_name)
        .bind(pt.resolved_role())
        .bind(&pt.status)
        .bind(pt.version)
        .execute(&mut *tx)
        .await
        .map_err(|_| ProblemDetail::internal())?;
    }
    tx.commit().await.map_err(|_| ProblemDetail::internal())?;

    Ok((
        StatusCode::OK,
        Json(ApiResponse::ok(json!({
            "plantsSynced": plants_synced,
            "itemsSynced": snap.data.items.len(),
            "partnersSynced": snap.data.partners.len()
        }))),
    ))
}
