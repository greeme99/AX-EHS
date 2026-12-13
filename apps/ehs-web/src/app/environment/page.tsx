"use client";
// AX-EHS 환경·ESG 탭으로 폐기물 위탁 인계서(올바로 대비)와 JSON 동적 법정 서식 화면을 제공한다.

import { useState } from "react";

interface WasteItem {
  id: string;
  plantCode: string;
  wasteCode: string;
  wasteName: string;
  quantityKg: number;
  vendorPartnerCode: string;
  allbaroSlipNo: string;
  disposedAt: string;
}

const TEMPLATES = [
  {
    code: "KR_SAPA_OBLIGATION",
    regime: "KR_SAPA",
    title: "중대재해처벌법 반기 의무이행 점검표",
    required: ["plantCode", "inspectorEmpNo", "checkedAt", "budgetExecuted"],
  },
  {
    code: "KR_WASTE_ALLBARO",
    regime: "KR_ENV",
    title: "지정폐기물 위탁 인계서(올바로)",
    required: ["plantCode", "wasteCode", "quantityKg", "vendorPartnerCode"],
  },
  {
    code: "KR_WATER_DISCHARGE",
    regime: "KR_ENV",
    title: "수질오염물질 자가측정 기록부",
    required: ["plantCode", "measuredAt", "codMgL", "phValue"],
  },
  {
    code: "GLOBAL_OSHA_INSPECTION",
    regime: "US_OSHA",
    title: "Global Site Safety Walk Checklist",
    required: ["plantCode", "inspectorEmpNo", "zone", "result"],
  },
  {
    code: "GLOBAL_SDS_AUDIT",
    regime: "GLOBAL_GHS",
    title: "Global Chemical SDS Compliance Audit",
    required: ["plantCode", "casNo", "sdsRevisionDate", "ghsLabeled"],
  },
];

const INITIAL_WASTE: WasteItem[] = [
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
  const [manifests, setManifests] = useState<WasteItem[]>(INITIAL_WASTE);
  const [selectedCode, setSelectedCode] = useState(TEMPLATES[0].code);
  const [wasteName, setWasteName] = useState("");
  const [quantityKg, setQuantityKg] = useState(100);
  const [allbaroSlipNo, setAllbaroSlipNo] = useState("");

  const activeTemplate =
    TEMPLATES.find((t) => t.code === selectedCode) ?? TEMPLATES[0];

  const addManifest = (e: React.FormEvent) => {
    e.preventDefault();
    if (!wasteName.trim() || quantityKg <= 0) return;
    setManifests((prev) => [
      {
        id: `w-${Date.now()}`,
        plantCode: window.AX_USER?.plantCode ?? "P03",
        wasteCode: "01-02-99",
        wasteName: wasteName.trim(),
        quantityKg,
        vendorPartnerCode: "PT-00012",
        allbaroSlipNo: allbaroSlipNo.trim() || "PENDING",
        disposedAt: new Date().toISOString().slice(0, 10),
      },
      ...prev,
    ]);
    setWasteName("");
    setAllbaroSlipNo("");
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-bold">환경·폐기물 및 동적 법정 서식</h1>
          <p className="text-xs opacity-70 mt-1">
            폐기물 위탁 인계서(올바로 연계 대비) 및 국내 3종·해외 2종 JSON Schema 동적 서식 엔진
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
            동적 법정 서식 ({TEMPLATES.length})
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
                    <td className="p-2.5 font-mono">{m.allbaroSlipNo}</td>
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
            {TEMPLATES.map((t) => (
              <button
                key={t.code}
                type="button"
                onClick={() => setSelectedCode(t.code)}
                className={`w-full text-left p-2.5 rounded text-xs ${
                  selectedCode === t.code
                    ? "bg-[#1976d2] text-white font-bold"
                    : "hover:bg-[var(--ax-surface-alt)]"
                }`}
              >
                <div>{t.title}</div>
                <div className="opacity-70 text-[11px]">
                  {t.code} · {t.regime}
                </div>
              </button>
            ))}
          </div>

          <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-5 space-y-3">
            <h2 className="text-sm font-bold">{activeTemplate.title}</h2>
            <div className="text-xs opacity-70">
              템플릿 코드 {activeTemplate.code} · 적용 법규 {activeTemplate.regime}
            </div>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-2">
              {activeTemplate.required.map((field) => (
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
