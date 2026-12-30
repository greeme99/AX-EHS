// 위험성평가 8단계 상태머신, 서버 강제 가드, 사업장 기준표 점수 계산, 사용자 승인 역할 제안 로직이다.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskLevelRule {
    pub max_score: i32,
    pub level: String,
    pub action_required: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskCriteria {
    pub site_code: String,
    pub freq_min: i32,
    pub freq_max: i32,
    pub sev_min: i32,
    pub sev_max: i32,
    pub levels: Vec<RiskLevelRule>,
    pub retention_years: u32,
}

/// AI 점수를 신뢰하지 않고 사업장 기준표로 위험성 점수·등급·조치필요 여부를 재계산한다.
pub fn compute_risk_level(crit: &RiskCriteria, freq: i32, sev: i32) -> Result<(i32, String, bool), String> {
    if freq < crit.freq_min || freq > crit.freq_max {
        return Err(format!("FREQ_RANGE:{freq}"));
    }
    if sev < crit.sev_min || sev > crit.sev_max {
        return Err(format!("SEV_RANGE:{sev}"));
    }
    let score = freq * sev;
    let mut rules = crit.levels.clone();
    rules.sort_by_key(|r| r.max_score);
    for rule in rules {
        if score <= rule.max_score {
            return Ok((score, rule.level, rule.action_required));
        }
    }
    Ok((score, "HIGH".to_string(), true))
}

/// 허용된 위험성평가 상태 전이인지 확인한다.
pub fn is_transition_allowed(from: &str, to: &str) -> bool {
    if to == "CANCELLED" && from != "CLOSED" && from != "CANCELLED" {
        return true;
    }
    matches!(
        (from, to),
        ("DRAFT", "PARTICIPATION")
            | ("PARTICIPATION", "ASSESSED")
            | ("ASSESSED", "ACTION_PLANNED")
            | ("ACTION_PLANNED", "ACTION_DONE")
            | ("ACTION_DONE", "VERIFIED")
            | ("VERIFIED", "ACTION_PLANNED")
            | ("VERIFIED", "APPROVED")
            | ("APPROVED", "CLOSED")
    )
}

fn has_worker_participation(participation: &[Value], step: &str) -> bool {
    participation.iter().any(|p| {
        p.get("step").and_then(Value::as_str) == Some(step)
            && p.get("kind").and_then(Value::as_str) == Some("WORKER")
    })
}

fn str_present(item: &Value, key: &str) -> bool {
    item.get(key)
        .and_then(Value::as_str)
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
}

/// 상태 전이 시 서버에서 강제하는 가드를 검증해 실패 사유 목록을 반환한다.
pub fn check_risk_guards(
    to: &str,
    items: &[Value],
    participation: &[Value],
    author_emp_no: &str,
    actor_emp_no: &str,
    shared_at_present: bool,
    crit: &RiskCriteria,
) -> Vec<String> {
    let mut errs = Vec::new();
    match to {
        "PARTICIPATION" => {
            if items.is_empty() {
                errs.push("항목이 없습니다.".to_string());
            }
            let pending_ai = items.iter().any(|i| {
                i.get("source").and_then(Value::as_str) == Some("AI")
                    && i.get("review").and_then(Value::as_str) == Some("PENDING")
            });
            if pending_ai {
                errs.push("검토하지 않은 AI 제안(review=PENDING)이 있습니다.".to_string());
            }
        }
        "ASSESSED" => {
            for step in ["IDENTIFY", "DECIDE", "PLAN"] {
                if !has_worker_participation(participation, step) {
                    errs.push(format!("근로자 참여 기록 없음: {step}"));
                }
            }
            for item in items {
                let id = item.get("itemId").and_then(Value::as_str).unwrap_or("?");
                let f = item.get("frequency").and_then(Value::as_i64);
                let s = item.get("severity").and_then(Value::as_i64);
                match (f, s) {
                    (Some(f), Some(s)) => {
                        if compute_risk_level(crit, f as i32, s as i32).is_err() {
                            errs.push(format!("위험성 척도 범위 오류: {id}"));
                        }
                    }
                    _ => errs.push(format!("위험성 미계산: {id}")),
                }
            }
        }
        "ACTION_PLANNED" => {
            for item in items {
                let id = item.get("itemId").and_then(Value::as_str).unwrap_or("?");
                let f = item.get("frequency").and_then(Value::as_i64).unwrap_or(0) as i32;
                let s = item.get("severity").and_then(Value::as_i64).unwrap_or(0) as i32;
                let need = compute_risk_level(crit, f, s).map(|(_, _, a)| a).unwrap_or(true);
                if need
                    && (!str_present(item, "countermeasure")
                        || !str_present(item, "ownerEmpNo")
                        || !str_present(item, "dueDate"))
                {
                    errs.push(format!("대책/담당자/기한 누락: {id}"));
                }
            }
        }
        "ACTION_DONE" => {
            for item in items {
                let id = item.get("itemId").and_then(Value::as_str).unwrap_or("?");
                let f = item.get("frequency").and_then(Value::as_i64).unwrap_or(0) as i32;
                let s = item.get("severity").and_then(Value::as_i64).unwrap_or(0) as i32;
                let need = compute_risk_level(crit, f, s).map(|(_, _, a)| a).unwrap_or(true);
                if need
                    && (item.get("actionState").and_then(Value::as_str) != Some("DONE")
                        || !str_present(item, "evidenceRef"))
                {
                    errs.push(format!("조치/증빙 미완료: {id}"));
                }
            }
        }
        "VERIFIED" => {
            if !has_worker_participation(participation, "VERIFY") {
                errs.push("이행 후 확인 단계(VERIFY) 근로자 참여 기록 없음".to_string());
            }
            for item in items {
                let id = item.get("itemId").and_then(Value::as_str).unwrap_or("?");
                let rf = item.get("residualFrequency").and_then(Value::as_i64);
                let rs = item.get("residualSeverity").and_then(Value::as_i64);
                match (rf, rs) {
                    (Some(rf), Some(rs)) => {
                        match compute_risk_level(crit, rf as i32, rs as i32) {
                            Ok((_, _, true)) => errs.push(format!("잔여 위험 허용 불가: {id}")),
                            Err(_) => errs.push(format!("잔여 위험 척도 오류: {id}")),
                            Ok((_, _, false)) => {}
                        }
                    }
                    _ => {
                        let f = item.get("frequency").and_then(Value::as_i64).unwrap_or(0) as i32;
                        let s = item.get("severity").and_then(Value::as_i64).unwrap_or(0) as i32;
                        if compute_risk_level(crit, f, s).map(|(_, _, a)| a).unwrap_or(true) {
                            errs.push(format!("잔여 위험성 미입력: {id}"));
                        }
                    }
                }
            }
        }
        "APPROVED" => {
            if !author_emp_no.is_empty() && author_emp_no == actor_emp_no {
                errs.push("작성자와 승인자는 같을 수 없습니다.".to_string());
            }
        }
        "CLOSED" if !shared_at_present => {
            errs.push("근로자 결과 공유 기록(sharedAt)이 없습니다.".to_string());
        }
        _ => {}
    }
    errs
}

/// ERP 부서/직책 기반 제안 역할(자동 부여 금지, 승인자가 최종 확정).
pub fn suggest_role(site_code: &str, dept: &str, job_title: &str) -> &'static str {
    let is_ehs = dept.contains("안전") || dept.contains("보건") || dept.contains("환경") || dept.to_ascii_uppercase().contains("EHS");
    if site_code == "P01" && is_ehs {
        "ehs:admin"
    } else if is_ehs {
        "ehs:site_manager"
    } else if job_title.contains("팀장") || job_title.contains("공장장") || job_title.contains("파트장") {
        "ehs:safety_officer"
    } else {
        "ehs:inspector"
    }
}

/// QR 토큰 포맷을 검증한다(영숫자/_/- 16~40자).
pub fn is_valid_qr_token(token: &str) -> bool {
    let len = token.len();
    (16..=40).contains(&len)
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_crit() -> RiskCriteria {
        RiskCriteria {
            site_code: "P01".to_string(),
            freq_min: 1,
            freq_max: 5,
            sev_min: 1,
            sev_max: 5,
            levels: vec![
                RiskLevelRule { max_score: 6, level: "ACCEPTABLE".to_string(), action_required: false },
                RiskLevelRule { max_score: 14, level: "MODERATE".to_string(), action_required: true },
                RiskLevelRule { max_score: 25, level: "HIGH".to_string(), action_required: true },
            ],
            retention_years: 3,
        }
    }

    #[test]
    fn guards_block_unreviewed_ai_missing_worker_and_self_approval() {
        let crit = sample_crit();
        let ai_pending = vec![json!({ "itemId": "AI-1", "source": "AI", "review": "PENDING", "frequency": 3, "severity": 3 })];
        assert!(!check_risk_guards("PARTICIPATION", &ai_pending, &[], "E1", "E1", false, &crit).is_empty());

        let reviewed = vec![json!({ "itemId": "AI-1", "source": "AI", "review": "ACCEPTED", "frequency": 3, "severity": 3 })];
        assert!(check_risk_guards("PARTICIPATION", &reviewed, &[], "E1", "E1", false, &crit).is_empty());

        // 참여 기록 없이 ASSESSED 차단
        assert_eq!(check_risk_guards("ASSESSED", &reviewed, &[], "E1", "E1", false, &crit).len(), 3);

        // 작성자 == 승인자 차단
        assert!(!check_risk_guards("APPROVED", &reviewed, &[], "E1", "E1", false, &crit).is_empty());
        assert!(check_risk_guards("APPROVED", &reviewed, &[], "E1", "E2", false, &crit).is_empty());

        // sharedAt 없이 CLOSED 차단
        assert!(!check_risk_guards("CLOSED", &reviewed, &[], "E1", "E2", false, &crit).is_empty());
        assert!(check_risk_guards("CLOSED", &reviewed, &[], "E1", "E2", true, &crit).is_empty());
    }

    #[test]
    fn qr_token_validation_and_role_suggestion_work() {
        assert!(is_valid_qr_token("a1b2c3d4e5f6g7h8i9j0"));
        assert!(!is_valid_qr_token("short"));
        assert!(!is_valid_qr_token("../etc/passwd123456"));

        assert_eq!(suggest_role("P01", "안전환경팀", "담당"), "ehs:admin");
        assert_eq!(suggest_role("P02", "EHS팀", "과장"), "ehs:site_manager");
        assert_eq!(suggest_role("P02", "생산팀", "사원"), "ehs:inspector");
    }
}
