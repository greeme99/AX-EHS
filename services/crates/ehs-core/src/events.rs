// CloudEvents 1.0 봉투 구조체 및 AX-EHS 표준 이벤트 타입 상수를 정의한다.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const EVT_INCIDENT_REPORTED: &str = "com.ax.ehs.incident.reported.v1";
pub const EVT_SAFETY_ALERT_TRIGGERED: &str = "com.ax.ehs.safety-alert.triggered.v1";
pub const EVT_WORK_PERMIT_APPROVED: &str = "com.ax.ehs.work-permit.approved.v1";
pub const EVT_CHEMICAL_REGULATED: &str = "com.ax.ehs.chemical.regulated.v1";
pub const EVT_KPI_AGGREGATED: &str = "com.ax.ehs.kpi.aggregated.v1";

/// CloudEvents 1.0 표준 봉투 (`STD-ARC-05`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudEvent<T> {
    pub specversion: String,
    pub id: String,
    pub source: String,
    #[serde(rename = "type")]
    pub event_type: String,
    pub time: DateTime<Utc>,
    #[serde(default = "default_content_type")]
    pub datacontenttype: String,
    pub data: T,
}

fn default_content_type() -> String {
    "application/json".to_string()
}

impl<T> CloudEvent<T> {
    pub fn new(event_type: &str, data: T) -> Self {
        Self {
            specversion: "1.0".to_string(),
            id: Uuid::new_v4().to_string(),
            source: "urn:ax:ehs".to_string(),
            event_type: event_type.to_string(),
            time: Utc::now(),
            datacontenttype: default_content_type(),
            data,
        }
    }
}
