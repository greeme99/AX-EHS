// AX-AMP 부재 위임 조회 API 어댑터로 AMP 장애 시 원래 승인자로 안전 폴백한다 (AMP DB 직접 조회 금지).

use std::time::Duration;

use axum::{
    extract::{Query, State},
    http::HeaderMap,
    Json,
};
use chrono::Utc;
use ehs_core::{problem::ProblemDetail, ApiResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::AppState;

const READ_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
    "ehs:inspector",
    "platform:executive",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelegateQuery {
    pub emp_no: String,
    pub date: Option<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DelegateResolution {
    pub original_emp_no: String,
    pub effective_approver_emp_no: String,
    pub delegated: bool,
    pub amp_fallback: bool,
}

/// AMP 위임 API JSON 응답에서 대리 승인자 사번을 추출한다.
pub fn parse_delegate_emp_no(body: &Value) -> Option<String> {
    body.get("data")
        .and_then(|d| d.get("delegateEmpNo").or_else(|| d.get("delegate_emp_no")))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// AX-AMP 부재 위임 API를 조회하되 타임아웃(2초) 또는 비-2xx 시 원 승인자로 폴백한다.
pub async fn resolve_approver(
    http: &reqwest::Client,
    amp_base_url: &str,
    bearer_auth: Option<&str>,
    emp_no: &str,
    date: &str,
) -> DelegateResolution {
    let url = format!(
        "{}/api/v1/amp/workflows/delegations?empNo={}&date={}",
        amp_base_url.trim_end_matches('/'),
        emp_no,
        date
    );
    let mut req = http.get(&url).timeout(Duration::from_secs(2));
    if let Some(auth) = bearer_auth {
        req = req.header(axum::http::header::AUTHORIZATION, auth);
    }

    match req.send().await {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(json) = resp.json::<Value>().await {
                if let Some(delegate) = parse_delegate_emp_no(&json) {
                    return DelegateResolution {
                        original_emp_no: emp_no.to_string(),
                        effective_approver_emp_no: delegate,
                        delegated: true,
                        amp_fallback: false,
                    };
                }
            }
            DelegateResolution {
                original_emp_no: emp_no.to_string(),
                effective_approver_emp_no: emp_no.to_string(),
                delegated: false,
                amp_fallback: false,
            }
        }
        _ => DelegateResolution {
            original_emp_no: emp_no.to_string(),
            effective_approver_emp_no: emp_no.to_string(),
            delegated: false,
            amp_fallback: true,
        },
    }
}

pub async fn get_approver_delegate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<DelegateQuery>,
) -> Result<Json<ApiResponse<DelegateResolution>>, ProblemDetail> {
    state.jwt.verify_headers(&headers, READ_ROLES).await?;
    if q.emp_no.trim().is_empty() {
        return Err(ProblemDetail::bad_request("empNo is required."));
    }
    let date = q
        .date
        .unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());
    let auth = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let res = resolve_approver(&state.http, &state.amp_base_url, auth, q.emp_no.trim(), &date).await;
    Ok(Json(ApiResponse::ok(res)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extracts_delegate_emp_no_or_none() {
        assert_eq!(
            parse_delegate_emp_no(&json!({"success": true, "data": {"delegateEmpNo": "EMP-009"}})),
            Some("EMP-009".to_string())
        );
        assert_eq!(
            parse_delegate_emp_no(&json!({"success": true, "data": {"delegateEmpNo": ""}})),
            None
        );
        assert_eq!(parse_delegate_emp_no(&json!({"data": null})), None);
    }
}
