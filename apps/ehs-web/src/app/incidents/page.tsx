"use client";
// AX-EHS 사고·아차사고 신고 및 CAPA 시정조치 상세 패널을 /incidents 및 /incidents/:id/capas 실 API와 연동한다.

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

interface CapaItem {
  id: string;
  incidentId: string;
  actionTitle: string;
  ownerEmpNo: string;
  dueDate: string;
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
  const [selectedIncident, setSelectedIncident] = useState<IncidentItem | null>(
    FALLBACK_INCIDENTS[0]
  );
  const [capas, setCapas] = useState<CapaItem[]>([]);

  const [incidentType, setIncidentType] = useState<"ACCIDENT" | "NEAR_MISS">("NEAR_MISS");
  const [isSerious, setIsSerious] = useState(false);
  const [title, setTitle] = useState("");

  const [actionTitle, setActionTitle] = useState("");
  const [ownerEmpNo, setOwnerEmpNo] = useState("EHS-001");
  const [dueDate, setDueDate] = useState("2026-12-31");

  const loadIncidents = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const data = await ehsFetch<IncidentItem[]>(`/api/v1/ehs/incidents${qs}`);
      setItems(data);
      if (data.length > 0) setSelectedIncident(data[0]);
    } catch {
      // 미인증·오프라인 시 폴백 유지
    }
  }, []);

  const loadCapas = useCallback(async (incidentId: string) => {
    try {
      const data = await ehsFetch<CapaItem[]>(`/api/v1/ehs/incidents/${incidentId}/capas`);
      setCapas(data);
    } catch {
      setCapas([]);
    }
  }, []);

  useEffect(() => {
    void loadIncidents();
    const onSite = () => void loadIncidents();
    window.addEventListener("ehs-site-change", onSite);
    return () => window.removeEventListener("ehs-site-change", onSite);
  }, [loadIncidents]);

  useEffect(() => {
    if (selectedIncident) {
      void loadCapas(selectedIncident.id);
    }
  }, [selectedIncident, loadCapas]);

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
      setSelectedIncident(created);
    } catch {
      const local: IncidentItem = {
        id: `inc-${Date.now()}`,
        plantCode,
        incidentType,
        isSerious,
        title: title.trim(),
        occurredAt,
        status: "REPORTED",
      };
      setItems((prev) => [local, ...prev]);
      setSelectedIncident(local);
    }
    setTitle("");
    setIsSerious(false);
  };

  const handleAddCapa = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedIncident || !actionTitle.trim() || !ownerEmpNo.trim()) return;
    try {
      const created = await ehsFetch<CapaItem>(
        `/api/v1/ehs/incidents/${selectedIncident.id}/capas`,
        {
          method: "POST",
          body: JSON.stringify({
            actionTitle: actionTitle.trim(),
            ownerEmpNo: ownerEmpNo.trim(),
            dueDate,
          }),
        }
      );
      setCapas((prev) => [...prev, created]);
    } catch {
      setCapas((prev) => [
        ...prev,
        {
          id: `capa-${Date.now()}`,
          incidentId: selectedIncident.id,
          actionTitle: actionTitle.trim(),
          ownerEmpNo: ownerEmpNo.trim(),
          dueDate,
          status: "OPEN",
        },
      ]);
    }
    setActionTitle("");
  };

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-xl font-bold">사고·아차사고 및 CAPA</h1>
        <p className="text-xs opacity-70 mt-1">
          현장 사고 신고 시 com.ax.ehs.incident.reported.v1 Outbox 이벤트 자동 발행 및 시정조치(CAPA) 추적
        </p>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
        <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
          <table className="w-full text-xs">
            <thead className="bg-[var(--ax-surface-alt)] text-left">
              <tr>
                <th className="p-2.5">사업장</th>
                <th className="p-2.5">구분</th>
                <th className="p-2.5">제목 (행 클릭 시 CAPA 조회)</th>
                <th className="p-2.5">발생 시각</th>
                <th className="p-2.5">상태</th>
              </tr>
            </thead>
            <tbody>
              {items.map((item) => (
                <tr
                  key={item.id}
                  onClick={() => setSelectedIncident(item)}
                  className={`border-t border-[var(--ax-border)] cursor-pointer ${
                    selectedIncident?.id === item.id ? "bg-[var(--ax-surface-alt)]" : ""
                  }`}
                >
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

      {selectedIncident ? (
        <section className="rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-4 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h2 className="text-sm font-bold">
                CAPA 시정·예방조치 — {selectedIncident.title}
              </h2>
              <p className="text-xs opacity-70">
                사고 ID {selectedIncident.id} · 사업장 {selectedIncident.plantCode}
              </p>
            </div>
            <span className="text-xs font-semibold">등록 CAPA {capas.length}건</span>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
            <div className="lg:col-span-2 space-y-2">
              {capas.length === 0 ? (
                <div className="text-xs opacity-65 p-3 rounded bg-[var(--ax-surface-alt)]">
                  등록된 시정조치(CAPA)가 없습니다. 우측 폼에서 담당자와 기한을 지정해 할당하세요.
                </div>
              ) : (
                capas.map((c) => (
                  <div
                    key={c.id}
                    className="p-3 rounded border border-[var(--ax-border)] flex items-center justify-between text-xs"
                  >
                    <div>
                      <div className="font-semibold">{c.actionTitle}</div>
                      <div className="opacity-70">
                        담당자 {c.ownerEmpNo} · 기한 {c.dueDate}
                      </div>
                    </div>
                    <span className="px-2 py-0.5 rounded bg-[#1976d2] text-white font-bold">
                      {c.status}
                    </span>
                  </div>
                ))
              )}
            </div>

            <form onSubmit={handleAddCapa} className="space-y-2.5 text-xs">
              <input
                value={actionTitle}
                onChange={(e) => setActionTitle(e.target.value)}
                placeholder="시정조치 내용 (예 절연 케이블 전수 교체)"
                className="w-full p-2 rounded border border-[var(--ax-border)] bg-transparent"
              />
              <div className="grid grid-cols-2 gap-2">
                <input
                  value={ownerEmpNo}
                  onChange={(e) => setOwnerEmpNo(e.target.value)}
                  placeholder="담당자 사번"
                  className="p-2 rounded border border-[var(--ax-border)] bg-transparent"
                />
                <input
                  type="date"
                  value={dueDate}
                  onChange={(e) => setDueDate(e.target.value)}
                  className="p-2 rounded border border-[var(--ax-border)] bg-transparent"
                />
              </div>
              <button
                type="submit"
                className="w-full py-2 rounded bg-emerald-600 text-white font-bold"
              >
                CAPA 할당
              </button>
            </form>
          </div>
        </section>
      ) : null}
    </div>
  );
}
