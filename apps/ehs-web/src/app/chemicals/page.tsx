"use client";
// AX-EHS 화학물질·SDS 및 RoHS/REACH 규제 관리 화면으로 /api/v1/ehs/chemicals 실 API와 연동한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam } from "@/lib/api";
import { downloadCsv } from "@/lib/csv";

interface ChemicalItem {
  id: string;
  plantCode: string;
  itemCode: string;
  chemicalName: string;
  casNo: string;
  sdsVersion: string;
  rohsCompliant: boolean;
  reachSvhc: boolean;
}

const FALLBACK_CHEMICALS: ChemicalItem[] = [
  {
    id: "chem-1",
    plantCode: "P02",
    itemCode: "RM-ETCH-001",
    chemicalName: "염화제2철 에칭액 (FeCl3)",
    casNo: "7705-08-0",
    sdsVersion: "v3.2",
    rohsCompliant: true,
    reachSvhc: false,
  },
];

export default function ChemicalsPage() {
  const [items, setItems] = useState<ChemicalItem[]>(FALLBACK_CHEMICALS);
  const [itemCode, setItemCode] = useState("");
  const [chemicalName, setChemicalName] = useState("");
  const [casNo, setCasNo] = useState("");
  const [reachSvhc, setReachSvhc] = useState(false);

  const loadChemicals = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const data = await ehsFetch<ChemicalItem[]>(`/api/v1/ehs/chemicals${qs}`);
      setItems(data);
    } catch {
      // 미인증·오프라인 시 폴백 유지
    }
  }, []);

  useEffect(() => {
    void loadChemicals();
    const onSite = () => void loadChemicals();
    window.addEventListener("ehs-site-change", onSite);
    return () => window.removeEventListener("ehs-site-change", onSite);
  }, [loadChemicals]);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!itemCode.trim() || !chemicalName.trim() || !casNo.trim()) return;
    const plantCode = getActivePlantParam() ?? window.AX_USER?.plantCode ?? "P02";
    try {
      const created = await ehsFetch<ChemicalItem>("/api/v1/ehs/chemicals", {
        method: "POST",
        body: JSON.stringify({
          plantCode,
          itemCode: itemCode.trim(),
          chemicalName: chemicalName.trim(),
          casNo: casNo.trim(),
          sdsVersion: "v1.0",
          rohsCompliant: true,
          reachSvhc,
        }),
      });
      setItems((prev) => [created, ...prev]);
    } catch {
      setItems((prev) => [
        {
          id: `chem-${Date.now()}`,
          plantCode,
          itemCode: itemCode.trim(),
          chemicalName: chemicalName.trim(),
          casNo: casNo.trim(),
          sdsVersion: "v1.0",
          rohsCompliant: true,
          reachSvhc,
        },
        ...prev,
      ]);
    }
    setItemCode("");
    setChemicalName("");
    setCasNo("");
    setReachSvhc(false);
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-bold">화학물질·SDS 및 규제 관리</h1>
          <p className="text-xs opacity-70 mt-1">
            MDM 품목 마스터 기반 CAS No · SDS · RoHS/REACH SVHC 관리 (규제 판정 시 PLM/WMS/QMS Outbox 발행)
          </p>
        </div>
        <button
          type="button"
          onClick={() =>
            downloadCsv(
              "ax-ehs-chemicals-rohs-reach.csv",
              ["사업장", "품목코드", "화학물질명", "CAS No", "SDS버전", "RoHS적합", "REACH_SVHC"],
              items.map((c) => [
                c.plantCode,
                c.itemCode,
                c.chemicalName,
                c.casNo,
                c.sdsVersion,
                c.rohsCompliant ? "Y" : "N",
                c.reachSvhc ? "Y" : "N",
              ])
            )
          }
          className="px-3 py-1.5 rounded border border-[var(--ax-border)] text-xs font-bold hover:bg-[var(--ax-surface-alt)]"
        >
          CSV 내보내기
        </button>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
        <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
          <table className="w-full text-xs">
            <thead className="bg-[var(--ax-surface-alt)] text-left">
              <tr>
                <th className="p-2.5">사업장</th>
                <th className="p-2.5">품목코드</th>
                <th className="p-2.5">화학물질명 / CAS</th>
                <th className="p-2.5">SDS</th>
                <th className="p-2.5">RoHS / REACH</th>
              </tr>
            </thead>
            <tbody>
              {items.map((c) => (
                <tr key={c.id} className="border-t border-[var(--ax-border)]">
                  <td className="p-2.5 font-semibold">{c.plantCode}</td>
                  <td className="p-2.5 font-mono">{c.itemCode}</td>
                  <td className="p-2.5">
                    <div className="font-medium">{c.chemicalName}</div>
                    <div className="opacity-65">CAS {c.casNo}</div>
                  </td>
                  <td className="p-2.5">{c.sdsVersion}</td>
                  <td className="p-2.5 space-x-1">
                    <span className="px-2 py-0.5 rounded bg-emerald-600 text-white font-bold">
                      {c.rohsCompliant ? "RoHS 적합" : "RoHS 초과"}
                    </span>
                    {c.reachSvhc ? (
                      <span className="px-2 py-0.5 rounded bg-amber-600 text-white font-bold">
                        REACH SVHC
                      </span>
                    ) : null}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <form
          onSubmit={handleAdd}
          className="p-4 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-3"
        >
          <h2 className="text-sm font-bold">화학물질 프로파일 등록</h2>
          <input
            value={itemCode}
            onChange={(e) => setItemCode(e.target.value)}
            placeholder="MDM 품목코드 (예 RM-SOLV-003)"
            className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
          />
          <input
            value={chemicalName}
            onChange={(e) => setChemicalName(e.target.value)}
            placeholder="화학물질명"
            className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
          />
          <input
            value={casNo}
            onChange={(e) => setCasNo(e.target.value)}
            placeholder="CAS No (예 67-63-0)"
            className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
          />
          <label className="flex items-center gap-2 text-xs">
            <input
              type="checkbox"
              checked={reachSvhc}
              onChange={(e) => setReachSvhc(e.target.checked)}
            />
            <span>REACH SVHC 고위험성 우려물질 해당</span>
          </label>
          <button
            type="submit"
            className="w-full py-2 rounded bg-[#1976d2] text-white text-xs font-bold"
          >
            등록
          </button>
        </form>
      </div>
    </div>
  );
}
