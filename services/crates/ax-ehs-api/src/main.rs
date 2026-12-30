// AX-EHS 웹 CRUD·결재·마스터 이벤트 수신 REST API 서버(:4150)를 구동한다.

mod amp;
mod attachments;
mod benchmark;
mod compliance;
mod idempotency;
mod outbox;
mod p2;
mod p3;
mod p4;
mod phase2;
mod safety;
mod sync;

use std::net::SocketAddr;

use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use ehs_core::{auth::JwtVerifier, problem::ProblemDetail, ApiResponse};
use serde_json::{json, Value};
use sqlx::{postgres::PgPoolOptions, PgPool};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt: JwtVerifier,
    pub internal_event_secret: String,
    pub mdm_base_url: String,
    pub amp_base_url: String,
    pub attachments_dir: String,
    pub http: reqwest::Client,
    pub outbox: outbox::OutboxRelayConfig,
    pub compliance: compliance::ComplianceConfig,
    pub rate_limiter: phase2::RateLimiter,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .json()
        .init();

    let database_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set (STD-ARC-12 PostgreSQL required)");
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4150);
    let issuer = std::env::var("KEYCLOAK_ISSUER")
        .unwrap_or_else(|_| "http://localhost:8081/realms/ax-enterprise".to_string());
    let audience = std::env::var("OIDC_AUDIENCE").ok().filter(|s| !s.is_empty());
    let internal_event_secret = std::env::var("INTERNAL_EVENT_SECRET")
        .unwrap_or_else(|_| "ax-internal-dev-secret".to_string());
    let mdm_base_url =
        std::env::var("MDM_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:4010".to_string());
    let amp_base_url =
        std::env::var("AMP_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:4120".to_string());
    let attachments_dir = std::env::var("ATTACHMENTS_DIR")
        .unwrap_or_else(|_| "/tmp/ax-ehs-attachments".to_string());
    let archive_url = std::env::var("ARCHIVE_URL").ok().filter(|s| !s.is_empty());
    let relay_map = outbox::parse_relay_map(std::env::var("EHS_RELAY_MAP").ok().as_deref());
    let poll_secs: u64 = std::env::var("OUTBOX_POLL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await
        .expect("failed to connect to PostgreSQL");

    let outbox_cfg = outbox::OutboxRelayConfig {
        archive_url,
        relay_map,
        internal_event_secret: internal_event_secret.clone(),
    };
    let compliance_cfg = compliance::ComplianceConfig::from_env();
    let http = reqwest::Client::new();
    outbox::spawn_outbox_worker(db.clone(), outbox_cfg.clone(), poll_secs);
    compliance::spawn_compliance_worker(db.clone(), http.clone(), compliance_cfg.clone());

    let state = AppState {
        db,
        jwt: JwtVerifier::new(issuer, audience),
        internal_event_secret,
        mdm_base_url,
        amp_base_url,
        attachments_dir,
        http,
        outbox: outbox_cfg,
        compliance: compliance_cfg,
        rate_limiter: phase2::RateLimiter::default(),
    };

    let app = build_router(state);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    tracing::info!(%addr, "AX-EHS API server listening");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind AX-EHS API address");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .expect("AX-EHS API server error");
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/api/v1/health/ready", get(health_ready))
        .route("/api/v1/ehs/sites", get(safety::list_sites))
        .route(
            "/api/v1/ehs/risk-assessments",
            get(safety::list_risk_assessments).post(safety::create_risk_assessment),
        )
        .route(
            "/api/v1/ehs/risk-assessments/:id/review",
            post(safety::review_risk_assessment),
        )
        .route(
            "/api/v1/ehs/tbm",
            get(safety::list_tbm).post(safety::create_tbm),
        )
        .route(
            "/api/v1/ehs/incidents",
            get(safety::list_incidents).post(safety::create_incident),
        )
        .route(
            "/api/v1/ehs/incidents/:id/capas",
            get(safety::list_capas).post(safety::create_capa),
        )
        .route("/api/v1/ehs/capas/:id/complete", post(safety::complete_capa))
        .route("/api/v1/ehs/form-templates", get(p2::list_form_templates))
        .route(
            "/api/v1/ehs/form-submissions",
            get(p2::list_form_submissions).post(p2::submit_form),
        )
        .route(
            "/api/v1/ehs/form-submissions/:id/review",
            post(p2::review_form_submission),
        )
        .route(
            "/api/v1/ehs/work-permits",
            get(p2::list_work_permits).post(p2::create_work_permit),
        )
        .route(
            "/api/v1/ehs/work-permits/:id/transition",
            post(p2::transition_work_permit),
        )
        .route(
            "/api/v1/ehs/chemicals",
            get(p2::list_chemicals).post(p2::create_chemical),
        )
        .route(
            "/api/v1/ehs/chemicals/:id/usage",
            get(p2::list_chemical_usage).post(p2::create_chemical_usage),
        )
        .route(
            "/api/v1/ehs/waste-manifests",
            get(p2::list_waste_manifests).post(p2::create_waste_manifest),
        )
        .route("/api/v1/ehs/alerts", get(p3::list_alerts))
        .route("/api/v1/ehs/alerts/feed", get(p3::list_alert_feed))
        .route("/api/v1/ehs/approvals/delegate", get(amp::get_approver_delegate))
        .route("/api/v1/ehs/alerts/:id/ack", post(p3::ack_alert))
        .route("/api/v1/ehs/alerts/:id/resolve", post(p3::resolve_alert))
        .route(
            "/api/v1/ehs/inspections",
            get(p3::list_inspections).post(p3::create_inspection),
        )
        .route(
            "/api/v1/internal/events/ai-vision-alert",
            post(p3::handle_ai_vision_alert),
        )
        .route(
            "/api/v1/ehs/emissions",
            get(p4::list_emissions).post(p4::create_emission),
        )
        .route("/api/v1/ehs/analytics/kpi", get(p4::get_kpi_summary))
        .route(
            "/api/v1/ehs/analytics/kpi/publish",
            post(p4::publish_kpi_event),
        )
        .route(
            "/api/v1/ehs/attachments",
            get(attachments::list_attachments).post(attachments::upload_attachment),
        )
        .route(
            "/api/v1/ehs/attachments/:id/download",
            get(attachments::download_attachment),
        )
        .route(
            "/api/v1/ehs/compliance/dashboard",
            get(compliance::get_dashboard),
        )
        .route(
            "/api/v1/ehs/compliance/laws",
            get(compliance::list_laws),
        )
        .route(
            "/api/v1/ehs/compliance/laws/search",
            post(compliance::search_law_candidates),
        )
        .route(
            "/api/v1/ehs/compliance/laws/confirm",
            post(compliance::confirm_law),
        )
        .route(
            "/api/v1/ehs/compliance/laws/updates",
            get(compliance::list_law_updates),
        )
        .route(
            "/api/v1/ehs/compliance/iso-docs",
            get(compliance::list_iso_docs).post(compliance::upsert_iso_doc),
        )
        .route(
            "/api/v1/ehs/compliance/iso-docs/:id/complete",
            post(compliance::complete_iso_doc),
        )
        .route(
            "/api/v1/ehs/compliance/iso-docs/:id/ack-law",
            post(compliance::ack_iso_doc_law),
        )
        .route(
            "/api/v1/ehs/compliance/sync-laws",
            post(compliance::handle_sync_laws),
        )
        .route(
            "/api/v1/ehs/compliance/daily-check",
            post(compliance::handle_daily_check),
        )
        .route(
            "/api/v1/ehs/risk-workflow/criteria",
            get(phase2::get_risk_criteria),
        )
        .route(
            "/api/v1/ehs/risk-workflow/:id/items",
            post(phase2::update_risk_items),
        )
        .route(
            "/api/v1/ehs/risk-workflow/:id/ai-draft",
            post(phase2::generate_risk_ai_draft),
        )
        .route(
            "/api/v1/ehs/risk-workflow/:id/transition",
            post(phase2::transition_risk_workflow),
        )
        .route(
            "/api/v1/public/msds/:qr_token",
            get(phase2::get_public_msds),
        )
        .route(
            "/api/v1/ehs/chemicals/:id/rotate-qr",
            post(phase2::rotate_chemical_qr),
        )
        .route(
            "/api/v1/ehs/users/pending",
            get(phase2::list_pending_users),
        )
        .route(
            "/api/v1/ehs/users/sync-diff",
            post(phase2::sync_user_diff),
        )
        .route(
            "/api/v1/ehs/users/approve",
            post(phase2::approve_user_change),
        )
        .route(
            "/api/v1/ehs/compliance/sapa-checks",
            get(benchmark::list_sapa_checks),
        )
        .route(
            "/api/v1/ehs/compliance/sapa-checks/:id/update",
            post(benchmark::update_sapa_check),
        )
        .route(
            "/api/v1/ehs/compliance/iso-docs/:id/verify",
            post(benchmark::verify_iso_doc),
        )
        .route(
            "/api/v1/ehs/emergency-drills",
            get(benchmark::list_emergency_drills).post(benchmark::create_emergency_drill),
        )
        .route(
            "/api/v1/ehs/incidents/:id/root-cause",
            post(benchmark::update_incident_root_cause),
        )
        .route(
            "/api/v1/ehs/analytics/safety-rates",
            get(benchmark::get_safety_rates),
        )
        .route(
            "/api/v1/ehs/analytics/esg-audit",
            get(benchmark::get_esg_audit),
        )
        .route(
            "/api/v1/ehs/work-permits/:id/checklist",
            post(benchmark::update_ptw_checklist),
        )
        .route(
            "/api/v1/internal/outbox/dispatch",
            post(outbox::handle_dispatch_outbox),
        )
        .route(
            "/api/v1/internal/sync/bootstrap",
            post(sync::handle_mdm_snapshot_bootstrap),
        )
        .route(
            "/api/v1/internal/events/mdm-org-updated",
            post(sync::handle_mdm_org_updated),
        )
        .route(
            "/api/v1/internal/events/mdm-item-upserted",
            post(sync::handle_mdm_item_upserted),
        )
        .route(
            "/api/v1/internal/events/mdm-partner-upserted",
            post(sync::handle_mdm_partner_upserted),
        )
        .route(
            "/api/v1/internal/events/hrp-employee-synced",
            post(sync::handle_hrp_employee_synced),
        )
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health_ready(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    let row = sqlx::query(
        "SELECT
            (SELECT COUNT(*) FROM ehs.outbox_events WHERE status = 'PENDING') AS pending_outbox,
            (SELECT COUNT(*) FROM ehs.safety_alerts WHERE status IN ('OPEN','ACK')) AS open_alerts",
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "database health check failed");
        ProblemDetail::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "db-unavailable",
            "Service Unavailable",
            "Database connection check failed.",
        )
    })?;

    use sqlx::Row;
    let pending_outbox: i64 = row.get("pending_outbox");
    let open_alerts: i64 = row.get("open_alerts");

    Ok((
        StatusCode::OK,
        Json(ApiResponse::ok(json!({
            "service": "ax-ehs-api",
            "version": env!("CARGO_PKG_VERSION"),
            "status": "READY",
            "schema": "axedp.ehs",
            "pendingOutbox": pending_outbox,
            "openAlerts": open_alerts
        }))),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn openapi_spec_contains_all_core_routes() {
        let spec = include_str!("../openapi.yaml");
        let required_paths = [
            "/api/v1/health/ready:",
            "/api/v1/ehs/sites:",
            "/api/v1/ehs/risk-assessments:",
            "/api/v1/ehs/risk-assessments/{id}/review:",
            "/api/v1/ehs/tbm:",
            "/api/v1/ehs/incidents:",
            "/api/v1/ehs/incidents/{id}/capas:",
            "/api/v1/ehs/capas/{id}/complete:",
            "/api/v1/ehs/form-templates:",
            "/api/v1/ehs/form-submissions:",
            "/api/v1/ehs/form-submissions/{id}/review:",
            "/api/v1/ehs/work-permits:",
            "/api/v1/ehs/work-permits/{id}/transition:",
            "/api/v1/ehs/chemicals:",
            "/api/v1/ehs/chemicals/{id}/usage:",
            "/api/v1/ehs/waste-manifests:",
            "/api/v1/ehs/alerts:",
            "/api/v1/ehs/alerts/feed:",
            "/api/v1/ehs/approvals/delegate:",
            "/api/v1/ehs/alerts/{id}/ack:",
            "/api/v1/ehs/alerts/{id}/resolve:",
            "/api/v1/ehs/inspections:",
            "/api/v1/ehs/emissions:",
            "/api/v1/ehs/analytics/kpi:",
            "/api/v1/ehs/analytics/kpi/publish:",
            "/api/v1/ehs/attachments:",
            "/api/v1/ehs/attachments/{id}/download:",
            "/api/v1/ehs/compliance/dashboard:",
            "/api/v1/ehs/compliance/laws:",
            "/api/v1/ehs/compliance/laws/search:",
            "/api/v1/ehs/compliance/laws/confirm:",
            "/api/v1/ehs/compliance/laws/updates:",
            "/api/v1/ehs/compliance/iso-docs:",
            "/api/v1/ehs/compliance/iso-docs/{id}/complete:",
            "/api/v1/ehs/compliance/iso-docs/{id}/ack-law:",
            "/api/v1/ehs/compliance/sync-laws:",
            "/api/v1/ehs/compliance/daily-check:",
            "/api/v1/ehs/risk-workflow/criteria:",
            "/api/v1/ehs/risk-workflow/{id}/items:",
            "/api/v1/ehs/risk-workflow/{id}/ai-draft:",
            "/api/v1/ehs/risk-workflow/{id}/transition:",
            "/api/v1/public/msds/{qr_token}:",
            "/api/v1/ehs/chemicals/{id}/rotate-qr:",
            "/api/v1/ehs/users/pending:",
            "/api/v1/ehs/users/sync-diff:",
            "/api/v1/ehs/users/approve:",
            "/api/v1/ehs/compliance/sapa-checks:",
            "/api/v1/ehs/compliance/sapa-checks/{id}/update:",
            "/api/v1/ehs/compliance/iso-docs/{id}/verify:",
            "/api/v1/ehs/emergency-drills:",
            "/api/v1/ehs/incidents/{id}/root-cause:",
            "/api/v1/ehs/analytics/safety-rates:",
            "/api/v1/ehs/analytics/esg-audit:",
            "/api/v1/ehs/work-permits/{id}/checklist:",
            "/api/v1/internal/events/mdm-org-updated:",
            "/api/v1/internal/events/mdm-item-upserted:",
            "/api/v1/internal/events/mdm-partner-upserted:",
            "/api/v1/internal/events/hrp-employee-synced:",
            "/api/v1/internal/events/ai-vision-alert:",
            "/api/v1/internal/outbox/dispatch:",
            "/api/v1/internal/sync/bootstrap:",
        ];
        for path in required_paths {
            assert!(
                spec.contains(path),
                "openapi.yaml missing documented route {path}"
            );
        }
    }
}
