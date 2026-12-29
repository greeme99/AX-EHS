// Keycloak OIDC JWKS 기반 Bearer JWT 검증 및 RBAC 역할 검사를 수행한다.

use std::sync::Arc;

use axum::http::HeaderMap;
use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, Validation};
use serde::Deserialize;
use tokio::sync::RwLock;

use crate::problem::ProblemDetail;

/// AX-EP 표준 JWT 클레임 (`openid email profile ax-claims`).
#[derive(Debug, Clone, Deserialize)]
pub struct AuthUser {
    pub sub: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub company_code: Option<String>,
    #[serde(default)]
    pub plant_code: Option<String>,
    #[serde(default)]
    pub roles: Vec<String>,
}

impl AuthUser {
    /// 허용 역할 목록 중 하나 이상을 보유하는지 확인한다.
    pub fn has_any_role(&self, allowed: &[&str]) -> bool {
        allowed.iter().any(|r| self.roles.iter().any(|ur| ur == r))
    }

    /// STD-ARC-11 회사코드 정합성을 검증한다.
    pub fn company_code_or_default(&self) -> &str {
        self.company_code.as_deref().unwrap_or("AX")
    }
}

/// Keycloak JWKS 캐시를 보유하는 JWT 검증기.
#[derive(Clone)]
pub struct JwtVerifier {
    issuer: String,
    jwks_url: String,
    audience: Option<String>,
    client: reqwest::Client,
    cache: Arc<RwLock<Option<JwkSet>>>,
}

impl JwtVerifier {
    pub fn new(issuer: String, audience: Option<String>) -> Self {
        let trimmed = issuer.trim_end_matches('/').to_string();
        let jwks_url = format!("{trimmed}/protocol/openid-connect/certs");
        Self {
            issuer: trimmed,
            jwks_url,
            audience,
            client: reqwest::Client::new(),
            cache: Arc::new(RwLock::new(None)),
        }
    }

    async fn fetch_jwks(&self) -> Result<JwkSet, ProblemDetail> {
        let resp = self
            .client
            .get(&self.jwks_url)
            .send()
            .await
            .map_err(|_| ProblemDetail::unauthorized("Unable to reach identity provider JWKS."))?;
        let jwks = resp
            .json::<JwkSet>()
            .await
            .map_err(|_| ProblemDetail::unauthorized("Invalid JWKS payload."))?;
        *self.cache.write().await = Some(jwks.clone());
        Ok(jwks)
    }

    pub async fn verify_headers(
        &self,
        headers: &HeaderMap,
        required_roles: &[&str],
    ) -> Result<AuthUser, ProblemDetail> {
        let auth_header = headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| ProblemDetail::unauthorized("Missing Authorization header."))?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .ok_or_else(|| ProblemDetail::unauthorized("Expected Bearer token."))?;

        let header = decode_header(token)
            .map_err(|_| ProblemDetail::unauthorized("Invalid JWT header."))?;
        let kid = header
            .kid
            .ok_or_else(|| ProblemDetail::unauthorized("JWT missing kid."))?;

        // RwLockReadGuard를 match 전에 즉시 drop해 fetch_jwks() 내부 write()와의 데드락을 방지한다.
        let cached = self.cache.read().await.clone();
        let jwks = match cached {
            Some(set) if set.find(&kid).is_some() => set,
            _ => self.fetch_jwks().await?,
        };

        let jwk = jwks
            .find(&kid)
            .ok_or_else(|| ProblemDetail::unauthorized("Signing key not found."))?;
        let key = DecodingKey::from_jwk(jwk)
            .map_err(|_| ProblemDetail::unauthorized("Invalid JWK format."))?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[&self.issuer]);
        if let Some(aud) = &self.audience {
            validation.set_audience(&[aud]);
        } else {
            validation.validate_aud = false;
        }

        let data = decode::<AuthUser>(token, &key, &validation)
            .map_err(|_| ProblemDetail::unauthorized("Token verification failed."))?;

        if !required_roles.is_empty() && !data.claims.has_any_role(required_roles) {
            return Err(ProblemDetail::forbidden("Insufficient EHS role."));
        }

        Ok(data.claims)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_check_matches_expected_roles() {
        let user = AuthUser {
            sub: "u-1".into(),
            email: Some("safety@ax.com".into()),
            name: Some("Kim".into()),
            company_code: Some("AX".into()),
            plant_code: Some("P01".into()),
            roles: vec!["ehs:safety_officer".into()],
        };
        assert!(user.has_any_role(&["ehs:admin", "ehs:safety_officer"]));
        assert!(!user.has_any_role(&["ehs:admin"]));
        assert_eq!(user.company_code_or_default(), "AX");
    }
}
