// 플레이북 따라 하기 진도를 로그인 계정에 저장한다. 바뀐 사례만 받는다.
use std::collections::HashMap;

use axum::{extract::State, http::HeaderMap, Json};
use ehs_core::{problem::ProblemDetail, ApiResponse};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::AppState;

#[derive(Deserialize)]
pub struct Patch {
    cases: HashMap<String, Vec<u8>>,
}

pub async fn get(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, &[]).await?;
    let row: Option<Value> = sqlx::query_scalar("SELECT progress FROM ehs.playbook_progress WHERE user_sub = $1")
        .bind(&user.sub)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "load playbook progress");
            ProblemDetail::internal()
        })?;
    Ok(Json(ApiResponse::ok(json!({ "progress": row.unwrap_or_else(|| json!({})) }))))
}

pub async fn patch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<Patch>,
) -> Result<Json<ApiResponse<Value>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, &[]).await?;
    if !valid(&req.cases) {
        return Err(ProblemDetail::bad_request("invalid playbook progress"));
    }
    let row: Value = sqlx::query_scalar("INSERT INTO ehs.playbook_progress AS t (user_sub, progress) VALUES ($1, (SELECT coalesce(jsonb_object_agg(key, value), '{}'::jsonb) FROM jsonb_each($2::jsonb) WHERE value <> '[]'::jsonb)) ON CONFLICT (user_sub) DO UPDATE SET progress = (SELECT coalesce(jsonb_object_agg(key, value), '{}'::jsonb) FROM jsonb_each(t.progress || $2::jsonb) WHERE value <> '[]'::jsonb), updated_at = now() RETURNING progress")
        .bind(&user.sub)
        .bind(json!(req.cases))
        .fetch_one(&state.db)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "save playbook progress");
            ProblemDetail::internal()
        })?;
    Ok(Json(ApiResponse::ok(json!({ "progress": row }))))
}

/// 사례 ID와 항목 번호만 받는다.
fn valid(cases: &HashMap<String, Vec<u8>>) -> bool {
    cases.len() <= 500
        && cases.iter().all(|(id, items)| {
            (1..=20).contains(&id.len())
                && id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
                && items.len() <= 100
                && items.iter().all(|i| *i < 100)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_ids_and_items() {
        let one = |id: &str, item: u8| HashMap::from([(id.to_string(), vec![item])]);
        assert!(valid(&one("PB-01", 0)));
        assert!(!valid(&one("pb'; --", 0)));
        assert!(!valid(&one("PB-01", 100)));
    }
}
