// AX-EHS 웹 CRUD·결재·마스터 이벤트 수신 REST API 서버(:4150)를 구동한다.

use std::net::SocketAddr;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use ehs_core::{auth::JwtVerifier, events::CloudEvent, problem::ProblemDetail, ApiResponse};
use ehs_domain::{BusinessUnitType, SiteProfile};
use ehs_master_sync::{evaluate_sync_guard, verify_internal_secret, PlantSyncPayload};
use serde_json::{json, Value};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    jwt: JwtVerifier,
    internal_event_secret: String,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .json()
        .init();

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4150);
    let issuer = std::env::var("KEYCLOAK_ISSUER")
        .unwrap_or_else(|_| "http://localhost:8081/realms/ax-enterprise".to_string());
    let audience = std::env::var("OIDC_AUDIENCE").ok().filter(|s| !s.is_empty());
    let internal_event_secret = std::env::var("INTERNAL_EVENT_SECRET")
        .unwrap_or_else(|_| "ax-internal-dev-secret".to_string());

    let state = AppState {
        jwt: JwtVerifier::new(issuer, audience),
        internal_event_secret,
    };

    let app = build_router(state);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    tracing::info!(%addr, "AX-EHS API server listening");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind AX-EHS API address");
    axum::serve(listener, app)
        .await
        .expect("AX-EHS API server error");
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/api/v1/health/ready", get(health_ready))
        .route("/api/v1/ehs/sites", get(list_sites))
        .route(
            "/api/v1/internal/events/mdm-org-updated",
            post(handle_mdm_org_updated),
        )
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health_ready() -> Json<ApiResponse<Value>> {
    Json(ApiResponse::ok(json!({
        "service": "ax-ehs-api",
        "status": "READY",
        "schema": "axedp.ehs"
    })))
}

async fn list_sites(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<Vec<SiteProfile>>>, ProblemDetail> {
    let user = state
        .jwt
        .verify_headers(
            &headers,
            &[
                "ehs:admin",
                "ehs:site_manager",
                "ehs:safety_officer",
                "ehs:env_officer",
                "ehs:inspector",
                "platform:executive",
            ],
        )
        .await?;

    // P0 골격 응답: P1에서 PostgreSQL ehs.site_profiles 조회(sqlx::query.bind)로 전환한다.
    let company = user.company_code_or_default().to_string();
    let sample = vec![SiteProfile {
        company_code: company,
        plant_code: "P01".to_string(),
        country_code: "KR".to_string(),
        regulatory_regime: "KR_SAPA".to_string(),
        timezone: "Asia/Seoul".to_string(),
        business_unit: BusinessUnitType::BatteryEss,
    }];
    Ok(Json(ApiResponse::ok(sample)))
}

async fn handle_mdm_org_updated(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(event): Json<CloudEvent<PlantSyncPayload>>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    let provided = headers
        .get("X-Internal-Event-Secret")
        .and_then(|v| v.to_str().ok());
    if !verify_internal_secret(&state.internal_event_secret, provided) {
        return Err(ProblemDetail::unauthorized("Invalid internal event secret."));
    }

    // P0 골격: P1에서 ehs.processed_events + ehs.plant_projections 트랜잭션 Upsert로 연결한다.
    let decision = evaluate_sync_guard(false, None, event.data.version);
    Ok((
        StatusCode::OK,
        Json(ApiResponse::ok(json!({
            "eventId": event.id,
            "plantCode": event.data.plant_code,
            "decision": decision
        }))),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn health_endpoint_returns_ready() {
        let resp = health_ready().await;
        assert!(resp.0.success);
        assert_eq!(resp.0.data["service"], "ax-ehs-api");
        assert_eq!(resp.0.data["schema"], "axedp.ehs");
    }
}
