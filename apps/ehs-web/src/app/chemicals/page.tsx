"use client";
// AX-EHS 화학물질·SDS, RoHS/REACH 규제 및 유해화학물질 입출고·취급 대장 화면을 실 API와 연동한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam } from "@/lib/api";
import { downloadCsv } from "@/lib/csv";
import { AttachmentPanel } from "@/components/AttachmentPanel";

interface ChemicalItem {
  id: string;
  plantCode: string;
  itemCode: string;
  chemicalName: string;
  casNo: string;
  sdsVersion: string;
  rohsCompliant: boolean;
  reachSvhc: boolean;
  qrToken?: string | null;
}

interface UsageLogItem {
  id: string;
  chemicalId: string;
  txType: "IN" | "USE" | "DISPOSE";
  quantity: number;
  unit: string;
  handlerEmpNo: string;
  workNote?: string | null;
  loggedAt: string;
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
  const [selected, setSelected] = useState<ChemicalItem | null>(FALLBACK_CHEMICALS[0]);
  const [usageLogs, setUsageLogs] = useState<UsageLogItem[]>([]);

  const [itemCode, setItemCode] = useState("");
  const [chemicalName, setChemicalName] = useState("");
  const [casNo, setCasNo] = useState("");
  const [reachSvhc, setReachSvhc] = useState(false);

  const [txType, setTxType] = useState<"IN" | "USE" | "DISPOSE">("USE");
  const [quantity, setQuantity] = useState(20);
  const [unit, setUnit] = useState("L");
  const [workNote, setWorkNote] = useState("");
  const [qrNotice, setQrNotice] = useState<string | null>(null);

  const rotateQr = async (chem: ChemicalItem) => {
    try {
      const res = await ehsFetch<{ qrToken: string }>(
        `/api/v1/ehs/chemicals/${chem.id}/rotate-qr`,
        { method: "POST" }
      );
      setItems((prev) =>
        prev.map((it) => (it.id === chem.id ? { ...it, qrToken: res.qrToken } : it))
      );
      setSelected((prev) => (prev && prev.id === chem.id ? { ...prev, qrToken: res.qrToken } : prev));
      setQrNotice(`QR 토큰 재발급 완료 (${chem.chemicalName}) — 기존 인쇄 라벨이 무효화되었습니다.`);
    } catch (err) {
      setQrNotice(err instanceof Error ? err.message : "QR 토큰 재발급 실패");
    }
  };

  const loadChemicals = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const data = await ehsFetch<ChemicalItem[]>(`/api/v1/ehs/chemicals${qs}`);
      setItems(data);
      if (data.length > 0) setSelected(data[0]);
    } catch {
      // 미인증·오프라인 시 폴백 유지
    }
  }, []);

  const loadUsage = useCallback(async (chemicalId: string) => {
    try {
      const data = await ehsFetch<UsageLogItem[]>(`/api/v1/ehs/chemicals/${chemicalId}/usage`);
      setUsageLogs(data);
    } catch {
      setUsageLogs([]);
    }
  }, []);

  useEffect(() => {
    void loadChemicals();
    const onSite = () => void loadChemicals();
    window.addEventListener("ehs-site-change", onSite);
    return () => window.removeEventListener("ehs-site-change", onSite);
  }, [loadChemicals]);

  useEffect(() => {
    if (selected) void loadUsage(selected.id);
  }, [selected, loadUsage]);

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
      setSelected(created);
    } catch {
      const local: ChemicalItem = {
        id: `chem-${Date.now()}`,
        plantCode,
        itemCode: itemCode.trim(),
        chemicalName: chemicalName.trim(),
        casNo: casNo.trim(),
        sdsVersion: "v1.0",
        rohsCompliant: true,
        reachSvhc,
      };
      setItems((prev) => [local, ...prev]);
      setSelected(local);
    }
    setItemCode("");
    setChemicalName("");
    setCasNo("");
    setReachSvhc(false);
  };

  const handleAddUsage = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selected || quantity <= 0) return;
    try {
      const created = await ehsFetch<UsageLogItem>(
        `/api/v1/ehs/chemicals/${selected.id}/usage`,
        {
          method: "POST",
          body: JSON.stringify({
            txType,
            quantity,
            unit,
            workNote: workNote.trim() || null,
          }),
        }
      );
      setUsageLogs((prev) => [created, ...prev]);
    } catch {
      setUsageLogs((prev) => [
        {
          id: `u-${Date.now()}`,
          chemicalId: selected.id,
          txType,
          quantity,
          unit,
          handlerEmpNo: window.AX_USER?.empNo ?? "EHS-001",
          workNote: workNote.trim() || null,
          loggedAt: new Date().toISOString(),
        },
        ...prev,
      ]);
    }
    setWorkNote("");
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-bold">화학물질·SDS 및 취급 대장</h1>
          <p className="text-xs opacity-70 mt-1">
            MDM 품목 기반 CAS No · SDS · RoHS/REACH SVHC 및 유해화학물질 입출고·취급 대장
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
                <th className="p-2.5">화학물질명 / CAS (행 클릭 시 취급대장)</th>
                <th className="p-2.5">SDS</th>
                <th className="p-2.5">RoHS / REACH</th>
              </tr>
            </thead>
            <tbody>
              {items.map((c) => (
                <tr
                  key={c.id}
                  onClick={() => setSelected(c)}
                  className={`border-t border-[var(--ax-border)] cursor-pointer ${
                    selected?.id === c.id ? "bg-[var(--ax-surface-alt)]" : ""
                  }`}
                >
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

      {selected ? (
        <section className="rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-4 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h2 className="text-sm font-bold">
                유해화학물질 입출고·취급 대장 — {selected.chemicalName} ({selected.itemCode})
              </h2>
              <p className="text-xs opacity-70">
                CAS {selected.casNo} · 사업장 {selected.plantCode}
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              {selected.qrToken ? (
                <a
                  href={`/msds-view?t=${encodeURIComponent(selected.qrToken)}`}
                  target="_blank"
                  rel="noreferrer"
                  className="px-2.5 py-1 rounded border border-blue-600 text-blue-700 text-xs font-semibold hover:bg-blue-50"
                >
                  QR 라벨 열기
                </a>
              ) : null}
              <button
                type="button"
                onClick={() => void rotateQr(selected)}
                className="px-2.5 py-1 rounded border border-slate-400 text-xs font-semibold hover:bg-[var(--ax-surface-alt)]"
              >
                QR 재발급
              </button>
              <span className="text-xs font-semibold">기록 {usageLogs.length}건</span>
            </div>
          </div>
          {qrNotice ? (
            <div className="rounded border border-blue-200 bg-blue-50 px-3 py-1.5 text-xs text-blue-800">
              {qrNotice}
            </div>
          ) : null}

          <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
            <div className="lg:col-span-2">
              {usageLogs.length === 0 ? (
                <div className="text-xs opacity-65 p-3 rounded bg-[var(--ax-surface-alt)]">
                  입출고·취급 이력이 없습니다. 우측 폼에서 입고(IN)·사용(USE)·폐기(DISPOSE)를 기록하세요.
                </div>
              ) : (
                <table className="w-full text-xs">
                  <thead className="bg-[var(--ax-surface-alt)] text-left">
                    <tr>
                      <th className="p-2">구분</th>
                      <th className="p-2">수량</th>
                      <th className="p-2">취급자</th>
                      <th className="p-2">비고</th>
                      <th className="p-2">시각</th>
                    </tr>
                  </thead>
                  <tbody>
                    {usageLogs.map((u) => (
                      <tr key={u.id} className="border-t border-[var(--ax-border)]">
                        <td className="p-2 font-mono font-bold">{u.txType}</td>
                        <td className="p-2">
                          {u.quantity} {u.unit}
                        </td>
                        <td className="p-2">{u.handlerEmpNo}</td>
                        <td className="p-2">{u.workNote ?? "-"}</td>
                        <td className="p-2">{u.loggedAt.slice(0, 16).replace("T", " ")}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>

            <form onSubmit={handleAddUsage} className="space-y-2.5 text-xs">
              <div className="grid grid-cols-3 gap-2">
                <select
                  value={txType}
                  onChange={(e) => setTxType(e.target.value as "IN" | "USE" | "DISPOSE")}
                  className="p-2 rounded border border-[var(--ax-border)] bg-transparent"
                >
                  <option value="IN">입고(IN)</option>
                  <option value="USE">사용(USE)</option>
                  <option value="DISPOSE">폐기(DISPOSE)</option>
                </select>
                <input
                  type="number"
                  min={0.1}
                  step="0.1"
                  value={quantity}
                  onChange={(e) => setQuantity(Number(e.target.value))}
                  className="p-2 rounded border border-[var(--ax-border)] bg-transparent"
                />
                <input
                  value={unit}
                  onChange={(e) => setUnit(e.target.value)}
                  className="p-2 rounded border border-[var(--ax-border)] bg-transparent"
                />
              </div>
              <input
                value={workNote}
                onChange={(e) => setWorkNote(e.target.value)}
                placeholder="공정·비고 (예 FPCB 에칭라인 보충)"
                className="w-full p-2 rounded border border-[var(--ax-border)] bg-transparent"
              />
              <button
                type="submit"
                className="w-full py-2 rounded bg-emerald-600 text-white font-bold"
              >
                취급 대장 기록
              </button>
            </form>
          </div>
          <AttachmentPanel
            entityType="CHEMICAL_SDS"
            entityId={selected.id}
            plantCode={selected.plantCode}
            title="SDS 법정 문서 첨부"
          />
        </section>
      ) : null}
    </div>
  );
}
