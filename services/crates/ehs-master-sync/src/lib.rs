// STD-ARC-13 마스터데이터 소비자 4대 불변식(시크릿 검증, 멱등, 이중 키, 단조 버전 가드)을 구현한다.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 단조 버전 가드 판정 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SyncDecision {
    Apply,
    NoopDuplicateEvent,
    NoopStale,
}

fn default_version() -> i64 {
    1
}

fn default_active() -> String {
    "ACTIVE".to_string()
}

/// MDM 사업장 동기화 페이로드 (`com.ax.mdm.org.updated.v1`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlantSyncPayload {
    #[serde(default)]
    pub mdm_plant_id: Option<Uuid>,
    #[serde(default)]
    pub entity: Option<String>,
    pub company_code: String,
    #[serde(default)]
    pub plant_code: Option<String>,
    #[serde(alias = "name")]
    pub plant_name: String,
    #[serde(default = "default_active")]
    pub status: String,
    #[serde(default = "default_version")]
    pub version: i64,
}

/// MDM 품목 동기화 페이로드 (`com.ax.mdm.item.{created,updated,deactivated}.v1`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSyncPayload {
    #[serde(alias = "id")]
    pub mdm_item_id: Uuid,
    pub company_code: String,
    pub item_code: String,
    pub item_name: String,
    pub item_type: String,
    #[serde(default = "default_active")]
    pub status: String,
    #[serde(default = "default_version")]
    pub version: i64,
}

/// MDM 거래처 역할 항목 (`roles[].role`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PartnerRoleEntry {
    pub role: String,
}

/// MDM 거래처 동기화 페이로드 (`com.ax.mdm.partner.{created,updated}.v1`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartnerSyncPayload {
    #[serde(alias = "id")]
    pub mdm_partner_id: Uuid,
    pub company_code: String,
    pub partner_code: String,
    pub partner_name: String,
    #[serde(default)]
    pub partner_role: Option<String>,
    #[serde(default)]
    pub roles: Vec<PartnerRoleEntry>,
    #[serde(default = "default_active")]
    pub status: String,
    #[serde(default = "default_version")]
    pub version: i64,
}

impl PartnerSyncPayload {
    /// 단일 `partnerRole` 또는 `roles[]` 배열에서 대표 거래처 역할을 추출한다.
    pub fn resolved_role(&self) -> String {
        if let Some(role) = self.partner_role.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return role.to_string();
        }
        self.roles
            .first()
            .map(|r| r.role.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "BOTH".to_string())
    }
}

/// HRP 사원 동기화 페이로드 (`com.ax.hrp.employee.synced.v1`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeSyncPayload {
    pub emp_no: String,
    pub company_code: String,
    pub plant_code: Option<String>,
    pub dept_code: Option<String>,
    pub keycloak_user_id: Option<String>,
    #[serde(alias = "name")]
    pub full_name: String,
    #[serde(default = "default_active")]
    pub status: String,
    #[serde(default = "default_version")]
    pub version: i64,
}

/// 내부 이벤트 공유 시크릿(`X-Internal-Event-Secret`)을 상수 시간 유사 방식으로 비교한다.
pub fn verify_internal_secret(expected: &str, provided: Option<&str>) -> bool {
    match provided {
        Some(val) if val.len() == expected.len() => {
            val.bytes().zip(expected.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
        }
        _ => false,
    }
}

/// 멱등성 및 단조 버전 가드(`NOOP_STALE`)를 판정한다.
pub fn evaluate_sync_guard(
    already_processed_event: bool,
    current_version: Option<i64>,
    incoming_version: i64,
) -> SyncDecision {
    if already_processed_event {
        return SyncDecision::NoopDuplicateEvent;
    }
    if let Some(cur) = current_version {
        if incoming_version < cur {
            return SyncDecision::NoopStale;
        }
    }
    SyncDecision::Apply
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_rejects_duplicate_and_stale_versions() {
        assert_eq!(
            evaluate_sync_guard(true, Some(1), 2),
            SyncDecision::NoopDuplicateEvent
        );
        assert_eq!(
            evaluate_sync_guard(false, Some(5), 4),
            SyncDecision::NoopStale
        );
        assert_eq!(evaluate_sync_guard(false, Some(5), 5), SyncDecision::Apply);
        assert_eq!(evaluate_sync_guard(false, None, 1), SyncDecision::Apply);
    }

    #[test]
    fn internal_secret_verification_works() {
        assert!(verify_internal_secret("secret-1", Some("secret-1")));
        assert!(!verify_internal_secret("secret-1", Some("secret-2")));
        assert!(!verify_internal_secret("secret-1", None));
    }
}
