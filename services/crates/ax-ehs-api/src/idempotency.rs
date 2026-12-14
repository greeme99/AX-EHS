// STD-ARC-04 쓰기 API Idempotency-Key 헤더 검증 및 중복 요청 방지 캐시 헬퍼다.

use axum::http::{HeaderMap, StatusCode};
use ehs_core::problem::ProblemDetail;
use serde_json::Value;
use sqlx::{PgPool, Row};

/// 요청 헤더에서 Idempotency-Key 값을 추출한다 (1~128자 허용).
pub fn extract_idempotency_key(headers: &HeaderMap) -> Result<Option<String>, ProblemDetail> {
    let Some(raw) = headers.get("Idempotency-Key") else {
        return Ok(None);
    };
    let key = raw
        .to_str()
        .map(str::trim)
        .map_err(|_| ProblemDetail::bad_request("Idempotency-Key must be valid ASCII."))?;
    if key.is_empty() || key.len() > 128 {
        return Err(ProblemDetail::bad_request(
            "Idempotency-Key length must be between 1 and 128.",
        ));
    }
    Ok(Some(key.to_string()))
}

/// 이미 처리된 Idempotency-Key가 있으면 저장된 상태 코드와 JSON 본문을 반환한다.
pub async fn lookup_idempotent_response(
    db: &PgPool,
    key: &str,
) -> Result<Option<(StatusCode, Value)>, ProblemDetail> {
    let row = sqlx::query(
        "SELECT status_code, response_body FROM ehs.idempotency_keys WHERE idempotency_key = $1",
    )
    .bind(key)
    .fetch_optional(db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to lookup idempotency key");
        ProblemDetail::internal()
    })?;

    Ok(row.map(|r| {
        let code: i16 = r.get("status_code");
        let status = StatusCode::from_u16(code as u16).unwrap_or(StatusCode::OK);
        (status, r.get("response_body"))
    }))
}

/// 신규 쓰기 처리 결과를 Idempotency-Key 테이블에 저장한다.
pub async fn store_idempotent_response(
    db: &PgPool,
    key: &str,
    method: &str,
    path: &str,
    status: StatusCode,
    body: &Value,
) -> Result<(), ProblemDetail> {
    sqlx::query(
        "INSERT INTO ehs.idempotency_keys (idempotency_key, http_method, request_path, status_code, response_body)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (idempotency_key) DO NOTHING",
    )
    .bind(key)
    .bind(method)
    .bind(path)
    .bind(status.as_u16() as i16)
    .bind(body)
    .execute(db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to store idempotency response");
        ProblemDetail::internal()
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn extracts_and_validates_idempotency_key_header() {
        let mut h = HeaderMap::new();
        assert_eq!(extract_idempotency_key(&h).unwrap(), None);

        h.insert("Idempotency-Key", HeaderValue::from_static("req-ehs-001"));
        assert_eq!(
            extract_idempotency_key(&h).unwrap(),
            Some("req-ehs-001".to_string())
        );

        h.insert("Idempotency-Key", HeaderValue::from_static("   "));
        assert!(extract_idempotency_key(&h).is_err());
    }
}
