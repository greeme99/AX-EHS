"use client";
// AX-EHS 안전·보건 탭으로 위험성 평가, 일일 TBM, 고위험 작업허가(PTW) 상태 전이를 실 API와 연동한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam } from "@/lib/api";
import { downloadCsv } from "@/lib/csv";

interface RiskRow {
  id: string;
  plantCode: string;
  workCenterCode?: string | null;
  title: string;
  hazardFactor: string;
  likelihood: number;
  severity: number;
  status: string;
  workflowState?: string;
  rev?: number;
}

const RISK_STAGES = [
  "DRAFT",
  "PARTICIPATION",
  "ASSESSED",
  "ACTION_PLANNED",
  "ACTION_DONE",
  "VERIFIED",
  "APPROVED",
  "CLOSED",
] as const;

function nextRiskStage(current?: string): string | null {
  const idx = RISK_STAGES.indexOf((current ?? "DRAFT") as (typeof RISK_STAGES)[number]);
  if (idx === -1 || idx >= RISK_STAGES.length - 1) return null;
  return RISK_STAGES[idx + 1];
}

interface TbmRow {
  id: string;
  plantCode: string;
  meetingDate: string;
  topic: string;
  attendeeCount: number;
  leaderEmpNo: string;
}

interface WorkPermitRow {
  id: string;
  plantCode: string;
  permitType: string;
  workLocation: string;
  contractorPartnerCode?: string | null;
  status: "DRAFT" | "SUBMITTED" | "APPROVED" | "REJECTED" | "CLOSED";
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

const FALLBACK_PTWS: WorkPermitRow[] = [
  {
    id: "ptw-1",
    plantCode: "P01",
    permitType: "HIGH_VOLTAGE_BATTERY",
    workLocation: "충방전실 B동 2층",
    contractorPartnerCode: "PT-00005",
    status: "SUBMITTED",
  },
];

function gradeBadge(score: number) {
  if (score >= 15) return { label: `HIGH (${score})`, cls: "bg-red-600 text-white" };
  if (score >= 8) return { label: `MEDIUM (${score})`, cls: "bg-amber-500 text-white" };
  return { label: `LOW (${score})`, cls: "bg-emerald-600 text-white" };
}

export default function SafetyPage() {
  const [tab, setTab] = useState<"risk" | "tbm" | "ptw">("risk");
  const [risks, setRisks] = useState<RiskRow[]>(FALLBACK_RISKS);
  const [tbms, setTbms] = useState<TbmRow[]>(FALLBACK_TBMS);
  const [permits, setPermits] = useState<WorkPermitRow[]>(FALLBACK_PTWS);
  const [workflowMsg, setWorkflowMsg] = useState<string | null>(null);

  const [title, setTitle] = useState("");
  const [hazardFactor, setHazardFactor] = useState("");
  const [likelihood, setLikelihood] = useState(3);
  const [severity, setSeverity] = useState(4);

  const [tbmTopic, setTbmTopic] = useState("");
  const [attendeeCount, setAttendeeCount] = useState(8);

  const [permitType, setPermitType] = useState("HIGH_VOLTAGE_BATTERY");
  const [workLocation, setWorkLocation] = useState("");
  const [contractorCode, setContractorCode] = useState("");

  const loadData = useCallback(async () => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    try {
      const [rList, tList, pList] = await Promise.all([
        ehsFetch<RiskRow[]>(`/api/v1/ehs/risk-assessments${qs}`),
        ehsFetch<TbmRow[]>(`/api/v1/ehs/tbm${qs}`),
        ehsFetch<WorkPermitRow[]>(`/api/v1/ehs/work-permits${qs}`),
      ]);
      setRisks(rList);
      setTbms(tList);
      setPermits(pList);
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

  const generateAiDraft = async (risk: RiskRow) => {
    try {
      const res = await ehsFetch<{ rev: number; notice: string }>(
        `/api/v1/ehs/risk-workflow/${risk.id}/ai-draft`,
        { method: "POST" }
      );
      setWorkflowMsg(`[${risk.title}] AI 초안 추가됨 (rev ${res.rev}) — ${res.notice}`);
      await loadData();
    } catch (err) {
      setWorkflowMsg(err instanceof Error ? err.message : "AI 초안 생성 실패");
    }
  };

  const transitionStage = async (risk: RiskRow, to: string) => {
    try {
      const res = await ehsFetch<{ workflowState: string; rev: number }>(
        `/api/v1/ehs/risk-workflow/${risk.id}/transition`,
        {
          method: "POST",
          body: JSON.stringify({ to, baseRev: risk.rev ?? 1 }),
        }
      );
      setWorkflowMsg(`[${risk.title}] ${res.workflowState} 전이 완료 (rev ${res.rev})`);
      await loadData();
    } catch (err) {
      setWorkflowMsg(
        err instanceof Error
          ? `[가드/충돌] ${err.message}`
          : "상태 전이 조건을 충족하지 못했습니다."
      );
    }
  };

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

  const reviewRisk = async (id: string, nextStatus: "APPROVED" | "CLOSED") => {
    try {
      await ehsFetch(`/api/v1/ehs/risk-assessments/${id}/review`, {
        method: "POST",
        body: JSON.stringify({ nextStatus }),
      });
    } catch {
      // 폴백 상태 갱신 허용
    }
    setRisks((prev) =>
      prev.map((r) => (r.id === id ? { ...r, status: nextStatus } : r))
    );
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

  const addPermit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!workLocation.trim()) return;
    const plantCode = getActivePlantParam() ?? window.AX_USER?.plantCode ?? "P01";
    const now = new Date();
    const validFrom = now.toISOString();
    const validTo = new Date(now.getTime() + 8 * 3600 * 1000).toISOString();
    try {
      const created = await ehsFetch<WorkPermitRow>("/api/v1/ehs/work-permits", {
        method: "POST",
        body: JSON.stringify({
          plantCode,
          permitType,
          workLocation: workLocation.trim(),
          contractorPartnerCode: contractorCode.trim() || null,
          validFrom,
          validTo,
          safetyChecklist: { fireExtinguisher: true, gasMeasured: true },
        }),
      });
      setPermits((prev) => [created, ...prev]);
    } catch {
      setPermits((prev) => [
        {
          id: `ptw-${Date.now()}`,
          plantCode,
          permitType,
          workLocation: workLocation.trim(),
          contractorPartnerCode: contractorCode.trim() || null,
          status: "DRAFT",
        },
        ...prev,
      ]);
    }
    setWorkLocation("");
    setContractorCode("");
  };

  const transitionPermit = async (
    id: string,
    nextStatus: WorkPermitRow["status"]
  ) => {
    try {
      await ehsFetch(`/api/v1/ehs/work-permits/${id}/transition`, {
        method: "POST",
        body: JSON.stringify({ nextStatus }),
      });
    } catch {
      // 폴백 상태 갱신 허용
    }
    setPermits((prev) =>
      prev.map((p) => (p.id === id ? { ...p, status: nextStatus } : p))
    );
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between flex-wrap gap-2">
        <div>
          <h1 className="text-xl font-bold">안전·보건 관리</h1>
          <p className="text-xs opacity-70 mt-1">
            공정별 위험성 평가, 일일 작업전회의(TBM), 고위험 작업허가(PTW) 승인 워크플로우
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
          <button
            type="button"
            onClick={() => setTab("ptw")}
            className={`px-3 py-1.5 rounded text-xs font-bold ${
              tab === "ptw" ? "bg-[#1976d2] text-white" : "border border-[var(--ax-border)]"
            }`}
          >
            고위험 작업허가 PTW ({permits.length})
          </button>
          <button
            type="button"
            onClick={() => {
              if (tab === "risk") {
                downloadCsv(
                  "ax-ehs-risk-assessments.csv",
                  ["사업장", "공정", "제목", "위험요인", "빈도", "강도", "상태"],
                  risks.map((r) => [
                    r.plantCode,
                    r.workCenterCode ?? "",
                    r.title,
                    r.hazardFactor,
                    r.likelihood,
                    r.severity,
                    r.status,
                  ])
                );
              } else if (tab === "tbm") {
                downloadCsv(
                  "ax-ehs-tbm.csv",
                  ["사업장", "일자", "주제", "참석인원", "리더"],
                  tbms.map((t) => [
                    t.plantCode,
                    t.meetingDate,
                    t.topic,
                    t.attendeeCount,
                    t.leaderEmpNo,
                  ])
                );
              } else {
                downloadCsv(
                  "ax-ehs-work-permits.csv",
                  ["사업장", "작업유형", "작업구역", "도급사", "상태"],
                  permits.map((p) => [
                    p.plantCode,
                    p.permitType,
                    p.workLocation,
                    p.contractorPartnerCode ?? "자체",
                    p.status,
                  ])
                );
              }
            }}
            className="px-3 py-1.5 rounded border border-[var(--ax-border)] text-xs font-bold hover:bg-[var(--ax-surface-alt)]"
          >
            CSV 내보내기
          </button>
        </div>
      </div>

      {tab === "risk" ? (
        <div className="space-y-4">
          {workflowMsg ? (
            <div className="rounded-lg border border-blue-200 bg-blue-50 px-3 py-2 text-xs text-blue-800">
              {workflowMsg}
            </div>
          ) : null}
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
            <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
              <table className="w-full text-xs">
                <thead className="bg-[var(--ax-surface-alt)] text-left">
                  <tr>
                    <th className="p-2.5">사업장</th>
                    <th className="p-2.5">공정/설비</th>
                    <th className="p-2.5">평가 제목</th>
                    <th className="p-2.5">위험 등급</th>
                    <th className="p-2.5">8단계 워크플로우 (rev)</th>
                  </tr>
                </thead>
                <tbody>
                  {risks.map((r) => {
                    const badge = gradeBadge(r.likelihood * r.severity);
                    const wf = r.workflowState ?? r.status;
                    const next = nextRiskStage(wf);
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
                        <td className="p-2.5 space-x-1 space-y-1">
                          <div className="font-mono font-semibold text-[11px]">
                            {wf} <span className="opacity-60">v{r.rev ?? 1}</span>
                          </div>
                          <div className="flex flex-wrap gap-1">
                            {wf === "DRAFT" ? (
                              <button
                                type="button"
                                onClick={() => void generateAiDraft(r)}
                                className="px-2 py-0.5 rounded bg-indigo-600 text-white font-semibold"
                              >
                                AI 초안
                              </button>
                            ) : null}
                            {next ? (
                              <button
                                type="button"
                                onClick={() => void transitionStage(r, next)}
                                className="px-2 py-0.5 rounded bg-emerald-600 text-white font-semibold"
                              >
                                → {next}
                              </button>
                            ) : null}
                            {r.status === "DRAFT" ? (
                              <button
                                type="button"
                                onClick={() => void reviewRisk(r.id, "APPROVED")}
                                className="px-2 py-0.5 rounded border border-emerald-600 text-emerald-700 font-semibold"
                              >
                                빠른승인
                              </button>
                            ) : null}
                          </div>
                        </td>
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
        </div>
      ) : tab === "tbm" ? (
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
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
          <div className="lg:col-span-2 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] overflow-hidden">
            <table className="w-full text-xs">
              <thead className="bg-[var(--ax-surface-alt)] text-left">
                <tr>
                  <th className="p-2.5">사업장</th>
                  <th className="p-2.5">작업 유형</th>
                  <th className="p-2.5">작업 구역 / 도급사</th>
                  <th className="p-2.5">상태</th>
                  <th className="p-2.5">승인 전이</th>
                </tr>
              </thead>
              <tbody>
                {permits.map((p) => (
                  <tr key={p.id} className="border-t border-[var(--ax-border)]">
                    <td className="p-2.5 font-semibold">{p.plantCode}</td>
                    <td className="p-2.5 font-mono">{p.permitType}</td>
                    <td className="p-2.5">
                      <div className="font-medium">{p.workLocation}</div>
                      <div className="opacity-65">{p.contractorPartnerCode ?? "자체"}</div>
                    </td>
                    <td className="p-2.5 font-bold">{p.status}</td>
                    <td className="p-2.5 space-x-1">
                      {p.status === "DRAFT" ? (
                        <button
                          type="button"
                          onClick={() => void transitionPermit(p.id, "SUBMITTED")}
                          className="px-2 py-1 rounded bg-[#1976d2] text-white font-semibold"
                        >
                          상신
                        </button>
                      ) : null}
                      {p.status === "SUBMITTED" ? (
                        <>
                          <button
                            type="button"
                            onClick={() => void transitionPermit(p.id, "APPROVED")}
                            className="px-2 py-1 rounded bg-emerald-600 text-white font-semibold"
                          >
                            승인
                          </button>
                          <button
                            type="button"
                            onClick={() => void transitionPermit(p.id, "REJECTED")}
                            className="px-2 py-1 rounded bg-red-600 text-white font-semibold"
                          >
                            반려
                          </button>
                        </>
                      ) : null}
                      {p.status === "APPROVED" ? (
                        <button
                          type="button"
                          onClick={() => void transitionPermit(p.id, "CLOSED")}
                          className="px-2 py-1 rounded bg-slate-600 text-white font-semibold"
                        >
                          종료
                        </button>
                      ) : null}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <form
            onSubmit={addPermit}
            className="p-4 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-3"
          >
            <h2 className="text-sm font-bold">고위험 작업허가(PTW) 신청</h2>
            <select
              value={permitType}
              onChange={(e) => setPermitType(e.target.value)}
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            >
              <option value="HIGH_VOLTAGE_BATTERY">배터리 고전압 작업</option>
              <option value="HOT_WORK">화기 작업</option>
              <option value="CONFINED">밀폐 공간 작업</option>
              <option value="ELECTRICAL">전기 작업</option>
              <option value="WORKING_AT_HEIGHT">고소 작업</option>
            </select>
            <input
              value={workLocation}
              onChange={(e) => setWorkLocation(e.target.value)}
              placeholder="작업 구역 (예 충방전실 B동)"
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <input
              value={contractorCode}
              onChange={(e) => setContractorCode(e.target.value)}
              placeholder="도급 거래처코드 (선택, MDM)"
              className="w-full text-xs p-2 rounded border border-[var(--ax-border)] bg-transparent"
            />
            <button
              type="submit"
              className="w-full py-2 rounded bg-[#1976d2] text-white text-xs font-bold"
            >
              PTW 신청서 생성
            </button>
          </form>
        </div>
      )}
    </div>
  );
}
