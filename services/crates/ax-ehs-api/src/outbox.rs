// ehs.outbox_events의 PENDING 이벤트를 Archive(:4050) 및 구독자(EIS 등)로 릴레이하는 워커와 내부 API다.

use std::{collections::HashMap, time::Duration};

use axum::{extract::State, http::HeaderMap, Json};
use ehs_core::{problem::ProblemDetail, ApiResponse};
use ehs_master_sync::verify_internal_secret;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::AppState;

#[derive(Debug, Clone, Deserialize)]
pub struct RelayTarget {
    pub target: String,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct OutboxRelayConfig {
    pub archive_url: Option<String>,
    pub relay_map: HashMap<String, Vec<RelayTarget>>,
    pub internal_event_secret: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchReport {
    pub checked: usize,
    pub published: usize,
    pub failed: usize,
}

/// 환경변수 EHS_RELAY_MAP(JSON)을 파싱한다.
pub fn parse_relay_map(raw: Option<&str>) -> HashMap<String, Vec<RelayTarget>> {
    match raw {
        Some(s) if !s.trim().is_empty() => serde_json::from_str(s).unwrap_or_else(|e| {
            tracing::warn!(error = %e, "invalid EHS_RELAY_MAP JSON, falling back to empty map");
            HashMap::new()
        }),
        _ => HashMap::new(),
    }
}

/// PENDING Outbox 이벤트를 최대 50건 조회해 Archive 및 등록된 구독자로 전달한다.
pub async fn dispatch_pending_outbox(
    db: &PgPool,
    client: &reqwest::Client,
    cfg: &OutboxRelayConfig,
) -> Result<DispatchReport, ProblemDetail> {
    let rows = sqlx::query(
        "SELECT id, event_type, payload
         FROM ehs.outbox_events
         WHERE status = 'PENDING'
         ORDER BY created_at ASC
         LIMIT 50",
    )
    .fetch_all(db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load pending outbox events");
        ProblemDetail::internal()
    })?;

    let mut published = 0usize;
    let mut failed = 0usize;

    for row in &rows {
        let id: Uuid = row.get("id");
        let event_type: String = row.get("event_type");
        let payload: Value = row.get("payload");

        let mut urls: Vec<String> = Vec::new();
        if let Some(archive) = &cfg.archive_url {
            if !archive.trim().is_empty() {
                urls.push(archive.clone());
            }
        }
        if let Some(targets) = cfg.relay_map.get(&event_type) {
            for t in targets {
                urls.push(t.url.clone());
            }
        }

        let mut all_ok = true;
        for url in &urls {
            let res = client
                .post(url)
                .header("X-Internal-Event-Secret", &cfg.internal_event_secret)
                .json(&payload)
                .send()
                .await;
            match res {
                Ok(resp) if resp.status().is_success() => {}
                Ok(resp) => {
                    tracing::warn!(%id, %url, status = %resp.status(), "outbox relay target returned non-2xx");
                    all_ok = false;
                }
                Err(err) => {
                    tracing::warn!(%id, %url, error = %err, "outbox relay request failed");
                    all_ok = false;
                }
            }
        }

        if all_ok {
            sqlx::query(
                "UPDATE ehs.outbox_events SET status = 'PUBLISHED', published_at = NOW() WHERE id = $1",
            )
            .bind(id)
            .execute(db)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, %id, "failed to mark outbox event PUBLISHED");
                ProblemDetail::internal()
            })?;
            published += 1;
        } else {
            failed += 1;
        }
    }

    Ok(DispatchReport {
        checked: rows.len(),
        published,
        failed,
    })
}

/// 백그라운드 주기적 Outbox 릴레이 워커를 시작한다.
pub fn spawn_outbox_worker(db: PgPool, cfg: OutboxRelayConfig, interval_secs: u64) {
    if interval_secs == 0 {
        return;
    }
    let client = reqwest::Client::new();
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs));
        loop {
            ticker.tick().await;
            if let Ok(rep) = dispatch_pending_outbox(&db, &client, &cfg).await {
                if rep.checked > 0 {
                    tracing::info!(
                        checked = rep.checked,
                        published = rep.published,
                        failed = rep.failed,
                        "outbox relay cycle completed"
                    );
                }
            }
        }
    });
}

pub async fn handle_dispatch_outbox(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<DispatchReport>>, ProblemDetail> {
    let provided = headers
        .get("X-Internal-Event-Secret")
        .and_then(|v| v.to_str().ok());
    if !verify_internal_secret(&state.internal_event_secret, provided) {
        return Err(ProblemDetail::unauthorized("Invalid internal event secret."));
    }
    let report = dispatch_pending_outbox(&state.db, &state.http, &state.outbox).await?;
    Ok(Json(ApiResponse::ok(report)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_relay_map_json_and_handles_invalid_input() {
        let raw = r#"{"com.ax.ehs.kpi.aggregated.v1":[{"target":"eis","url":"http://127.0.0.1:4100/api/eis/internal/events/ehs-kpi"}]}"#;
        let map = parse_relay_map(Some(raw));
        assert_eq!(map.get("com.ax.ehs.kpi.aggregated.v1").unwrap().len(), 1);
        assert_eq!(
            map.get("com.ax.ehs.kpi.aggregated.v1").unwrap()[0].target,
            "eis"
        );
        assert!(parse_relay_map(Some("not-json")).is_empty());
    }
}
