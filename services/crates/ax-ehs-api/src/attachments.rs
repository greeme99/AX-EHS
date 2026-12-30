// 법정 증적 첨부파일(SDS PDF·현장 사진·도급 서류) 업로드·목록·다운로드 핸들러다.

use std::path::PathBuf;

use axum::{
    extract::{Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::{DateTime, Utc};
use ehs_core::{problem::ProblemDetail, ApiResponse};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;

use crate::AppState;

const MAX_BYTES: usize = 10 * 1024 * 1024; // 10 MiB
const READ_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
    "ehs:inspector",
    "platform:executive",
];
const FIELD_ROLES: &[&str] = &[
    "ehs:admin",
    "ehs:site_manager",
    "ehs:safety_officer",
    "ehs:env_officer",
    "ehs:inspector",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentFilter {
    pub entity_type: String,
    pub entity_id: Uuid,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentRow {
    pub id: Uuid,
    pub company_code: String,
    pub plant_code: String,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub sha256_hex: String,
    pub uploaded_by: String,
    pub created_at: DateTime<Utc>,
}

/// 허용된 MIME 타입인지 검사하고 안전한 확장자를 반환한다.
pub fn allowed_extension(content_type: &str) -> Option<&'static str> {
    match content_type {
        "application/pdf" => Some("pdf"),
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        "image/webp" => Some("webp"),
        "text/csv" => Some("csv"),
        _ => None,
    }
}

/// 경로 구분자와 제어문자를 제거해 안전한 표시 파일명을 만든다.
pub fn sanitize_file_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("attachment");
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != ';')
        .take(200)
        .collect();
    if cleaned.trim().is_empty() {
        "attachment".to_string()
    } else {
        cleaned
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub async fn upload_attachment(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<ApiResponse<AttachmentRow>>), ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, FIELD_ROLES).await?;

    let mut plant_code = String::from("P01");
    let mut entity_type = String::new();
    let mut entity_id: Option<Uuid> = None;
    let mut file_name = String::from("attachment");
    let mut content_type = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ProblemDetail::bad_request("Invalid multipart upload payload."))?
    {
        let name = field.name().unwrap_or_default().to_string();
        match name.as_str() {
            "plantCode" => {
                if let Ok(v) = field.text().await {
                    if !v.trim().is_empty() {
                        plant_code = v.trim().to_string();
                    }
                }
            }
            "entityType" => {
                if let Ok(v) = field.text().await {
                    entity_type = v.trim().to_string();
                }
            }
            "entityId" => {
                if let Ok(v) = field.text().await {
                    entity_id = Uuid::parse_str(v.trim()).ok();
                }
            }
            "file" => {
                if let Some(fname) = field.file_name() {
                    file_name = sanitize_file_name(fname);
                }
                if let Some(ct) = field.content_type() {
                    content_type = ct.to_string();
                }
                let data = field
                    .bytes()
                    .await
                    .map_err(|_| ProblemDetail::bad_request("Failed to read uploaded file."))?;
                if data.is_empty() || data.len() > MAX_BYTES {
                    return Err(ProblemDetail::bad_request(
                        "File size must be between 1 byte and 10 MiB.",
                    ));
                }
                file_bytes = Some(data.to_vec());
            }
            _ => {}
        }
    }

    if !matches!(
        entity_type.as_str(),
        "CHEMICAL_SDS" | "INCIDENT" | "WORK_PERMIT" | "FORM_SUBMISSION" | "ISO_DOC"
    ) {
        return Err(ProblemDetail::bad_request("Unsupported entityType."));
    }
    let Some(entity_id) = entity_id else {
        return Err(ProblemDetail::bad_request("Valid entityId UUID is required."));
    };
    let Some(ext) = allowed_extension(&content_type) else {
        return Err(ProblemDetail::bad_request(
            "Unsupported contentType (allowed: pdf, png, jpeg, webp, csv).",
        ));
    };
    let Some(bytes) = file_bytes else {
        return Err(ProblemDetail::bad_request("Missing file field."));
    };

    let id = Uuid::new_v4();
    let storage_key = format!("{id}.{ext}");
    let dir = PathBuf::from(&state.attachments_dir);
    tokio::fs::create_dir_all(&dir).await.map_err(|e| {
        tracing::error!(error = %e, "failed to create attachments_dir");
        ProblemDetail::internal()
    })?;
    tokio::fs::write(dir.join(&storage_key), &bytes)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "failed to write attachment file");
            ProblemDetail::internal()
        })?;

    let hash = sha256_hex(&bytes);
    let size_bytes = bytes.len() as i64;
    let company = user.company_code_or_default().to_string();

    let created_at: DateTime<Utc> = sqlx::query_scalar(
        "INSERT INTO ehs.attachments
            (id, company_code, plant_code, entity_type, entity_id, file_name, content_type,
             size_bytes, storage_key, sha256_hex, uploaded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING created_at",
    )
    .bind(id)
    .bind(&company)
    .bind(&plant_code)
    .bind(&entity_type)
    .bind(entity_id)
    .bind(&file_name)
    .bind(&content_type)
    .bind(size_bytes)
    .bind(&storage_key)
    .bind(&hash)
    .bind(&user.sub)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to insert attachment row");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(AttachmentRow {
            id,
            company_code: company,
            plant_code,
            entity_type,
            entity_id,
            file_name,
            content_type,
            size_bytes,
            sha256_hex: hash,
            uploaded_by: user.sub,
            created_at,
        })),
    ))
}

pub async fn list_attachments(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<AttachmentFilter>,
) -> Result<Json<ApiResponse<Vec<AttachmentRow>>>, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let rows = sqlx::query(
        "SELECT id, company_code, plant_code, entity_type, entity_id, file_name,
                content_type, size_bytes, sha256_hex, uploaded_by, created_at
         FROM ehs.attachments
         WHERE company_code = $1 AND entity_type = $2 AND entity_id = $3
         ORDER BY created_at DESC",
    )
    .bind(company)
    .bind(&filter.entity_type)
    .bind(filter.entity_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to list attachments");
        ProblemDetail::internal()
    })?;

    let items = rows
        .into_iter()
        .map(|r| AttachmentRow {
            id: r.get("id"),
            company_code: r.get("company_code"),
            plant_code: r.get("plant_code"),
            entity_type: r.get("entity_type"),
            entity_id: r.get("entity_id"),
            file_name: r.get("file_name"),
            content_type: r.get("content_type"),
            size_bytes: r.get("size_bytes"),
            sha256_hex: r.get("sha256_hex"),
            uploaded_by: r.get("uploaded_by"),
            created_at: r.get("created_at"),
        })
        .collect();

    Ok(Json(ApiResponse::ok(items)))
}

pub async fn download_attachment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(attachment_id): Path<Uuid>,
) -> Result<impl IntoResponse, ProblemDetail> {
    let user = state.jwt.verify_headers(&headers, READ_ROLES).await?;
    let company = user.company_code_or_default();

    let row = sqlx::query(
        "SELECT file_name, content_type, storage_key
         FROM ehs.attachments
         WHERE id = $1 AND company_code = $2",
    )
    .bind(attachment_id)
    .bind(company)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to lookup attachment");
        ProblemDetail::internal()
    })?;

    let Some(row) = row else {
        return Err(ProblemDetail::bad_request("Attachment not found."));
    };
    let file_name: String = row.get("file_name");
    let content_type: String = row.get("content_type");
    let storage_key: String = row.get("storage_key");

    let path = PathBuf::from(&state.attachments_dir).join(&storage_key);
    let bytes = tokio::fs::read(&path).await.map_err(|e| {
        tracing::error!(error = %e, %storage_key, "failed to read attachment file");
        ProblemDetail::internal()
    })?;

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", sanitize_file_name(&file_name)),
            ),
        ],
        bytes,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_whitelist_blocks_executables() {
        assert_eq!(allowed_extension("application/pdf"), Some("pdf"));
        assert_eq!(allowed_extension("image/png"), Some("png"));
        assert_eq!(allowed_extension("application/x-sh"), None);
        assert_eq!(allowed_extension("text/html"), None);
    }

    #[test]
    fn sanitize_strips_path_traversal() {
        assert_eq!(sanitize_file_name("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_file_name("sds\"evil;.pdf"), "sdsevil.pdf");
    }
}
