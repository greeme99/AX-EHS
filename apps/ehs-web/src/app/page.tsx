"use client";
// AX-EHS 홈 대시보드로 /analytics/kpi 실 DB 집계와 /sites 7개 제조사업장 드릴다운 매트릭스를 표시한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam } from "@/lib/api";
import { DICT, EhsLang, getStoredLang, resolveLang } from "@/lib/i18n";

interface EhsKpiSummary {
  companyCode: string;
  plantCode?: string | null;
  totalSites: number;
  totalRiskAssessments: number;
  totalIncidents: number;
  seriousIncidents: number;
  openSafetyAlerts: number;
  activeWorkPermits: number;
  regulatedChemicals: number;
  totalWasteKg: number;
  ghgScope1Total: number;
  ghgScope2Total: number;
}

interface SiteRow {
  id: string;
  companyCode: string;
  plantCode: string;
  countryCode: string;
  regulatoryRegime: string;
  timezone: string;
  businessUnit: string;
}

const FALLBACK_KPI: EhsKpiSummary = {
  companyCode: "AX",
  totalSites: 7,
  totalRiskAssessments: 0,
  totalIncidents: 0,
  seriousIncidents: 0,
  openSafetyAlerts: 0,
  activeWorkPermits: 0,
  regulatedChemicals: 0,
  totalWasteKg: 0,
  ghgScope1Total: 0,
  ghgScope2Total: 0,
};

const FALLBACK_SITES: SiteRow[] = [
  { id: "s1", companyCode: "AX", plantCode: "P01", countryCode: "KR", regulatoryRegime: "KR_SAPA", timezone: "Asia/Seoul", businessUnit: "BATTERY_ESS" },
  { id: "s2", companyCode: "AX", plantCode: "P02", countryCode: "KR", regulatoryRegime: "KR_SAPA", timezone: "Asia/Seoul", businessUnit: "MEDICAL_FPCB" },
  { id: "s3", companyCode: "AX", plantCode: "P03", countryCode: "KR", regulatoryRegime: "KR_SAPA", timezone: "Asia/Seoul", businessUnit: "WATER_FILTER" },
  { id: "s4", companyCode: "AX", plantCode: "P04", countryCode: "CN", regulatoryRegime: "CN_EHS", timezone: "Asia/Shanghai", businessUnit: "BATTERY_ESS" },
  { id: "s5", companyCode: "AX", plantCode: "P05", countryCode: "VN", regulatoryRegime: "VN_EHS", timezone: "Asia/Ho_Chi_Minh", businessUnit: "MEDICAL_FPCB" },
  { id: "s6", companyCode: "AX", plantCode: "P06", countryCode: "US", regulatoryRegime: "US_OSHA", timezone: "America/Chicago", businessUnit: "BATTERY_ESS" },
  { id: "s7", companyCode: "AX", plantCode: "P07", countryCode: "MX", regulatoryRegime: "MX_STPS", timezone: "America/Mexico_City", businessUnit: "WATER_FILTER" },
];

export default function EhsHomePage() {
  const [kpi, setKpi] = useState<EhsKpiSummary>(FALLBACK_KPI);
  const [sites, setSites] = useState<SiteRow[]>(FALLBACK_SITES);
  const [live, setLive] = useState(false);
  const [lang, setLang] = useState<EhsLang>("ko");
  const t = DICT[lang];

  const loadDashboard = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const [kpiData, siteData] = await Promise.all([
        ehsFetch<EhsKpiSummary>(`/api/v1/ehs/analytics/kpi${qs}`),
        ehsFetch<SiteRow[]>("/api/v1/ehs/sites"),
      ]);
      setKpi(kpiData);
      if (siteData.length > 0) setSites(siteData);
      setLive(true);
    } catch {
      setLive(false);
    }
  }, []);

  useEffect(() => {
    setLang(getStoredLang());
    void loadDashboard();
    const onSite = () => void loadDashboard();
    const onLang = (ev: Event) => {
      const next = (ev as CustomEvent<string>).detail;
      if (next) setLang(resolveLang(next));
    };
    window.addEventListener("ehs-site-change", onSite);
    window.addEventListener("ehs-lang-change", onLang);
    return () => {
      window.removeEventListener("ehs-site-change", onSite);
      window.removeEventListener("ehs-lang-change", onLang);
    };
  }, [loadDashboard]);

  const selectSite = (plantCode: string) => {
    sessionStorage.setItem("ehs_selected_site", plantCode);
    window.dispatchEvent(new CustomEvent("ehs-site-change", { detail: plantCode }));
  };

  const cards = [
    { title: "운영 사업장", value: `${kpi.totalSites}개소`, sub: "국내 3 · 해외 4 (AX)" },
    { title: "위험성 평가", value: `${kpi.totalRiskAssessments}건`, sub: "공정·설비 기준" },
    {
      title: "사고 / 중대재해",
      value: `${kpi.totalIncidents} / ${kpi.seriousIncidents}건`,
      sub: "CAPA 추적 대상",
    },
    { title: "활성 IoT·AI 경보", value: `${kpi.openSafetyAlerts}건`, sub: "OPEN · ACK 기준" },
    { title: "승인 작업허가(PTW)", value: `${kpi.activeWorkPermits}건`, sub: "고위험 작업" },
    { title: "규제 화학물질", value: `${kpi.regulatedChemicals}종`, sub: "RoHS/REACH SVHC" },
    {
      title: "누적 위탁 폐기물",
      value: `${kpi.totalWasteKg.toLocaleString()} kg`,
      sub: "올바로 인계서 기준",
    },
    {
      title: "온실가스 Scope 1·2",
      value: `${(kpi.ghgScope1Total + kpi.ghgScope2Total).toLocaleString()} tCO2e`,
      sub: `S1 ${kpi.ghgScope1Total} · S2 ${kpi.ghgScope2Total}`,
    },
  ];

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between flex-wrap gap-2">
        <div>
          <h1 className="text-xl font-bold">{t.homeTitle}</h1>
          <p className="text-sm opacity-75 mt-1">{t.homeSub}</p>
        </div>
        <span
          className={`text-xs px-2.5 py-1 rounded font-semibold ${
            live ? "bg-emerald-600 text-white" : "bg-amber-600 text-white"
          }`}
        >
          {live ? t.liveBadge : t.previewBadge}
        </span>
      </div>

      <section className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
        {cards.map((card) => (
          <div
            key={card.title}
            className="p-4 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)]"
          >
            <div className="text-xs font-semibold opacity-70">{card.title}</div>
            <div className="text-2xl font-bold mt-2">{card.value}</div>
            <div className="text-xs opacity-60 mt-1">{card.sub}</div>
          </div>
        ))}
      </section>

      <section className="rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
        <div className="p-3 border-b border-[var(--ax-border)] flex items-center justify-between">
          <span className="text-sm font-bold">{t.matrixTitle}</span>
          <button
            type="button"
            onClick={() => selectSite("ALL")}
            className="text-xs px-2.5 py-1 rounded border border-[var(--ax-border)] font-semibold hover:bg-[var(--ax-surface-alt)]"
          >
            {t.viewAllSites}
          </button>
        </div>
        <table className="w-full text-xs">
          <thead className="bg-[var(--ax-surface-alt)] text-left">
            <tr>
              <th className="p-2.5">사업장</th>
              <th className="p-2.5">국가</th>
              <th className="p-2.5">적용 법규</th>
              <th className="p-2.5">사업부 특화</th>
              <th className="p-2.5">타임존</th>
              <th className="p-2.5">드릴다운</th>
            </tr>
          </thead>
          <tbody>
            {sites.map((s) => (
              <tr key={s.plantCode} className="border-t border-[var(--ax-border)]">
                <td className="p-2.5 font-bold">{s.plantCode}</td>
                <td className="p-2.5">{s.countryCode}</td>
                <td className="p-2.5 font-mono">{s.regulatoryRegime}</td>
                <td className="p-2.5 font-mono">{s.businessUnit}</td>
                <td className="p-2.5 opacity-75">{s.timezone}</td>
                <td className="p-2.5">
                  <button
                    type="button"
                    onClick={() => selectSite(s.plantCode)}
                    className="px-2 py-0.5 rounded bg-[#1976d2] text-white font-semibold"
                  >
                    {t.switchContext}
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </div>
  );
}
