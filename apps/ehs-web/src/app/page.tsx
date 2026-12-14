"use client";
// AX-EHS 홈 대시보드로 /api/v1/ehs/analytics/kpi 실 DB 집계를 표시한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam } from "@/lib/api";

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

export default function EhsHomePage() {
  const [kpi, setKpi] = useState<EhsKpiSummary>(FALLBACK_KPI);
  const [live, setLive] = useState(false);

  const loadKpi = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const data = await ehsFetch<EhsKpiSummary>(`/api/v1/ehs/analytics/kpi${qs}`);
      setKpi(data);
      setLive(true);
    } catch {
      setLive(false);
    }
  }, []);

  useEffect(() => {
    void loadKpi();
    const onSite = () => void loadKpi();
    window.addEventListener("ehs-site-change", onSite);
    return () => window.removeEventListener("ehs-site-change", onSite);
  }, [loadKpi]);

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
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-bold">AX-EHS 통합 현황판</h1>
          <p className="text-sm opacity-75 mt-1">
            국내외 7개 제조사업장(배터리/ESS · 의료기기/FPCB · 수처리 필터) 환경·보건·안전 통합 관제
          </p>
        </div>
        <span
          className={`text-xs px-2.5 py-1 rounded font-semibold ${
            live ? "bg-emerald-600 text-white" : "bg-amber-600 text-white"
          }`}
        >
          {live ? "실 DB API 연동됨 (:4150)" : "미리보기 모드 (SSO 로그인 필요)"}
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
    </div>
  );
}
