"use client";
// AX-EHS 환경·ESG 탭으로 /api/v1/ehs/waste-manifests 및 /form-templates 실 API와 연동한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam } from "@/lib/api";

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

export default function EnvironmentPage() {
  const [tab, setTab] = useState<"waste" | "forms">("waste");
  const [manifests, setManifests] = useState<WasteItem[]>(FALLBACK_WASTE);
  const [templates, setTemplates] = useState<TemplateItem[]>(FALLBACK_TEMPLATES);
  const [selectedCode, setSelectedCode] = useState(FALLBACK_TEMPLATES[0].templateCode);
  const [wasteName, setWasteName] = useState("");
  const [quantityKg, setQuantityKg] = useState(100);
  const [allbaroSlipNo, setAllbaroSlipNo] = useState("");

  const loadData = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const [wList, tList] = await Promise.all([
        ehsFetch<WasteItem[]>(`/api/v1/ehs/waste-manifests${qs}`),
        ehsFetch<TemplateItem[]>("/api/v1/ehs/form-templates"),
      ]);
      setManifests(wList);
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

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-bold">환경·폐기물 및 동적 법정 서식</h1>
          <p className="text-xs opacity-70 mt-1">
            폐기물 위탁 인계서(올바로 연계 대비) 및 국내·해외 JSON Schema 동적 서식 엔진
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
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
          <div className="rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-3 space-y-1.5">
            {templates.map((t) => (
              <button
                key={t.templateCode}
                type="button"
                onClick={() => setSelectedCode(t.templateCode)}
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

          <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-5 space-y-3">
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
                    placeholder={`${field} 입력`}
                    className="w-full p-2 rounded border border-[var(--ax-border)] bg-transparent"
                  />
                </label>
              ))}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
