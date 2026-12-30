"use client";
// AX-EHS 현장 관제·점검 탭으로 /api/v1/ehs/alerts 및 /inspections 실 API와 연동한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam } from "@/lib/api";
import { downloadCsv } from "@/lib/csv";
import { EmergencyDrillsPanel } from "@/components/BenchmarkPanels";

interface AlertItem {
  id: string;
  plantCode: string;
  machineCode?: string | null;
  sourceType: string;
  metric: string;
  measuredValue?: number | null;
  severity: string;
  status: string;
}

interface InspectionItem {
  id: string;
  plantCode: string;
  machineCode: string;
  facilityType: "FIRE_SUPPRESSION" | "CLEANROOM_HVAC" | "GAS_DETECTOR";
  inspectedAt: string;
  result: "PASS" | "FAIL";
}

const FALLBACK_ALERTS: AlertItem[] = [
  {
    id: "al-1",
    plantCode: "P01",
    machineCode: "BAT-AGE-01",
    sourceType: "IOT_SENSOR",
    metric: "temperature_c",
    measuredValue: 67.2,
    severity: "CRITICAL",
    status: "OPEN",
  },
];

const FALLBACK_INSPECTIONS: InspectionItem[] = [
  {
    id: "ins-1",
    plantCode: "P01",
    machineCode: "BAT-AGE-01",
    facilityType: "FIRE_SUPPRESSION",
    inspectedAt: "2026-12-14",
    result: "PASS",
  },
];

export default function MonitoringPage() {
  const [alerts, setAlerts] = useState<AlertItem[]>(FALLBACK_ALERTS);
  const [inspections, setInspections] = useState<InspectionItem[]>(FALLBACK_INSPECTIONS);
  const [machineCode, setMachineCode] = useState("");
  const [facilityType, setFacilityType] =
    useState<InspectionItem["facilityType"]>("FIRE_SUPPRESSION");
  const [result, setResult] = useState<"PASS" | "FAIL">("PASS");

  const loadData = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const [aList, iList] = await Promise.all([
        ehsFetch<AlertItem[]>(`/api/v1/ehs/alerts${qs}`),
        ehsFetch<InspectionItem[]>(`/api/v1/ehs/inspections${qs}`),
      ]);
      setAlerts(aList);
      setInspections(iList);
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

  const updateAlertStatus = async (id: string, next: "ACK" | "RESOLVED") => {
    const action = next === "ACK" ? "ack" : "resolve";
    try {
      await ehsFetch(`/api/v1/ehs/alerts/${id}/${action}`, { method: "POST" });
    } catch {
      // 폴백 상태 갱신 허용
    }
    setAlerts((prev) => prev.map((a) => (a.id === id ? { ...a, status: next } : a)));
  };

  const addInspection = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!machineCode.trim()) return;
    const plantCode = getActivePlantParam() ?? window.AX_USER?.plantCode ?? "P01";
    const inspectedAt = new Date().toISOString().slice(0, 10);
    try {
      const created = await ehsFetch<InspectionItem>("/api/v1/ehs/inspections", {
        method: "POST",
        body: JSON.stringify({
          plantCode,
          machineCode: machineCode.trim(),
          facilityType,
          inspectedAt,
          result,
        }),
      });
      setInspections((prev) => [created, ...prev]);
    } catch {
      setInspections((prev) => [
        {
          id: `ins-${Date.now()}`,
          plantCode,
          machineCode: machineCode.trim(),
          facilityType,
          inspectedAt,
          result,
        },
        ...prev,
      ]);
    }
    setMachineCode("");
  };

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-bold">현장 관제·설비 점검</h1>
          <p className="text-xs opacity-70 mt-1">
            ax-ehs-ingest(배터리·클린룸 IoT) 및 AI Platform CCTV 경보(ADR-008) 실시간 대응과 특수 소화설비 점검
          </p>
        </div>
        <button
          type="button"
          onClick={() =>
            downloadCsv(
              "ax-ehs-alerts.csv",
              ["사업장", "출처", "설비/구역", "지표", "측정값", "등급", "상태"],
              alerts.map((a) => [
                a.plantCode,
                a.sourceType,
                a.machineCode ?? "",
                a.metric,
                a.measuredValue ?? "",
                a.severity,
                a.status,
              ])
            )
          }
          className="px-3 py-1.5 rounded border border-[var(--ax-border)] text-xs font-bold hover:bg-[var(--ax-surface-alt)]"
        >
          경보 CSV 내보내기
        </button>
      </div>

      <section className="rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
        <div className="p-3 border-b border-[var(--ax-border)] font-bold text-sm">
          실시간 안전 경보 ({alerts.filter((a) => a.status !== "RESOLVED").length}건 활성)
        </div>
        <table className="w-full text-xs">
          <thead className="bg-[var(--ax-surface-alt)] text-left">
            <tr>
              <th className="p-2.5">사업장</th>
              <th className="p-2.5">출처</th>
              <th className="p-2.5">설비/구역</th>
              <th className="p-2.5">지표 / 측정값</th>
              <th className="p-2.5">등급</th>
              <th className="p-2.5">상태</th>
              <th className="p-2.5">조치</th>
            </tr>
          </thead>
          <tbody>
            {alerts.map((a) => (
              <tr key={a.id} className="border-t border-[var(--ax-border)]">
                <td className="p-2.5 font-semibold">{a.plantCode}</td>
                <td className="p-2.5 font-mono">{a.sourceType}</td>
                <td className="p-2.5 font-mono">{a.machineCode ?? "-"}</td>
                <td className="p-2.5">
                  {a.metric} ({a.measuredValue ?? "-"})
                </td>
                <td className="p-2.5">
                  <span
                    className={`px-2 py-0.5 rounded font-bold text-white ${
                      a.severity === "CRITICAL" ? "bg-red-600" : "bg-amber-500"
                    }`}
                  >
                    {a.severity}
                  </span>
                </td>
                <td className="p-2.5 font-semibold">{a.status}</td>
                <td className="p-2.5 space-x-1.5">
                  {a.status === "OPEN" ? (
                    <button
                      type="button"
                      onClick={() => void updateAlertStatus(a.id, "ACK")}
                      className="px-2 py-1 rounded bg-[#1976d2] text-white font-semibold"
                    >
                      확인(Ack)
                    </button>
                  ) : null}
                  {a.status !== "RESOLVED" ? (
                    <button
                      type="button"
                      onClick={() => void updateAlertStatus(a.id, "RESOLVED")}
                      className="px-2 py-1 rounded bg-emerald-600 text-white font-semibold"
                    >
                      조치완료
                    </button>
                  ) : null}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section className="grid grid-cols-1 lg:grid-cols-3 gap-5">
        <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
          <div className="p-3 border-b border-[var(--ax-border)] font-bold text-sm">
            특수 소화설비·클린룸 정기 점검 이력
          </div>
          <table className="w-full text-xs">
            <thead className="bg-[var(--ax-surface-alt)] text-left">
              <tr>
                <th className="p-2.5">사업장</th>
                <th className="p-2.5">설비코드</th>
                <th className="p-2.5">설비 유형</th>
                <th className="p-2.5">점검일</th>
                <th className="p-2.5">결과</th>
              </tr>
            </thead>
            <tbody>
              {inspections.map((ins) => (
                <tr key={ins.id} className="border-t border-[var(--ax-border)]">
                  <td className="p-2.5 font-semibold">{ins.plantCode}</td>
                  <td className="p-2.5 font-mono">{ins.machineCode}</td>
                  <td className="p-2.5">{ins.facilityType}</td>
                  <td className="p-2.5">{ins.inspectedAt}</td>
                  <td className="p-2.5">
                    <span
                      className={`px-2 py-0.5 rounded font-bold text-white ${
                        ins.result === "PASS" ? "bg-emerald-600" : "bg-red-600"
                      }`}
                    >
                      {ins.result}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <form
          onSubmit={addInspection}
          className="p-4 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-3"
        >
          <h2 className="text-sm font-bold">설비 점검 결과 등록</h2>
          <input
            value={machineCode}
            onChange={(e) => setMachineCode(e.target.value)}
            placeholder="설비코드 (예 BAT-AGE-01)"
            className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
          />
          <select
            value={facilityType}
            onChange={(e) =>
              setFacilityType(e.target.value as InspectionItem["facilityType"])
            }
            className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
          >
            <option value="FIRE_SUPPRESSION">특수 소화설비</option>
            <option value="CLEANROOM_HVAC">클린룸 공조/차압</option>
            <option value="GAS_DETECTOR">가스 누출 감지기</option>
          </select>
          <select
            value={result}
            onChange={(e) => setResult(e.target.value as "PASS" | "FAIL")}
            className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
          >
            <option value="PASS">적합 (PASS)</option>
            <option value="FAIL">부적합 (FAIL)</option>
          </select>
          <button
            type="submit"
            className="w-full py-2 rounded bg-[#1976d2] text-white text-xs font-bold"
          >
            점검 저장
          </button>
        </form>
      </section>
      <EmergencyDrillsPanel />
    </div>
  );
}
