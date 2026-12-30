// 국내 3공장 및 해외 4개 제조사업장(중국·베트남·미국·멕시코) 5개국어 경량 다국어 사전이다.

export type EhsLang = "ko" | "en" | "zh" | "vi" | "es";

export const LANG_OPTIONS: Array<{ code: EhsLang; label: string }> = [
  { code: "ko", label: "KO" },
  { code: "en", label: "EN" },
  { code: "zh", label: "ZH" },
  { code: "vi", label: "VI" },
  { code: "es", label: "ES" },
];

export const DICT = {
  ko: {
    tabHome: "EHS 홈",
    tabSafety: "안전·보건",
    tabIncidents: "사고·CAPA",
    tabChemicals: "화학물질·SDS",
    tabEnvironment: "환경·ESG",
    tabMonitoring: "현장 관제·점검",
    tabCompliance: "법령·ISO",
    tabPlaybooks: "플레이북",
    tabManual: "사용설명서",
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
    tabCompliance: "Laws & ISO",
    tabPlaybooks: "Playbooks",
    tabManual: "Manual",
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
  zh: {
    tabHome: "EHS 首页",
    tabSafety: "安全与健康",
    tabIncidents: "事故与CAPA",
    tabChemicals: "化学品与SDS",
    tabEnvironment: "环境与ESG",
    tabMonitoring: "现场监控与点检",
    tabCompliance: "法规与ISO",
    tabPlaybooks: "实操手册",
    tabManual: "使用说明",
    siteAll: "全部工厂 (7)",
    contextTitle: "当前上下文",
    ssoLogin: "SSO 登录",
    homeTitle: "AX-EHS 全球综合看板",
    homeSub: "覆盖7座制造工厂（电池/ESS · 医疗/FPCB · 环保滤芯）的一体化EHS管控",
    liveBadge: "已连接实时数据库 (:4150)",
    previewBadge: "预览模式（需SSO登录）",
    matrixTitle: "全球7座工厂 EHS 法规与事业部矩阵",
    viewAllSites: "查看全部工厂",
    switchContext: "切换工厂",
  },
  vi: {
    tabHome: "Trang chủ EHS",
    tabSafety: "An toàn & Sức khỏe",
    tabIncidents: "Sự cố & CAPA",
    tabChemicals: "Hóa chất & SDS",
    tabEnvironment: "Môi trường & ESG",
    tabMonitoring: "Giám sát & Kiểm tra",
    tabCompliance: "Pháp luật & ISO",
    tabPlaybooks: "Sổ tay",
    tabManual: "Hướng dẫn",
    siteAll: "Tất cả nhà máy (7)",
    contextTitle: "Ngữ cảnh hiện tại",
    ssoLogin: "Đăng nhập SSO",
    homeTitle: "Bảng điều khiển AX-EHS",
    homeSub: "Quản lý EHS hợp nhất cho 7 nhà máy (Pin/ESS · Y tế/FPCB · Lọc nước)",
    liveBadge: "API DB trực tiếp (:4150)",
    previewBadge: "Chế độ xem trước (Cần SSO)",
    matrixTitle: "Ma trận pháp lý EHS 7 nhà máy toàn cầu",
    viewAllSites: "Xem tất cả",
    switchContext: "Chuyển nhà máy",
  },
  es: {
    tabHome: "Inicio EHS",
    tabSafety: "Seguridad y Salud",
    tabIncidents: "Incidentes y CAPA",
    tabChemicals: "Químicos y SDS",
    tabEnvironment: "Ambiente y ESG",
    tabMonitoring: "Monitoreo e Inspección",
    tabCompliance: "Leyes e ISO",
    tabPlaybooks: "Playbooks",
    tabManual: "Manual",
    siteAll: "Todas las plantas (7)",
    contextTitle: "Contexto Activo",
    ssoLogin: "Acceso SSO",
    homeTitle: "Panel Global AX-EHS",
    homeSub: "Control EHS unificado en 7 plantas (Batería/ESS · Médico/FPCB · Filtros)",
    liveBadge: "API BD Activa (:4150)",
    previewBadge: "Modo Vista Previa (Requiere SSO)",
    matrixTitle: "Matriz Regulatoria EHS de 7 Plantas",
    viewAllSites: "Ver Todas",
    switchContext: "Cambiar Planta",
  },
} as const;

export type DictKey = keyof (typeof DICT)["ko"];

export function resolveLang(raw?: string | null): EhsLang {
  const s = raw?.toLowerCase() ?? "";
  if (s.startsWith("en")) return "en";
  if (s.startsWith("zh")) return "zh";
  if (s.startsWith("vi")) return "vi";
  if (s.startsWith("es")) return "es";
  return "ko";
}

export function getStoredLang(): EhsLang {
  if (typeof window === "undefined") return "ko";
  const saved = sessionStorage.getItem("ehs_lang");
  if (saved) return resolveLang(saved);
  return "ko";
}
