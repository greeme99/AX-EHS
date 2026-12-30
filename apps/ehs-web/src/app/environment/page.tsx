"use client";
// AX-EHS 환경·ESG 탭으로 폐기물 인계서, JSON 동적 법정 서식 제출, 온실가스·배출 및 EIS KPI 발행을 실 API와 연동한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam } from "@/lib/api";
import { downloadCsv } from "@/lib/csv";
import { EsgAuditBar } from "@/components/BenchmarkPanels";

interface WasteItem {
  id: string;
  plantCode: string;
  wasteCode: string;
  wasteName: string;
  quantityKg: number;
  vendorPartnerCode: string;
  allbaroSlipNo?: string | null;
  disposedAt: string;
}

interface TemplateItem {
  templateCode: string;
  regime: string;
  version: number;
  schemaJson: { title?: string; required?: string[] };
}

interface EmissionItem {
  id: string;
  plantCode: string;
  category: "AIR" | "WATER" | "GHG_SCOPE1" | "GHG_SCOPE2";
  metricName: string;
  measuredValue: number;
  unit: string;
  recordedMonth: string;
}

interface SubmissionItem {
  id: string;
  plantCode: string;
  templateCode: string;
  templateVersion: number;
  approvalStatus: "SUBMITTED" | "APPROVED" | "REJECTED";
  submittedBy: string;
  createdAt: string;
}

const FALLBACK_TEMPLATES: TemplateItem[] = [
  {
    templateCode: "KR_SAPA_OBLIGATION",
    regime: "KR_SAPA",
    version: 1,
    schemaJson: {
      title: "중대재해처벌법 반기 의무이행 점검표",
      required: ["plantCode", "inspectorEmpNo", "checkedAt", "budgetExecuted"],
    },
  },
  {
    templateCode: "GLOBAL_OSHA_INSPECTION",
    regime: "US_OSHA",
    version: 1,
    schemaJson: {
      title: "Global Site Safety Walk Checklist",
      required: ["plantCode", "inspectorEmpNo", "zone", "result"],
    },
  },
];

const FALLBACK_WASTE: WasteItem[] = [
  {
    id: "w-1",
    plantCode: "P03",
    wasteCode: "01-02-01",
    wasteName: "폐수처리 오니 (수처리 필터 공정)",
    quantityKg: 420.5,
    vendorPartnerCode: "PT-00012",
    allbaroSlipNo: "AB-20261214-001",
    disposedAt: "2026-12-14",
  },
];

const FALLBACK_EMISSIONS: EmissionItem[] = [
  {
    id: "em-1",
    plantCode: "P01",
    category: "GHG_SCOPE2",
    metricName: "전력 사용 온실가스",
    measuredValue: 128.4,
    unit: "tCO2e",
    recordedMonth: "2026-12",
  },
];

export default function EnvironmentPage() {
  const [tab, setTab] = useState<"waste" | "forms" | "esg">("waste");
  const [manifests, setManifests] = useState<WasteItem[]>(FALLBACK_WASTE);
  const [templates, setTemplates] = useState<TemplateItem[]>(FALLBACK_TEMPLATES);
  const [submissions, setSubmissions] = useState<SubmissionItem[]>([]);
  const [emissions, setEmissions] = useState<EmissionItem[]>(FALLBACK_EMISSIONS);

  const [selectedCode, setSelectedCode] = useState(FALLBACK_TEMPLATES[0].templateCode);
  const [formValues, setFormValues] = useState<Record<string, string>>({});
  const [formNotice, setFormNotice] = useState<string | null>(null);

  const [wasteName, setWasteName] = useState("");
  const [quantityKg, setQuantityKg] = useState(100);
  const [allbaroSlipNo, setAllbaroSlipNo] = useState("");

  const [category, setCategory] = useState<EmissionItem["category"]>("GHG_SCOPE2");
  const [metricName, setMetricName] = useState("");
  const [measuredValue, setMeasuredValue] = useState(10);
  const [recordedMonth, setRecordedMonth] = useState("2026-12");
  const [kpiNotice, setKpiNotice] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const [wList, tList, eList, sList] = await Promise.all([
        ehsFetch<WasteItem[]>(`/api/v1/ehs/waste-manifests${qs}`),
        ehsFetch<TemplateItem[]>("/api/v1/ehs/form-templates"),
        ehsFetch<EmissionItem[]>(`/api/v1/ehs/emissions${qs}`),
        ehsFetch<SubmissionItem[]>(`/api/v1/ehs/form-submissions${qs}`),
      ]);
      setManifests(wList);
      setEmissions(eList);
      setSubmissions(sList);
      if (tList.length > 0) {
        setTemplates(tList);
        setSelectedCode(tList[0].templateCode);
      }
    } catch {
      // 미인증·오프라인 시 폴백 유지
    }
  }, []);

  useEffect(() => {
    void loadData();
    const onSite = () => void loadData();
    window.addEventListener("ehs-site-change", onSite);
    return () => window.removeEventListener("ehs-site-change", onSite);
  }, [loadData]);

  const activeTemplate =
    templates.find((t) => t.templateCode === selectedCode) ?? templates[0];

  const addManifest = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!wasteName.trim() || quantityKg <= 0) return;
    const plantCode = getActivePlantParam() ?? window.AX_USER?.plantCode ?? "P03";
    const disposedAt = new Date().toISOString().slice(0, 10);
    try {
      const created = await ehsFetch<WasteItem>("/api/v1/ehs/waste-manifests", {
        method: "POST",
        body: JSON.stringify({
          plantCode,
          wasteCode: "01-02-99",
          wasteName: wasteName.trim(),
          quantityKg,
          vendorPartnerCode: "PT-00012",
          allbaroSlipNo: allbaroSlipNo.trim() || null,
          disposedAt,
        }),
      });
      setManifests((prev) => [created, ...prev]);
    } catch {
      setManifests((prev) => [
        {
          id: `w-${Date.now()}`,
          plantCode,
          wasteCode: "01-02-99",
          wasteName: wasteName.trim(),
          quantityKg,
          vendorPartnerCode: "PT-00012",
          allbaroSlipNo: allbaroSlipNo.trim() || "PENDING",
          disposedAt,
        },
        ...prev,
      ]);
    }
    setWasteName("");
    setAllbaroSlipNo("");
  };

  const handleSubmitForm = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormNotice(null);
    const plantCode = getActivePlantParam() ?? window.AX_USER?.plantCode ?? "P01";
    try {
      await ehsFetch("/api/v1/ehs/form-submissions", {
        method: "POST",
        body: JSON.stringify({
          plantCode,
          templateCode: activeTemplate.templateCode,
          templateVersion: activeTemplate.version,
          payloadJson: { plantCode, ...formValues },
        }),
      });
      setFormNotice("동적 법정 서식이 검증 및 제출되었습니다.");
      setFormValues({});
      void loadData();
    } catch (err: unknown) {
      setFormNotice(
        err instanceof Error ? err.message : "제출 실패 (SSO 로그인 상태를 확인하세요)"
      );
    }
  };

  const reviewSubmission = async (
    id: string,
    decision: "APPROVED" | "REJECTED"
  ) => {
    try {
      await ehsFetch(`/api/v1/ehs/form-submissions/${id}/review`, {
        method: "POST",
        body: JSON.stringify({ decision }),
      });
    } catch {
      // 폴백 상태 갱신 허용
    }
    setSubmissions((prev) =>
      prev.map((s) => (s.id === id ? { ...s, approvalStatus: decision } : s))
    );
  };

  const addEmission = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!metricName.trim()) return;
    const plantCode = getActivePlantParam() ?? window.AX_USER?.plantCode ?? "P01";
    const unit = category.startsWith("GHG") ? "tCO2e" : "mg/L";
    try {
      const created = await ehsFetch<EmissionItem>("/api/v1/ehs/emissions", {
        method: "POST",
        body: JSON.stringify({
          plantCode,
          category,
          metricName: metricName.trim(),
          measuredValue,
          unit,
          recordedMonth,
        }),
      });
      setEmissions((prev) => [created, ...prev]);
    } catch {
      setEmissions((prev) => [
        {
          id: `em-${Date.now()}`,
          plantCode,
          category,
          metricName: metricName.trim(),
          measuredValue,
          unit,
          recordedMonth,
        },
        ...prev,
      ]);
    }
    setMetricName("");
  };

  const publishEisKpi = async () => {
    setKpiNotice(null);
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      await ehsFetch(`/api/v1/ehs/analytics/kpi/publish${qs}`, { method: "POST" });
      setKpiNotice("EIS KPI 이벤트(com.ax.ehs.kpi.aggregated.v1)가 Outbox에 발행되었습니다.");
    } catch (err: unknown) {
      setKpiNotice(
        err instanceof Error ? err.message : "발행 실패 (ehs:admin 권한 필요)"
      );
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between flex-wrap gap-2">
        <div>
          <h1 className="text-xl font-bold">환경·폐기물 및 ESG·동적 서식</h1>
          <p className="text-xs opacity-70 mt-1">
            폐기물 인계서(올바로), JSON Schema 동적 서식 제출, 온실가스(Scope 1·2)·EIS KPI 발행
          </p>
        </div>
        <div className="flex gap-2">
          <button
            type="button"
            onClick={() => setTab("waste")}
            className={`px-3 py-1.5 rounded text-xs font-bold ${
              tab === "waste" ? "bg-[#1976d2] text-white" : "border border-[var(--ax-border)]"
            }`}
          >
            폐기물 인계서 ({manifests.length})
          </button>
          <button
            type="button"
            onClick={() => setTab("forms")}
            className={`px-3 py-1.5 rounded text-xs font-bold ${
              tab === "forms" ? "bg-[#1976d2] text-white" : "border border-[var(--ax-border)]"
            }`}
          >
            동적 법정 서식 ({templates.length})
          </button>
          <button
            type="button"
            onClick={() => setTab("esg")}
            className={`px-3 py-1.5 rounded text-xs font-bold ${
              tab === "esg" ? "bg-[#1976d2] text-white" : "border border-[var(--ax-border)]"
            }`}
          >
            온실가스·배출 ESG ({emissions.length})
          </button>
        </div>
      </div>

      {tab === "waste" ? (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
          <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
            <table className="w-full text-xs">
              <thead className="bg-[var(--ax-surface-alt)] text-left">
                <tr>
                  <th className="p-2.5">사업장</th>
                  <th className="p-2.5">폐기물명</th>
                  <th className="p-2.5">수량(kg)</th>
                  <th className="p-2.5">올바로 인계번호</th>
                  <th className="p-2.5">배출일</th>
                </tr>
              </thead>
              <tbody>
                {manifests.map((m) => (
                  <tr key={m.id} className="border-t border-[var(--ax-border)]">
                    <td className="p-2.5 font-semibold">{m.plantCode}</td>
                    <td className="p-2.5">{m.wasteName}</td>
                    <td className="p-2.5">{m.quantityKg.toLocaleString()}</td>
                    <td className="p-2.5 font-mono">{m.allbaroSlipNo ?? "-"}</td>
                    <td className="p-2.5">{m.disposedAt}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <form
            onSubmit={addManifest}
            className="p-4 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-3"
          >
            <h2 className="text-sm font-bold">폐기물 인계서 발행</h2>
            <input
              value={wasteName}
              onChange={(e) => setWasteName(e.target.value)}
              placeholder="폐기물 명칭"
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <input
              type="number"
              min={1}
              value={quantityKg}
              onChange={(e) => setQuantityKg(Number(e.target.value))}
              placeholder="수량 (kg)"
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <input
              value={allbaroSlipNo}
              onChange={(e) => setAllbaroSlipNo(e.target.value)}
              placeholder="올바로 인계번호 (선택)"
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <button
              type="submit"
              className="w-full py-2 rounded bg-[#1976d2] text-white text-xs font-bold"
            >
              인계서 등록
            </button>
          </form>
        </div>
      ) : tab === "forms" ? (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
          <div className="rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-3 space-y-1.5">
            {templates.map((t) => (
              <button
                key={t.templateCode}
                type="button"
                onClick={() => {
                  setSelectedCode(t.templateCode);
                  setFormValues({});
                  setFormNotice(null);
                }}
                className={`w-full text-left p-2.5 rounded text-xs ${
                  selectedCode === t.templateCode
                    ? "bg-[#1976d2] text-white font-bold"
                    : "hover:bg-[var(--ax-surface-alt)]"
                }`}
              >
                <div>{t.schemaJson.title ?? t.templateCode}</div>
                <div className="opacity-70 text-[11px]">
                  {t.templateCode} · {t.regime}
                </div>
              </button>
            ))}
          </div>

          <form
            onSubmit={handleSubmitForm}
            className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-5 space-y-3"
          >
            <h2 className="text-sm font-bold">
              {activeTemplate.schemaJson.title ?? activeTemplate.templateCode}
            </h2>
            <div className="text-xs opacity-70">
              템플릿 코드 {activeTemplate.templateCode} · 적용 법규 {activeTemplate.regime}
            </div>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-2">
              {(activeTemplate.schemaJson.required ?? []).map((field) => (
                <label key={field} className="text-xs space-y-1">
                  <span className="font-mono font-semibold">{field} *</span>
                  <input
                    value={formValues[field] ?? ""}
                    onChange={(e) =>
                      setFormValues((prev) => ({ ...prev, [field]: e.target.value }))
                    }
                    placeholder={`${field} 입력`}
                    className="w-full p-2 rounded border border-[var(--ax-border)] bg-transparent"
                  />
                </label>
              ))}
            </div>
            {formNotice ? <p className="text-xs font-semibold text-[#1976d2]">{formNotice}</p> : null}
            <button
              type="submit"
              className="px-4 py-2 rounded bg-[#1976d2] text-white text-xs font-bold"
            >
              동적 서식 검증 및 제출
            </button>

            <div className="pt-4 border-t border-[var(--ax-border)] space-y-2">
              <div className="text-xs font-bold">제출 이력 ({submissions.length}건)</div>
              {submissions.length === 0 ? (
                <div className="text-xs opacity-65">제출된 동적 서식 이력이 없습니다.</div>
              ) : (
                <table className="w-full text-xs">
                  <thead className="bg-[var(--ax-surface-alt)] text-left">
                    <tr>
                      <th className="p-2">사업장</th>
                      <th className="p-2">서식 코드</th>
                      <th className="p-2">상태</th>
                      <th className="p-2">검토</th>
                    </tr>
                  </thead>
                  <tbody>
                    {submissions.map((s) => (
                      <tr key={s.id} className="border-t border-[var(--ax-border)]">
                        <td className="p-2 font-semibold">{s.plantCode}</td>
                        <td className="p-2 font-mono">{s.templateCode}</td>
                        <td className="p-2 font-bold">{s.approvalStatus}</td>
                        <td className="p-2 space-x-1">
                          {s.approvalStatus === "SUBMITTED" ? (
                            <>
                              <button
                                type="button"
                                onClick={() => void reviewSubmission(s.id, "APPROVED")}
                                className="px-2 py-0.5 rounded bg-emerald-600 text-white font-semibold"
                              >
                                승인
                              </button>
                              <button
                                type="button"
                                onClick={() => void reviewSubmission(s.id, "REJECTED")}
                                className="px-2 py-0.5 rounded bg-red-600 text-white font-semibold"
                              >
                                반려
                              </button>
                            </>
                          ) : null}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          </form>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
          <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
            <div className="p-3 border-b border-[var(--ax-border)] flex items-center justify-between gap-2">
              <span className="text-sm font-bold">대기·수질·온실가스(Scope 1·2) 배출 실적</span>
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() =>
                    downloadCsv(
                      "ax-ehs-esg-emissions.csv",
                      ["사업장", "구분", "지표명", "측정값", "단위", "기준월"],
                      emissions.map((e) => [
                        e.plantCode,
                        e.category,
                        e.metricName,
                        e.measuredValue,
                        e.unit,
                        e.recordedMonth,
                      ])
                    )
                  }
                  className="px-3 py-1 rounded border border-[var(--ax-border)] text-xs font-bold"
                >
                  CSV 내보내기
                </button>
                <button
                  type="button"
                  onClick={() => void publishEisKpi()}
                  className="px-3 py-1 rounded bg-emerald-600 text-white text-xs font-bold"
                >
                  EIS KPI 이벤트 발행
                </button>
              </div>
            </div>
            {kpiNotice ? (
              <div className="px-3 py-2 text-xs bg-[var(--ax-surface-alt)] font-semibold">
                {kpiNotice}
              </div>
            ) : null}
            <table className="w-full text-xs">
              <thead className="bg-[var(--ax-surface-alt)] text-left">
                <tr>
                  <th className="p-2.5">사업장</th>
                  <th className="p-2.5">구분</th>
                  <th className="p-2.5">지표명</th>
                  <th className="p-2.5">측정값</th>
                  <th className="p-2.5">기준월</th>
                </tr>
              </thead>
              <tbody>
                {emissions.map((em) => (
                  <tr key={em.id} className="border-t border-[var(--ax-border)]">
                    <td className="p-2.5 font-semibold">{em.plantCode}</td>
                    <td className="p-2.5 font-mono">{em.category}</td>
                    <td className="p-2.5">{em.metricName}</td>
                    <td className="p-2.5">
                      {em.measuredValue} {em.unit}
                    </td>
                    <td className="p-2.5">{em.recordedMonth}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <form
            onSubmit={addEmission}
            className="p-4 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-3"
          >
            <h2 className="text-sm font-bold">배출 실적 등록</h2>
            <select
              value={category}
              onChange={(e) => setCategory(e.target.value as EmissionItem["category"])}
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            >
              <option value="GHG_SCOPE1">GHG Scope 1 (직접 배출)</option>
              <option value="GHG_SCOPE2">GHG Scope 2 (전력 간접)</option>
              <option value="WATER">수질 배출 (COD/BOD)</option>
              <option value="AIR">대기 배출 (NOx/SOx)</option>
            </select>
            <input
              value={metricName}
              onChange={(e) => setMetricName(e.target.value)}
              placeholder="지표명 (예 LNG 보일러 연소)"
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <input
              type="number"
              min={0}
              step="0.1"
              value={measuredValue}
              onChange={(e) => setMeasuredValue(Number(e.target.value))}
              placeholder="측정값"
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <input
              value={recordedMonth}
              onChange={(e) => setRecordedMonth(e.target.value)}
              placeholder="기준월 (YYYY-MM)"
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <button
              type="submit"
              className="w-full py-2 rounded bg-[#1976d2] text-white text-xs font-bold"
            >
              배출 실적 저장
            </button>
          </form>
        </div>
      )}
      <EsgAuditBar />
    </div>
  );
}
