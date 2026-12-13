// 다국가 법정 서식 하드코딩을 배제하기 위한 JSON Schema 기반 동적 서식 검증기를 제공한다.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 동적 서식 템플릿 메타 및 스키마 정의.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormTemplateSpec {
    pub template_code: String,
    pub regime: String,
    pub version: i32,
    pub required_fields: Vec<String>,
}

/// 제출 페이로드가 템플릿 필수 필드를 모두 충족하는지 검증한다.
pub fn validate_submission(spec: &FormTemplateSpec, payload: &Value) -> Result<(), Vec<String>> {
    let Some(obj) = payload.as_object() else {
        return Err(vec!["payload must be a JSON object".to_string()]);
    };

    let mut missing = Vec::new();
    for field in &spec.required_fields {
        match obj.get(field) {
            None | Some(Value::Null) => missing.push(field.clone()),
            Some(Value::String(s)) if s.trim().is_empty() => missing.push(field.clone()),
            _ => {}
        }
    }

    if missing.is_empty() {
        Ok(())
    } else {
        Err(missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_korean_and_global_templates_without_hardcoding() {
        let kr_sapa = FormTemplateSpec {
            template_code: "KR_SAPA_SEMI_ANNUAL".into(),
            regime: "KR_SAPA".into(),
            version: 1,
            required_fields: vec!["plantCode".into(), "inspectorEmpNo".into(), "checkedAt".into()],
        };

        let ok_payload = json!({
            "plantCode": "P01",
            "inspectorEmpNo": "E0001",
            "checkedAt": "2026-12-14"
        });
        assert!(validate_submission(&kr_sapa, &ok_payload).is_ok());

        let bad_payload = json!({ "plantCode": "P01", "inspectorEmpNo": "   " });
        let errs = validate_submission(&kr_sapa, &bad_payload).unwrap_err();
        assert_eq!(errs, vec!["inspectorEmpNo", "checkedAt"]);
    }
}
