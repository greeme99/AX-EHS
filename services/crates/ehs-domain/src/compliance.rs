// 법령 개정 감지 상태, ISO 법정서류 주기 계산(정책 B), 알림 단계 판정, law.go.kr JSON 정규화를 담당한다.

use chrono::{Months, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// ISO 법정서류 점검 주기.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CycleType {
    Monthly,
    Quarterly,
    HalfYear,
    Yearly,
    Event,
}

impl CycleType {
    pub fn from_db(s: &str) -> Option<Self> {
        match s {
            "MONTHLY" => Some(Self::Monthly),
            "QUARTERLY" => Some(Self::Quarterly),
            "HALF_YEAR" => Some(Self::HalfYear),
            "YEARLY" => Some(Self::Yearly),
            "EVENT" => Some(Self::Event),
            _ => None,
        }
    }

    pub fn as_db(self) -> &'static str {
        match self {
            Self::Monthly => "MONTHLY",
            Self::Quarterly => "QUARTERLY",
            Self::HalfYear => "HALF_YEAR",
            Self::Yearly => "YEARLY",
            Self::Event => "EVENT",
        }
    }

    /// 달력 기준 가산 개월 수를 반환한다(EVENT는 None).
    pub fn months(self) -> Option<u32> {
        match self {
            Self::Monthly => Some(1),
            Self::Quarterly => Some(3),
            Self::HalfYear => Some(6),
            Self::Yearly => Some(12),
            Self::Event => None,
        }
    }
}

/// 날짜 기반 ISO 서류 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BaseStatus {
    Normal,
    DueSoon,
    Overdue,
}

impl BaseStatus {
    pub fn as_db(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::DueSoon => "DUE_SOON",
            Self::Overdue => "OVERDUE",
        }
    }
}

/// 표시 우선순위 점수 (OVERDUE > LAW_CHANGED > DUE_SOON > NORMAL).
pub fn display_priority(base_status: &str, law_flag: &str) -> u8 {
    if base_status == "OVERDUE" {
        0
    } else if law_flag == "LAW_CHANGED" {
        1
    } else if base_status == "DUE_SOON" {
        2
    } else {
        3
    }
}

/// 오늘과 차기 만기일을 기준으로 base_status 및 알림 단계(30/14/7/0/-1)를 판정한다.
pub fn evaluate_due_status(
    cycle: CycleType,
    next_due: Option<NaiveDate>,
    today: NaiveDate,
) -> (BaseStatus, i16) {
    if cycle == CycleType::Event && next_due.is_none() {
        return (BaseStatus::Normal, -1);
    }
    let Some(due) = next_due else {
        return (BaseStatus::Normal, -1);
    };
    let days = (due - today).num_days();
    if days < 0 {
        (BaseStatus::Overdue, 0)
    } else if days <= 7 {
        (BaseStatus::DueSoon, 7)
    } else if days <= 14 {
        (BaseStatus::DueSoon, 14)
    } else if days <= 30 {
        (BaseStatus::DueSoon, 30)
    } else {
        (BaseStatus::Normal, -1)
    }
}

/// 중복 발송을 방지하면서 이번 점검일에 알림을 보내야 하는지 판정한다.
/// OVERDUE 는 7일마다 재알림하고, 그 외는 새 단계 진입 시 1회만 발송한다.
pub fn should_notify_stage(
    base_status: BaseStatus,
    stage: i16,
    prev_notified_stage: i16,
    next_due: Option<NaiveDate>,
    last_overdue_alert_date: Option<NaiveDate>,
    today: NaiveDate,
) -> bool {
    if base_status == BaseStatus::Overdue {
        let Some(due) = next_due else {
            return false;
        };
        if prev_notified_stage != 0 {
            return true;
        }
        if last_overdue_alert_date == Some(today) {
            return false;
        }
        let overdue_days = (today - due).num_days();
        return overdue_days > 0 && overdue_days % 7 == 0;
    }
    stage != -1 && stage != prev_notified_stage
}

/// 정책 (B): 기존 next_due_date 기준 고정 주기 이동.
/// 이동 후에도 오늘보다 과거면 오늘 기준으로 재산정한다.
pub fn next_due_policy_b(
    cycle: CycleType,
    existing_next_due: Option<NaiveDate>,
    completed_date: NaiveDate,
    today: NaiveDate,
) -> Option<NaiveDate> {
    let months = cycle.months()?;
    let anchor = existing_next_due.unwrap_or(completed_date);
    let mut candidate = anchor.checked_add_months(Months::new(months))?;
    if candidate < today {
        candidate = today.checked_add_months(Months::new(months))?;
    }
    Some(candidate)
}

/// 법령 동기화 비교 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LawSyncOutcome {
    /// 최초 실행: 기준선 설정 (알림 0건).
    BaselineSet {
        mst: Option<String>,
        effective_date: Option<NaiveDate>,
        pending_mst: Option<String>,
        pending_effective_date: Option<NaiveDate>,
    },
    /// 변경 없음.
    NoChange,
    /// 시행예정(공포) 신규 감지.
    Promulgated {
        prev_mst: Option<String>,
        new_mst: String,
        effective_date: Option<NaiveDate>,
    },
    /// 현행 시행 개정 감지 (시행예정의 현행 전환 포함).
    Enforced {
        prev_mst: Option<String>,
        new_mst: String,
        effective_date: Option<NaiveDate>,
        cleared_pending: bool,
    },
}

/// 현재 마스터 상태와 API 조회 결과를 비교해 기준선/공포/시행/무변경을 분류한다.
pub fn classify_law_change(
    known_mst: Option<&str>,
    known_pending_mst: Option<&str>,
    current_mst: Option<&str>,
    current_effective: Option<NaiveDate>,
    pending_mst: Option<&str>,
    pending_effective: Option<NaiveDate>,
) -> LawSyncOutcome {
    let known_empty = known_mst.map(str::trim).unwrap_or("").is_empty();
    if known_empty {
        return LawSyncOutcome::BaselineSet {
            mst: current_mst.map(ToOwned::to_owned),
            effective_date: current_effective,
            pending_mst: pending_mst.map(ToOwned::to_owned),
            pending_effective_date: pending_effective,
        };
    }

    if let (Some(cur), Some(prev)) = (current_mst, known_mst) {
        if cur != prev {
            let cleared_pending = known_pending_mst.is_some();
            return LawSyncOutcome::Enforced {
                prev_mst: Some(prev.to_owned()),
                new_mst: cur.to_owned(),
                effective_date: current_effective,
                cleared_pending,
            };
        }
    }

    if let Some(pend) = pending_mst {
        if Some(pend) != known_pending_mst {
            return LawSyncOutcome::Promulgated {
                prev_mst: known_pending_mst.map(ToOwned::to_owned),
                new_mst: pend.to_owned(),
                effective_date: pending_effective,
            };
        }
    }

    LawSyncOutcome::NoChange
}

/// law.go.kr 응답 JSON에서 '법령ID' 속성을 가진 객체를 재귀 탐색해 항상 Vec로 정규화한다.
pub fn extract_law_items(node: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    collect_law_items(node, &mut out);
    out
}

fn collect_law_items<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    match node {
        Value::Array(arr) => {
            for item in arr {
                collect_law_items(item, out);
            }
        }
        Value::Object(map) => {
            if map.contains_key("법령ID") {
                out.push(node);
                return;
            }
            for val in map.values() {
                collect_law_items(val, out);
            }
        }
        _ => {}
    }
}

/// YYYYMMDD 문자열을 NaiveDate 로 파싱한다.
pub fn parse_law_date(raw: &str) -> Option<NaiveDate> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 8 {
        NaiveDate::parse_from_str(&digits, "%Y%m%d").ok()
    } else {
        NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn policy_b_advances_from_original_due_and_handles_month_end() {
        // 1월 31일 기준 1개월 가산 -> 윤년/평년 안전 처리 (2월 28일)
        let next = next_due_policy_b(CycleType::Monthly, Some(d("2026-01-31")), d("2026-02-03"), d("2026-02-03"));
        assert_eq!(next, Some(d("2026-02-28")));

        // 지연 완료 후 기존 만기일+주기가 이미 과거면 오늘+주기로 재산정
        let very_late = next_due_policy_b(CycleType::Monthly, Some(d("2026-01-10")), d("2026-05-01"), d("2026-05-01"));
        assert_eq!(very_late, Some(d("2026-06-01")));

        // EVENT 주기는 자동 만기일 없음
        assert_eq!(next_due_policy_b(CycleType::Event, None, d("2026-05-01"), d("2026-05-01")), None);
    }

    #[test]
    fn status_and_stage_deduplication_work_properly() {
        let today = d("2026-12-30");
        assert_eq!(evaluate_due_status(CycleType::Monthly, Some(d("2026-12-29")), today), (BaseStatus::Overdue, 0));
        assert_eq!(evaluate_due_status(CycleType::Monthly, Some(d("2027-01-05")), today), (BaseStatus::DueSoon, 7));
        assert_eq!(evaluate_due_status(CycleType::Monthly, Some(d("2027-01-13")), today), (BaseStatus::DueSoon, 14));
        assert_eq!(evaluate_due_status(CycleType::Monthly, Some(d("2027-01-25")), today), (BaseStatus::DueSoon, 30));
        assert_eq!(evaluate_due_status(CycleType::Monthly, Some(d("2027-02-15")), today), (BaseStatus::Normal, -1));
        assert_eq!(evaluate_due_status(CycleType::Event, None, today), (BaseStatus::Normal, -1));

        // 같은 14일 단계에서는 중복 발송 금지
        assert!(!should_notify_stage(BaseStatus::DueSoon, 14, 14, Some(d("2027-01-13")), None, today));
        // 새 7일 단계 진입 시 발송
        assert!(should_notify_stage(BaseStatus::DueSoon, 7, 14, Some(d("2027-01-05")), None, today));
        // OVERDUE 7일째 재알림
        assert!(should_notify_stage(BaseStatus::Overdue, 0, 0, Some(d("2026-12-23")), Some(d("2026-12-23")), today));
        // OVERDUE 3일째 스킵
        assert!(!should_notify_stage(BaseStatus::Overdue, 0, 0, Some(d("2026-12-27")), Some(d("2026-12-27")), today));
    }

    #[test]
    fn display_priority_orders_overdue_then_law_changed_then_due_soon() {
        assert!(display_priority("OVERDUE", "NONE") < display_priority("NORMAL", "LAW_CHANGED"));
        assert!(display_priority("NORMAL", "LAW_CHANGED") < display_priority("DUE_SOON", "NONE"));
        assert!(display_priority("DUE_SOON", "NONE") < display_priority("NORMAL", "NONE"));
    }

    #[test]
    fn classify_law_change_handles_baseline_promulgated_enforced() {
        // 최초 실행 기준선
        let base = classify_law_change(None, None, Some("100"), Some(d("2026-01-01")), None, None);
        assert!(matches!(base, LawSyncOutcome::BaselineSet { .. }));

        // 변경 없음
        assert_eq!(
            classify_law_change(Some("100"), None, Some("100"), Some(d("2026-01-01")), None, None),
            LawSyncOutcome::NoChange
        );

        // 시행예정 공포
        let prom = classify_law_change(Some("100"), None, Some("100"), Some(d("2026-01-01")), Some("101"), Some(d("2027-07-01")));
        assert!(matches!(prom, LawSyncOutcome::Promulgated { new_mst, .. } if new_mst == "101"));

        // 시행예정 건이 현행 전환
        let enf = classify_law_change(Some("100"), Some("101"), Some("101"), Some(d("2027-07-01")), None, None);
        assert!(matches!(enf, LawSyncOutcome::Enforced { cleared_pending: true, .. }));
    }

    #[test]
    fn extract_law_items_normalizes_single_object_and_array() {
        let single = json!({ "LawSearch": { "law": { "법령ID": "001766", "법령명한글": "산업안전보건법" } } });
        assert_eq!(extract_law_items(&single).len(), 1);

        let multi = json!({ "LawSearch": { "law": [ { "법령ID": "001766" }, { "법령ID": "013954" } ] } });
        assert_eq!(extract_law_items(&multi).len(), 2);
    }
}
