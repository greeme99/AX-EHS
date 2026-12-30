// 배터리 충방전실·클린룸 IoT 센서 스트림을 비동기 수집하고 임계치 초과 시 PG 경보 및 Outbox를 적재한다.

use std::{net::SocketAddr, time::Duration};

use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use ehs_core::{
    events::{CloudEvent, EVT_SAFETY_ALERT_TRIGGERED},
    problem::ProblemDetail,
    ApiResponse,
};
use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{postgres::PgPoolOptions, PgPool, Row};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

#[derive(Clone)]
struct IngestState {
    db: PgPool,
    mqtt_configured: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorReading {
    pub company_code: String,
    pub plant_code: String,
    pub machine_code: String,
    pub metric: String,
    pub value: f64,
    pub observed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub struct SensorThreshold {
    pub warn_max: f64,
    pub critical_max: f64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AlertSeverity {
    Warning,
    Critical,
}

impl AlertSeverity {
    fn as_str(self) -> &'static str {
        match self {
            Self::Warning => "WARNING",
            Self::Critical => "CRITICAL",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyAlertPayload {
    pub company_code: String,
    pub plant_code: String,
    pub machine_code: String,
    pub metric: String,
    pub measured_value: f64,
    pub severity: AlertSeverity,
}

/// 센서 측정값이 임계치를 초과하면 CloudEvents 경보를 생성한다.
pub fn evaluate_reading(
    reading: &SensorReading,
    threshold: SensorThreshold,
) -> Option<CloudEvent<SafetyAlertPayload>> {
    let severity = if reading.value >= threshold.critical_max {
        AlertSeverity::Critical
    } else if reading.value >= threshold.warn_max {
        AlertSeverity::Warning
    } else {
        return None;
    };

    Some(CloudEvent::new(
        EVT_SAFETY_ALERT_TRIGGERED,
        SafetyAlertPayload {
            company_code: reading.company_code.clone(),
            plant_code: reading.plant_code.clone(),
            machine_code: reading.machine_code.clone(),
            metric: reading.metric.clone(),
            measured_value: reading.value,
            severity,
        },
    ))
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
    let port: u16 = std::env::var("INGEST_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4151);

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await
        .expect("failed to connect to PostgreSQL for ax-ehs-ingest");

    let mqtt_host = std::env::var("MQTT_BROKER_HOST")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let mqtt_port: u16 = std::env::var("MQTT_BROKER_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1883);
    let mqtt_topic =
        std::env::var("MQTT_TOPIC").unwrap_or_else(|_| "ehs/+/+/+".to_string());
    let mqtt_client_id =
        std::env::var("MQTT_CLIENT_ID").unwrap_or_else(|_| "ax-ehs-ingest".to_string());
    let mqtt_configured = mqtt_host.is_some();

    if let Some(host) = mqtt_host {
        spawn_mqtt_subscriber(db.clone(), host, mqtt_port, mqtt_client_id, mqtt_topic);
    } else {
        tracing::info!("MQTT subscriber disabled (set MQTT_BROKER_HOST to enable live broker subscription)");
    }

    let app = Router::new()
        .route("/api/v1/health/ready", get(health_ready))
        .route("/api/v1/ingest/readings", post(ingest_reading))
        .route("/api/v1/ingest/readings/batch", post(ingest_batch))
        .route("/api/v1/ingest/mqtt-bridge", post(ingest_mqtt_bridge))
        .with_state(IngestState {
            db,
            mqtt_configured,
        });

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    tracing::info!(%addr, "AX-EHS IoT ingest service listening");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind ingest address");
    axum::serve(listener, app)
        .await
        .expect("AX-EHS ingest server error");
}

async fn health_ready(
    State(state): State<IngestState>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .map_err(|_| ProblemDetail::internal())?;
    Ok((
        StatusCode::OK,
        Json(ApiResponse::ok(json!({
            "service": "ax-ehs-ingest",
            "version": env!("CARGO_PKG_VERSION"),
            "status": "READY",
            "mqttConfigured": state.mqtt_configured
        }))),
    ))
}

async fn ingest_reading(
    State(state): State<IngestState>,
    Json(reading): Json<SensorReading>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    let row = sqlx::query(
        "SELECT warn_max, critical_max FROM ehs.sensor_thresholds
         WHERE company_code = $1 AND plant_code = $2 AND machine_code = $3 AND metric = $4 AND is_active = TRUE",
    )
    .bind(&reading.company_code)
    .bind(&reading.plant_code)
    .bind(&reading.machine_code)
    .bind(&reading.metric)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to load sensor threshold");
        ProblemDetail::internal()
    })?;

    let Some(row) = row else {
        return Ok((
            StatusCode::OK,
            Json(ApiResponse::ok(json!({ "alertTriggered": false, "reason": "NO_THRESHOLD" }))),
        ));
    };

    let threshold = SensorThreshold {
        warn_max: row.get("warn_max"),
        critical_max: row.get("critical_max"),
    };

    let Some(evt) = evaluate_reading(&reading, threshold) else {
        return Ok((
            StatusCode::OK,
            Json(ApiResponse::ok(json!({ "alertTriggered": false, "reason": "NORMAL" }))),
        ));
    };

    let alert_id = Uuid::new_v4();
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "failed to begin ingest tx");
        ProblemDetail::internal()
    })?;

    sqlx::query(
        "INSERT INTO ehs.safety_alerts
            (id, company_code, plant_code, machine_code, source_type, metric, measured_value, severity, status)
         VALUES ($1, $2, $3, $4, 'IOT_SENSOR', $5, $6, $7, 'OPEN')",
    )
    .bind(alert_id)
    .bind(&reading.company_code)
    .bind(&reading.plant_code)
    .bind(&reading.machine_code)
    .bind(&reading.metric)
    .bind(reading.value)
    .bind(evt.data.severity.as_str())
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert safety_alert");
        ProblemDetail::internal()
    })?;

    let evt_json = serde_json::to_value(&evt).map_err(|_| ProblemDetail::internal())?;
    sqlx::query(
        "INSERT INTO ehs.outbox_events (id, event_type, aggregate_type, aggregate_id, payload, status)
         VALUES ($1, $2, 'SAFETY_ALERT', $3, $4, 'PENDING')",
    )
    .bind(Uuid::new_v4())
    .bind(EVT_SAFETY_ALERT_TRIGGERED)
    .bind(alert_id.to_string())
    .bind(evt_json)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert alert outbox");
        ProblemDetail::internal()
    })?;

    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "failed to commit ingest tx");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(json!({
            "alertTriggered": true,
            "alertId": alert_id,
            "severity": evt.data.severity
        }))),
    ))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BatchReadingsReq {
    readings: Vec<SensorReading>,
}

/// MQTT 브리지·현장 게이트웨이용 고처리량 배치 수집 엔드포인트 (최대 500건/요청).
async fn ingest_batch(
    State(state): State<IngestState>,
    Json(req): Json<BatchReadingsReq>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    if req.readings.is_empty() || req.readings.len() > 500 {
        return Err(ProblemDetail::bad_request(
            "Batch readings count must be between 1 and 500.",
        ));
    }

    let mut alerts_triggered = 0usize;
    for reading in &req.readings {
        let row = sqlx::query(
            "SELECT warn_max, critical_max FROM ehs.sensor_thresholds
             WHERE company_code = $1 AND plant_code = $2 AND machine_code = $3 AND metric = $4 AND is_active = TRUE",
        )
        .bind(&reading.company_code)
        .bind(&reading.plant_code)
        .bind(&reading.machine_code)
        .bind(&reading.metric)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| ProblemDetail::internal())?;

        let Some(row) = row else { continue };
        let threshold = SensorThreshold {
            warn_max: row.get("warn_max"),
            critical_max: row.get("critical_max"),
        };
        let Some(evt) = evaluate_reading(reading, threshold) else {
            continue;
        };

        let alert_id = Uuid::new_v4();
        let mut tx = state.db.begin().await.map_err(|_| ProblemDetail::internal())?;
        sqlx::query(
            "INSERT INTO ehs.safety_alerts
                (id, company_code, plant_code, machine_code, source_type, metric, measured_value, severity, status)
             VALUES ($1, $2, $3, $4, 'IOT_BATCH', $5, $6, $7, 'OPEN')",
        )
        .bind(alert_id)
        .bind(&reading.company_code)
        .bind(&reading.plant_code)
        .bind(&reading.machine_code)
        .bind(&reading.metric)
        .bind(reading.value)
        .bind(evt.data.severity.as_str())
        .execute(&mut *tx)
        .await
        .map_err(|_| ProblemDetail::internal())?;

        let evt_json = serde_json::to_value(&evt).map_err(|_| ProblemDetail::internal())?;
        sqlx::query(
            "INSERT INTO ehs.outbox_events (id, event_type, aggregate_type, aggregate_id, payload, status)
             VALUES ($1, $2, 'SAFETY_ALERT', $3, $4, 'PENDING')",
        )
        .bind(Uuid::new_v4())
        .bind(EVT_SAFETY_ALERT_TRIGGERED)
        .bind(alert_id.to_string())
        .bind(evt_json)
        .execute(&mut *tx)
        .await
        .map_err(|_| ProblemDetail::internal())?;

        tx.commit().await.map_err(|_| ProblemDetail::internal())?;
        alerts_triggered += 1;
    }

    Ok((
        StatusCode::OK,
        Json(ApiResponse::ok(json!({
            "processed": req.readings.len(),
            "alertsTriggered": alerts_triggered
        }))),
    ))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttBridgeMsg {
    pub topic: String,
    pub value: f64,
    pub company_code: Option<String>,
    pub observed_at: Option<DateTime<Utc>>,
}

/// MQTT 토픽 `ehs/{plant_code}/{machine_code}/{metric}` 를 파싱한다.
pub fn parse_mqtt_topic(topic: &str) -> Option<(String, String, String)> {
    let parts: Vec<&str> = topic.trim().split('/').collect();
    if parts.len() != 4 || parts[0] != "ehs" || parts.iter().any(|p| p.trim().is_empty()) {
        return None;
    }
    Some((
        parts[1].trim().to_string(),
        parts[2].trim().to_string(),
        parts[3].trim().to_string(),
    ))
}

async fn ingest_mqtt_bridge(
    State(state): State<IngestState>,
    Json(msg): Json<MqttBridgeMsg>,
) -> Result<(StatusCode, Json<ApiResponse<Value>>), ProblemDetail> {
    let (plant_code, machine_code, metric) = parse_mqtt_topic(&msg.topic).ok_or_else(|| {
        ProblemDetail::bad_request("topic must match ehs/{plant}/{machine}/{metric}.")
    })?;
    let reading = SensorReading {
        company_code: msg.company_code.unwrap_or_else(|| "AX".to_string()),
        plant_code,
        machine_code,
        metric,
        value: msg.value,
        observed_at: msg.observed_at.unwrap_or_else(Utc::now),
    };
    ingest_reading(State(state), Json(reading)).await
}

/// MQTT 페이로드를 수치(JSON `{"value": 71.2}` 또는 숫자 문자열 `"71.2"`)로 파싱한다.
pub fn parse_mqtt_value(payload: &[u8]) -> Option<(f64, String)> {
    let text = std::str::from_utf8(payload).ok()?.trim();
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        if let Some(num) = v.get("value").and_then(Value::as_f64) {
            let company = v
                .get("companyCode")
                .and_then(Value::as_str)
                .unwrap_or("AX")
                .to_string();
            return Some((num, company));
        }
        if let Some(num) = v.as_f64() {
            return Some((num, "AX".to_string()));
        }
    }
    text.parse::<f64>().ok().map(|n| (n, "AX".to_string()))
}

/// 실 MQTT 브로커를 구독해 임계치 초과 센서를 경보·Outbox 로 적재하는 비동기 워커다.
fn spawn_mqtt_subscriber(
    db: PgPool,
    host: String,
    port: u16,
    client_id: String,
    topic: String,
) {
    tokio::spawn(async move {
        let mut mqttoptions = MqttOptions::new(client_id, &host, port);
        mqttoptions.set_keep_alive(Duration::from_secs(30));
        let (client, mut eventloop) = AsyncClient::new(mqttoptions, 64);

        if let Err(e) = client.subscribe(&topic, QoS::AtLeastOnce).await {
            tracing::error!(error = %e, %host, %port, %topic, "initial MQTT subscribe failed");
        } else {
            tracing::info!(%host, %port, %topic, "MQTT broker subscribed");
        }

        loop {
            match eventloop.poll().await {
                Ok(Event::Incoming(Packet::ConnAck(_))) => {
                    let _ = client.subscribe(&topic, QoS::AtLeastOnce).await;
                }
                Ok(Event::Incoming(Packet::Publish(p))) => {
                    let Some((plant_code, machine_code, metric)) = parse_mqtt_topic(&p.topic) else {
                        tracing::debug!(topic = %p.topic, "ignored non-EHS MQTT topic");
                        continue;
                    };
                    let Some((value, company_code)) = parse_mqtt_value(&p.payload) else {
                        tracing::warn!(topic = %p.topic, "ignored unparseable MQTT payload");
                        continue;
                    };
                    let reading = SensorReading {
                        company_code,
                        plant_code,
                        machine_code,
                        metric,
                        value,
                        observed_at: Utc::now(),
                    };
                    let st = IngestState {
                        db: db.clone(),
                        mqtt_configured: true,
                    };
                    match ingest_reading(State(st), Json(reading)).await {
                        Ok((_, Json(body))) => {
                            tracing::info!(topic = %p.topic, %value, result = ?body.data, "processed live MQTT reading");
                        }
                        Err(e) => {
                            tracing::warn!(topic = %p.topic, error = ?e, "failed to ingest MQTT reading");
                        }
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!(error = %e, "MQTT eventloop error; retrying in 5s");
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mqtt_json_and_bare_numeric_payloads() {
        assert_eq!(parse_mqtt_value(br#"{"value":72.5,"companyCode":"AX"}"#), Some((72.5, "AX".into())));
        assert_eq!(parse_mqtt_value(b"68.3"), Some((68.3, "AX".into())));
        assert_eq!(parse_mqtt_value(b"not-a-number"), None);
    }

    #[test]
    fn parses_valid_mqtt_topic_and_rejects_invalid() {
        let parsed = parse_mqtt_topic("ehs/P01/BAT-AGE-01/temperature_c").expect("valid");
        assert_eq!(parsed.0, "P01");
        assert_eq!(parsed.1, "BAT-AGE-01");
        assert_eq!(parsed.2, "temperature_c");
        assert!(parse_mqtt_topic("invalid/topic").is_none());
    }

    #[test]
    fn battery_chamber_temperature_triggers_critical_alert() {
        let reading = SensorReading {
            company_code: "AX".into(),
            plant_code: "P01".into(),
            machine_code: "BAT-AGE-01".into(),
            metric: "temperature_c".into(),
            value: 68.5,
            observed_at: Utc::now(),
        };
        let threshold = SensorThreshold {
            warn_max: 50.0,
            critical_max: 65.0,
        };
        let evt = evaluate_reading(&reading, threshold).expect("must trigger alert");
        assert_eq!(evt.event_type, EVT_SAFETY_ALERT_TRIGGERED);
        assert_eq!(evt.data.severity, AlertSeverity::Critical);
    }

    #[test]
    fn normal_reading_does_not_trigger_alert() {
        let reading = SensorReading {
            company_code: "AX".into(),
            plant_code: "P02".into(),
            machine_code: "CLN-RM-03".into(),
            metric: "diff_pressure_pa".into(),
            value: 15.0,
            observed_at: Utc::now(),
        };
        let threshold = SensorThreshold {
            warn_max: 25.0,
            critical_max: 35.0,
        };
        assert!(evaluate_reading(&reading, threshold).is_none());
    }
}
