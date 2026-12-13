// 배터리 충방전실·클린룸 IoT 센서 스트림을 비동기 수집하고 임계치 초과 시 경보 이벤트를 생성한다.

use chrono::{DateTime, Utc};
use ehs_core::events::{CloudEvent, EVT_SAFETY_ALERT_TRIGGERED};
use serde::{Deserialize, Serialize};
use tracing_subscriber::EnvFilter;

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

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AlertSeverity {
    Warning,
    Critical,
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

    tracing::info!("AX-EHS IoT ingest worker initialized (P0 scaffold)");
}

#[cfg(test)]
mod tests {
    use super::*;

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
