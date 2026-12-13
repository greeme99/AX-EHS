// AX-EHS 공통 DTO, RFC 9457 오류 모델, CloudEvents 및 Keycloak JWT 인증 모듈을 제공한다.

pub mod auth;
pub mod events;
pub mod problem;

use serde::Serialize;

/// AX-EP 표준 성공 응답 래퍼 (camelCase).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponse<T: Serialize> {
    pub success: bool,
    pub data: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<PageMeta>,
}

/// AX-EP 표준 페이징 메타데이터.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageMeta {
    pub page: u32,
    pub size: u32,
    pub total: u64,
}

impl<T: Serialize> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            success: true,
            data,
            meta: None,
        }
    }

    pub fn paged(data: T, page: u32, size: u32, total: u64) -> Self {
        Self {
            success: true,
            data,
            meta: Some(PageMeta { page, size, total }),
        }
    }
}
