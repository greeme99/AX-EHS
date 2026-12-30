// AX-EHS 핵심 도메인 모델(사업장 프로파일, 사업부 유형, PTW 승인 상태 머신, 법령·ISO 컴플라이언스)을 정의한다.

pub mod compliance;
pub mod risk_flow;

use serde::{Deserialize, Serialize};

/// 사업부 특화 유형 (배터리/ESS · 의료기기/FPCB · 수처리 필터 · 일반).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BusinessUnitType {
    BatteryEss,
    MedicalFpcb,
    WaterFilter,
    General,
}

/// 7개 제조사업장 EHS 고유 프로파일 (MDM plant_projections의 Extension).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteProfile {
    pub company_code: String,
    pub plant_code: String,
    pub country_code: String,
    pub regulatory_regime: String,
    pub timezone: String,
    pub business_unit: BusinessUnitType,
}

/// 고위험 작업허가(PTW) 및 결재 표준 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PermitStatus {
    Draft,
    Submitted,
    Approved,
    Rejected,
    Closed,
}

impl PermitStatus {
    /// 허용된 상태 전이인지 검증한다.
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Draft, Self::Submitted)
                | (Self::Submitted, Self::Approved)
                | (Self::Submitted, Self::Rejected)
                | (Self::Rejected, Self::Draft)
                | (Self::Approved, Self::Closed)
        )
    }
}

/// 위험성 평가 점수(1~25)에 따른 위험 등급을 산정한다.
pub fn risk_grade(likelihood: i16, severity: i16) -> &'static str {
    let score = likelihood.saturating_mul(severity);
    match score {
        15..=25 => "HIGH",
        8..=14 => "MEDIUM",
        _ => "LOW",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ptw_state_machine_enforces_valid_transitions() {
        assert!(PermitStatus::Draft.can_transition_to(PermitStatus::Submitted));
        assert!(PermitStatus::Submitted.can_transition_to(PermitStatus::Approved));
        assert!(PermitStatus::Approved.can_transition_to(PermitStatus::Closed));
        assert!(!PermitStatus::Draft.can_transition_to(PermitStatus::Approved));
        assert!(!PermitStatus::Closed.can_transition_to(PermitStatus::Draft));
    }

    #[test]
    fn risk_grade_classifies_matrix_scores() {
        assert_eq!(risk_grade(5, 4), "HIGH");
        assert_eq!(risk_grade(3, 3), "MEDIUM");
        assert_eq!(risk_grade(2, 2), "LOW");
    }
}
