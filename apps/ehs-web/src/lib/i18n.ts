// 해외 4개 제조사업장(CN·VN·US·MX) 지원을 위한 경량 KO/EN 다국어 사전 및 언어 상태 훅이다.

export type EhsLang = "ko" | "en";

export const DICT = {
  ko: {
    tabHome: "EHS 홈",
    tabSafety: "안전·보건",
    tabIncidents: "사고·CAPA",
    tabChemicals: "화학물질·SDS",
    tabEnvironment: "환경·ESG",
    tabMonitoring: "현장 관제·점검",
    siteAll: "전 사업장 (7곳)",
    contextTitle: "현재 컨텍스트",
    ssoLogin: "SSO 로그인",
    homeTitle: "AX-EHS 통합 현황판",
    homeSub:
      "국내외 7개 제조사업장(배터리/ESS · 의료기기/FPCB · 수처리 필터) 환경·보건·안전 통합 관제",
    liveBadge: "실 DB API 연동됨 (:4150)",
    previewBadge: "미리보기 모드 (SSO 로그인 필요)",
    matrixTitle: "글로벌 7개 제조사업장 EHS 법규·사업부 매트릭스",
    viewAllSites: "전 사업장 보기",
    switchContext: "컨텍스트 전환",
  },
  en: {
    tabHome: "EHS Home",
    tabSafety: "Safety & Health",
    tabIncidents: "Incidents & CAPA",
    tabChemicals: "Chemicals & SDS",
    tabEnvironment: "Environment & ESG",
    tabMonitoring: "Monitoring & Inspect",
    siteAll: "All Sites (7)",
    contextTitle: "Active Context",
    ssoLogin: "SSO Login",
    homeTitle: "AX-EHS Global Dashboard",
    homeSub:
      "Unified EHS control across 7 global plants (Battery/ESS · Medical/FPCB · Water Filter)",
    liveBadge: "Live DB API (:4150)",
    previewBadge: "Preview Mode (SSO Required)",
    matrixTitle: "Global 7-Plant EHS Regulatory & BU Matrix",
    viewAllSites: "View All Sites",
    switchContext: "Switch Site",
  },
} as const;

export type DictKey = keyof (typeof DICT)["ko"];

export function resolveLang(raw?: string | null): EhsLang {
  return raw?.toLowerCase().startsWith("en") ? "en" : "ko";
}

export function getStoredLang(): EhsLang {
  if (typeof window === "undefined") return "ko";
  const saved = sessionStorage.getItem("ehs_lang");
  if (saved) return resolveLang(saved);
  return "ko";
}
