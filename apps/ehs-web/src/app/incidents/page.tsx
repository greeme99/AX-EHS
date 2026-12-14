"use client";
// AX-EHS 사고·아차사고 신고 및 CAPA 화면으로 /api/v1/ehs/incidents 실 API와 연동한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam } from "@/lib/api";

interface IncidentItem {
  id: string;
  plantCode: string;
  incidentType: "ACCIDENT" | "NEAR_MISS";
  isSerious: boolean;
  title: string;
  occurredAt: string;
  status: string;
}

const FALLBACK_INCIDENTS: IncidentItem[] = [
  {
    id: "inc-1",
    plantCode: "P01",
    incidentType: "NEAR_MISS",
    isSerious: false,
    title: "충방전 랙 케이블 피복 마모 사전 발견",
    occurredAt: "2026-12-14T07:30:00Z",
    status: "REPORTED",
  },
];

export default function IncidentsPage() {
  const [items, setItems] = useState<IncidentItem[]>(FALLBACK_INCIDENTS);
  const [incidentType, setIncidentType] = useState<"ACCIDENT" | "NEAR_MISS">("NEAR_MISS");
  const [isSerious, setIsSerious] = useState(false);
  const [title, setTitle] = useState("");

  const loadIncidents = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const data = await ehsFetch<IncidentItem[]>(`/api/v1/ehs/incidents${qs}`);
      setItems(data);
    } catch {
      // 미인증·오프라인 시 폴백 유지
    }
  }, []);

  useEffect(() => {
    void loadIncidents();
    const onSite = () => void loadIncidents();
    window.addEventListener("ehs-site-change", onSite);
    return () => window.removeEventListener("ehs-site-change", onSite);
  }, [loadIncidents]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim()) return;
    const plantCode = getActivePlantParam() ?? window.AX_USER?.plantCode ?? "P01";
    const occurredAt = new Date().toISOString();
    try {
      const created = await ehsFetch<IncidentItem>("/api/v1/ehs/incidents", {
        method: "POST",
        body: JSON.stringify({
          plantCode,
          incidentType,
          isSerious,
          title: title.trim(),
          description: title.trim(),
          occurredAt,
        }),
      });
      setItems((prev) => [created, ...prev]);
    } catch {
      setItems((prev) => [
        {
          id: `inc-${Date.now()}`,
          plantCode,
          incidentType,
          isSerious,
          title: title.trim(),
          occurredAt,
          status: "REPORTED",
        },
        ...prev,
      ]);
    }
    setTitle("");
    setIsSerious(false);
  };

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-xl font-bold">사고·아차사고 및 CAPA</h1>
        <p className="text-xs opacity-70 mt-1">
          현장 사고 신고 시 com.ax.ehs.incident.reported.v1 Outbox 이벤트 자동 발행 및 CAPA 추적
        </p>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
        <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
          <table className="w-full text-xs">
            <thead className="bg-[var(--ax-surface-alt)] text-left">
              <tr>
                <th className="p-2.5">사업장</th>
                <th className="p-2.5">구분</th>
                <th className="p-2.5">제목</th>
                <th className="p-2.5">발생 시각</th>
                <th className="p-2.5">상태</th>
              </tr>
            </thead>
            <tbody>
              {items.map((item) => (
                <tr key={item.id} className="border-t border-[var(--ax-border)]">
                  <td className="p-2.5 font-semibold">{item.plantCode}</td>
                  <td className="p-2.5">
                    <span
                      className={`px-2 py-0.5 rounded font-bold ${
                        item.isSerious
                          ? "bg-red-700 text-white"
                          : item.incidentType === "ACCIDENT"
                          ? "bg-orange-600 text-white"
                          : "bg-sky-600 text-white"
                      }`}
                    >
                      {item.isSerious
                        ? "중대재해"
                        : item.incidentType === "ACCIDENT"
                        ? "사고"
                        : "아차사고"}
                    </span>
                  </td>
                  <td className="p-2.5 font-medium">{item.title}</td>
                  <td className="p-2.5">{item.occurredAt.slice(0, 16).replace("T", " ")}</td>
                  <td className="p-2.5">{item.status}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <form
          onSubmit={handleSubmit}
          className="p-4 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-3"
        >
          <h2 className="text-sm font-bold">사고·아차사고 긴급 신고</h2>
          <select
            value={incidentType}
            onChange={(e) => setIncidentType(e.target.value as "ACCIDENT" | "NEAR_MISS")}
            className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
          >
            <option value="NEAR_MISS">아차사고 (Near-Miss)</option>
            <option value="ACCIDENT">안전사고 (Accident)</option>
          </select>
          <label className="flex items-center gap-2 text-xs">
            <input
              type="checkbox"
              checked={isSerious}
              onChange={(e) => setIsSerious(e.target.checked)}
            />
            <span>중대재해처벌법 보고 대상</span>
          </label>
          <input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="사고·아차사고 요약 제목"
            className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
          />
          <button
            type="submit"
            className="w-full py-2 rounded bg-[#1976d2] text-white text-xs font-bold"
          >
            신고 접수
          </button>
        </form>
      </div>
    </div>
  );
}
