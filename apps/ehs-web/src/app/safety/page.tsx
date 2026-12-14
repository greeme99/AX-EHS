"use client";
// AX-EHS 안전·보건 탭으로 /api/v1/ehs/risk-assessments 및 /tbm 실 API와 연동한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam } from "@/lib/api";

interface RiskRow {
  id: string;
  plantCode: string;
  workCenterCode?: string | null;
  title: string;
  hazardFactor: string;
  likelihood: number;
  severity: number;
  status: string;
}

interface TbmRow {
  id: string;
  plantCode: string;
  meetingDate: string;
  topic: string;
  attendeeCount: number;
  leaderEmpNo: string;
}

const FALLBACK_RISKS: RiskRow[] = [
  {
    id: "ra-1",
    plantCode: "P01",
    workCenterCode: "BAT-AGE-01",
    title: "배터리 에이징 룸 고온 열폭주 위험",
    hazardFactor: "충방전 셀 단락 및 가스 누출",
    likelihood: 3,
    severity: 5,
    status: "DRAFT",
  },
];

const FALLBACK_TBMS: TbmRow[] = [
  {
    id: "tbm-1",
    plantCode: "P01",
    meetingDate: "2026-12-14",
    topic: "고전압 배터리 팩 취급 시 절연장구 착용 점검",
    attendeeCount: 14,
    leaderEmpNo: "EHS-001",
  },
];

function gradeBadge(score: number) {
  if (score >= 15) return { label: `HIGH (${score})`, cls: "bg-red-600 text-white" };
  if (score >= 8) return { label: `MEDIUM (${score})`, cls: "bg-amber-500 text-white" };
  return { label: `LOW (${score})`, cls: "bg-emerald-600 text-white" };
}

export default function SafetyPage() {
  const [tab, setTab] = useState<"risk" | "tbm">("risk");
  const [risks, setRisks] = useState<RiskRow[]>(FALLBACK_RISKS);
  const [tbms, setTbms] = useState<TbmRow[]>(FALLBACK_TBMS);
  const [title, setTitle] = useState("");
  const [hazardFactor, setHazardFactor] = useState("");
  const [likelihood, setLikelihood] = useState(3);
  const [severity, setSeverity] = useState(4);
  const [tbmTopic, setTbmTopic] = useState("");
  const [attendeeCount, setAttendeeCount] = useState(8);

  const loadData = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const [rList, tList] = await Promise.all([
        ehsFetch<RiskRow[]>(`/api/v1/ehs/risk-assessments${qs}`),
        ehsFetch<TbmRow[]>(`/api/v1/ehs/tbm${qs}`),
      ]);
      setRisks(rList);
      setTbms(tList);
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

  const addRisk = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || !hazardFactor.trim()) return;
    const plantCode = getActivePlantParam() ?? window.AX_USER?.plantCode ?? "P01";
    try {
      const created = await ehsFetch<RiskRow>("/api/v1/ehs/risk-assessments", {
        method: "POST",
        body: JSON.stringify({
          plantCode,
          workCenterCode: "LINE-01",
          title: title.trim(),
          hazardFactor: hazardFactor.trim(),
          likelihood,
          severity,
          mitigationPlan: "현장 안전조치 계획 수립",
        }),
      });
      setRisks((prev) => [created, ...prev]);
    } catch {
      setRisks((prev) => [
        {
          id: `ra-${Date.now()}`,
          plantCode,
          workCenterCode: "LINE-01",
          title: title.trim(),
          hazardFactor: hazardFactor.trim(),
          likelihood,
          severity,
          status: "DRAFT",
        },
        ...prev,
      ]);
    }
    setTitle("");
    setHazardFactor("");
  };

  const addTbm = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!tbmTopic.trim()) return;
    const plantCode = getActivePlantParam() ?? window.AX_USER?.plantCode ?? "P01";
    const meetingDate = new Date().toISOString().slice(0, 10);
    try {
      const created = await ehsFetch<TbmRow>("/api/v1/ehs/tbm", {
        method: "POST",
        body: JSON.stringify({
          plantCode,
          meetingDate,
          topic: tbmTopic.trim(),
          keyHazards: tbmTopic.trim(),
          attendeeCount,
        }),
      });
      setTbms((prev) => [created, ...prev]);
    } catch {
      setTbms((prev) => [
        {
          id: `tbm-${Date.now()}`,
          plantCode,
          meetingDate,
          topic: tbmTopic.trim(),
          attendeeCount,
          leaderEmpNo: window.AX_USER?.empNo ?? "EHS-001",
        },
        ...prev,
      ]);
    }
    setTbmTopic("");
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-bold">안전·보건 관리</h1>
          <p className="text-xs opacity-70 mt-1">
            공정별 위험성 평가(빈도×강도) 및 일일 작업전회의(TBM) 운영
          </p>
        </div>
        <div className="flex gap-2">
          <button
            type="button"
            onClick={() => setTab("risk")}
            className={`px-3 py-1.5 rounded text-xs font-bold ${
              tab === "risk" ? "bg-[#1976d2] text-white" : "border border-[var(--ax-border)]"
            }`}
          >
            위험성 평가 ({risks.length})
          </button>
          <button
            type="button"
            onClick={() => setTab("tbm")}
            className={`px-3 py-1.5 rounded text-xs font-bold ${
              tab === "tbm" ? "bg-[#1976d2] text-white" : "border border-[var(--ax-border)]"
            }`}
          >
            일일 TBM ({tbms.length})
          </button>
        </div>
      </div>

      {tab === "risk" ? (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
          <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
            <table className="w-full text-xs">
              <thead className="bg-[var(--ax-surface-alt)] text-left">
                <tr>
                  <th className="p-2.5">사업장</th>
                  <th className="p-2.5">공정/설비</th>
                  <th className="p-2.5">평가 제목</th>
                  <th className="p-2.5">위험 등급</th>
                  <th className="p-2.5">상태</th>
                </tr>
              </thead>
              <tbody>
                {risks.map((r) => {
                  const badge = gradeBadge(r.likelihood * r.severity);
                  return (
                    <tr key={r.id} className="border-t border-[var(--ax-border)]">
                      <td className="p-2.5 font-semibold">{r.plantCode}</td>
                      <td className="p-2.5">{r.workCenterCode ?? "-"}</td>
                      <td className="p-2.5">
                        <div className="font-medium">{r.title}</div>
                        <div className="opacity-65">{r.hazardFactor}</div>
                      </td>
                      <td className="p-2.5">
                        <span className={`px-2 py-0.5 rounded font-bold ${badge.cls}`}>
                          {badge.label}
                        </span>
                      </td>
                      <td className="p-2.5">{r.status}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>

          <form
            onSubmit={addRisk}
            className="p-4 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-3"
          >
            <h2 className="text-sm font-bold">위험성 평가 신규 등록</h2>
            <input
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="평가 제목"
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <textarea
              value={hazardFactor}
              onChange={(e) => setHazardFactor(e.target.value)}
              placeholder="유해·위험 요인"
              rows={3}
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <div className="grid grid-cols-2 gap-2 text-xs">
              <label className="space-y-1">
                <span>빈도 (1~5)</span>
                <input
                  type="number"
                  min={1}
                  max={5}
                  value={likelihood}
                  onChange={(e) => setLikelihood(Number(e.target.value))}
                  className="w-full p-1.5 rounded border border-[var(--ax-border)] bg-transparent"
                />
              </label>
              <label className="space-y-1">
                <span>강도 (1~5)</span>
                <input
                  type="number"
                  min={1}
                  max={5}
                  value={severity}
                  onChange={(e) => setSeverity(Number(e.target.value))}
                  className="w-full p-1.5 rounded border border-[var(--ax-border)] bg-transparent"
                />
              </label>
            </div>
            <button
              type="submit"
              className="w-full py-2 rounded bg-[#1976d2] text-white text-xs font-bold"
            >
              등록
            </button>
          </form>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
          <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
            <table className="w-full text-xs">
              <thead className="bg-[var(--ax-surface-alt)] text-left">
                <tr>
                  <th className="p-2.5">사업장</th>
                  <th className="p-2.5">일자</th>
                  <th className="p-2.5">TBM 주제</th>
                  <th className="p-2.5">참석 인원</th>
                  <th className="p-2.5">리더</th>
                </tr>
              </thead>
              <tbody>
                {tbms.map((t) => (
                  <tr key={t.id} className="border-t border-[var(--ax-border)]">
                    <td className="p-2.5 font-semibold">{t.plantCode}</td>
                    <td className="p-2.5">{t.meetingDate}</td>
                    <td className="p-2.5">{t.topic}</td>
                    <td className="p-2.5">{t.attendeeCount}명</td>
                    <td className="p-2.5">{t.leaderEmpNo}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <form
            onSubmit={addTbm}
            className="p-4 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-3"
          >
            <h2 className="text-sm font-bold">일일 TBM 등록</h2>
            <input
              value={tbmTopic}
              onChange={(e) => setTbmTopic(e.target.value)}
              placeholder="작업전회의 핵심 안전 주제"
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <label className="block text-xs space-y-1">
              <span>참석 인원</span>
              <input
                type="number"
                min={1}
                value={attendeeCount}
                onChange={(e) => setAttendeeCount(Number(e.target.value))}
                className="w-full p-1.5 rounded border border-[var(--ax-border)] bg-transparent"
              />
            </label>
            <button
              type="submit"
              className="w-full py-2 rounded bg-[#1976d2] text-white text-xs font-bold"
            >
              TBM 기록 저장
            </button>
          </form>
        </div>
      )}
    </div>
  );
}
