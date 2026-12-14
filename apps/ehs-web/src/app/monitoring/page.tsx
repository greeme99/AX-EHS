"use client";
// AX-EHS 현장 관제·점검 탭으로 배터리·클린룸 IoT 경보, AI CCTV 이벤트 및 특수 소화설비 점검을 관리한다.

import { useState } from "react";

interface AlertItem {
  id: string;
  plantCode: string;
  machineCode: string;
  sourceType: "IOT_SENSOR" | "AI_CCTV";
  metric: string;
  measuredValue: string;
  severity: "WARNING" | "CRITICAL";
  status: "OPEN" | "ACK" | "RESOLVED";
}

interface InspectionItem {
  id: string;
  plantCode: string;
  machineCode: string;
  facilityType: "FIRE_SUPPRESSION" | "CLEANROOM_HVAC" | "GAS_DETECTOR";
  inspectedAt: string;
  result: "PASS" | "FAIL";
}

const INITIAL_ALERTS: AlertItem[] = [
  {
    id: "al-1",
    plantCode: "P01",
    machineCode: "BAT-AGE-01",
    sourceType: "IOT_SENSOR",
    metric: "temperature_c",
    measuredValue: "67.2 °C",
    severity: "CRITICAL",
    status: "OPEN",
  },
  {
    id: "al-2",
    plantCode: "P02",
    machineCode: "CLN-RM-01",
    sourceType: "IOT_SENSOR",
    metric: "diff_pressure_pa",
    measuredValue: "28.4 Pa",
    severity: "WARNING",
    status: "ACK",
  },
  {
    id: "al-3",
    plantCode: "P01",
    machineCode: "CAM-PACK-04",
    sourceType: "AI_CCTV",
    metric: "NO_SAFETY_HELMET",
    measuredValue: "94%",
    severity: "WARNING",
    status: "OPEN",
  },
];

const INITIAL_INSPECTIONS: InspectionItem[] = [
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
  const [alerts, setAlerts] = useState<AlertItem[]>(INITIAL_ALERTS);
  const [inspections, setInspections] = useState<InspectionItem[]>(INITIAL_INSPECTIONS);
  const [machineCode, setMachineCode] = useState("");
  const [facilityType, setFacilityType] = useState<InspectionItem["facilityType"]>("FIRE_SUPPRESSION");
  const [result, setResult] = useState<"PASS" | "FAIL">("PASS");

  const updateAlertStatus = (id: string, next: "ACK" | "RESOLVED") => {
    setAlerts((prev) =>
      prev.map((a) => (a.id === id ? { ...a, status: next } : a))
    );
  };

  const addInspection = (e: React.FormEvent) => {
    e.preventDefault();
    if (!machineCode.trim()) return;
    setInspections((prev) => [
      {
        id: `ins-${Date.now()}`,
        plantCode: window.AX_USER?.plantCode ?? "P01",
        machineCode: machineCode.trim(),
        facilityType,
        inspectedAt: new Date().toISOString().slice(0, 10),
        result,
      },
      ...prev,
    ]);
    setMachineCode("");
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-xl font-bold">현장 관제·설비 점검</h1>
        <p className="text-xs opacity-70 mt-1">
          ax-ehs-ingest(배터리·클린룸 IoT) 및 AI Platform CCTV 경보(ADR-008) 실시간 대응과 특수 소화설비 점검
        </p>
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
                <td className="p-2.5 font-mono">{a.machineCode}</td>
                <td className="p-2.5">
                  {a.metric} ({a.measuredValue})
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
                      onClick={() => updateAlertStatus(a.id, "ACK")}
                      className="px-2 py-1 rounded bg-[#1976d2] text-white font-semibold"
                    >
                      확인(Ack)
                    </button>
                  ) : null}
                  {a.status !== "RESOLVED" ? (
                    <button
                      type="button"
                      onClick={() => updateAlertStatus(a.id, "RESOLVED")}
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
    </div>
  );
}
