"use client";
// 법령 개정 자동 확인(law.go.kr + Gemini 요약) 및 ISO 45001/14001 법정서류 주기 알림 화면이다.

import { useCallback, useEffect, useState } from "react";
import { AttachmentPanel } from "@/components/AttachmentPanel";
import { ehsFetch } from "@/lib/api";
import { downloadCsv } from "@/lib/csv";
import { SapaChecksPanel } from "@/components/BenchmarkPanels";

interface Dashboard {
  todayKst: string;
  lawApiConfigured: boolean;
  geminiConfigured: boolean;
  schedulerEnabled: boolean;
  syncHourKst: number;
  totalDocs: number;
  overdueDocs: number;
  lawChangedDocs: number;
  dueSoonDocs: number;
  draftDocs: number;
  totalLaws: number;
  changedLaws: number;
  failedLaws: number;
}

interface IsoDoc {
  id: string;
  docCode: string;
  siteCode: string;
  title: string;
  isoStd: string;
  isoClause: string;
  legalBasis: string;
  cycleType: string;
  lastCompletedDate: string | null;
  nextDueDate: string | null;
  dDay: number | null;
  ownerEmpNo: string;
  managerEmpNo: string;
  baseStatus: "NORMAL" | "DUE_SOON" | "OVERDUE";
  lawFlag: "NONE" | "LAW_CHANGED";
  notifiedStage: number;
  priority: number;
  needsVerification: boolean;
  relatedLawIds: string[];
  note: string;
}

interface LawMaster {
  lawId: string;
  lawName: string;
  kind: string;
  ministry: string;
  category: string;
  knownMst: string | null;
  knownEffectiveDate: string | null;
  knownPendingMst: string | null;
  knownPendingEffective: string | null;
  updateStatus: string;
  lastCheckedAt: string | null;
  lastError: string | null;
}

interface LawUpdate {
  id: string;
  lawId: string;
  lawName: string;
  detectedStatus: string;
  prevMst: string | null;
  newMst: string;
  effectiveDate: string | null;
  originalUrl: string;
  aiSummary: {
    summary?: string[];
    obligations?: string[];
    doc_impact?: string[];
    confidence?: string;
  } | null;
  createdAt: string;
  disclaimer: string;
}

interface LawCandidate {
  match: string;
  lawId: string;
  mst: string;
  lawName: string;
  kind: string;
  ministry: string;
  effectiveDate: string;
}

type SubTab = "docs" | "updates" | "laws";

function baseBadgeClass(status: string) {
  if (status === "OVERDUE") return "bg-red-100 text-red-700 border-red-200";
  if (status === "DUE_SOON") return "bg-amber-100 text-amber-800 border-amber-200";
  return "bg-emerald-50 text-emerald-700 border-emerald-200";
}

function lawStatusClass(status: string) {
  if (status === "CHECK_FAILED") return "bg-red-100 text-red-700";
  if (status === "ENFORCED") return "bg-orange-100 text-orange-800";
  if (status === "PROMULGATED") return "bg-indigo-100 text-indigo-800";
  return "bg-slate-100 text-slate-700";
}

export default function CompliancePage() {
  const [subTab, setSubTab] = useState<SubTab>("docs");
  const [dashboard, setDashboard] = useState<Dashboard | null>(null);
  const [docs, setDocs] = useState<IsoDoc[]>([]);
  const [laws, setLaws] = useState<LawMaster[]>([]);
  const [updates, setUpdates] = useState<LawUpdate[]>([]);
  const [siteFilter, setSiteFilter] = useState<string>("ALL");
  const [selectedDoc, setSelectedDoc] = useState<IsoDoc | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  // 후보 검색
  const [searchQuery, setSearchQuery] = useState("산업안전보건법");
  const [searchCategory, setSearchCategory] = useState("안전보건");
  const [candidates, setCandidates] = useState<LawCandidate[]>([]);
  const [searchMode, setSearchMode] = useState<string>("");

  const loadAll = useCallback(async () => {
    try {
      const siteQs = siteFilter === "ALL" ? "" : `?siteCode=${siteFilter}`;
      const [d, docList, lawList, updList] = await Promise.all([
        ehsFetch<Dashboard>("/api/v1/ehs/compliance/dashboard"),
        ehsFetch<IsoDoc[]>(`/api/v1/ehs/compliance/iso-docs${siteQs}`),
        ehsFetch<LawMaster[]>("/api/v1/ehs/compliance/laws"),
        ehsFetch<LawUpdate[]>("/api/v1/ehs/compliance/laws/updates"),
      ]);
      setDashboard(d);
      setDocs(docList);
      setLaws(lawList);
      setUpdates(updList);
    } catch (err) {
      setNotice(
        err instanceof Error
          ? err.message
          : "SSO 로그인 후 법령·ISO 데이터를 조회할 수 있습니다."
      );
    }
  }, [siteFilter]);

  useEffect(() => {
    loadAll();
  }, [loadAll]);

  async function handleComplete(doc: IsoDoc) {
    try {
      const res = await ehsFetch<{ nextDueDate: string | null }>(
        `/api/v1/ehs/compliance/iso-docs/${doc.id}/complete`,
        {
          method: "POST",
          body: JSON.stringify({ comment: "정책 B 고정 주기 완료 처리" }),
        }
      );
      setNotice(
        `${doc.docCode} 완료 처리됨 (차기 만기일: ${res.nextDueDate ?? "EVENT"})`
      );
      await loadAll();
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "완료 처리 실패");
    }
  }

  async function handleAckLaw(doc: IsoDoc, decision: "NO_IMPACT" | "REVISED") {
    const comment = window.prompt(
      `[${doc.docCode}] 개정 확인 사유를 입력하세요 (${decision}).`,
      decision === "NO_IMPACT" ? "해당 사업장 영향 없음" : "사내 절차서 개정 반영"
    );
    if (!comment?.trim()) return;
    try {
      await ehsFetch(`/api/v1/ehs/compliance/iso-docs/${doc.id}/ack-law`, {
        method: "POST",
        body: JSON.stringify({ decision, comment: comment.trim() }),
      });
      setNotice(`${doc.docCode} 개정 확인 해제(${decision}) 완료`);
      await loadAll();
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "개정 확인 해제 실패");
    }
  }

  async function handleSearchLaws(e: React.FormEvent) {
    e.preventDefault();
    try {
      const res = await ehsFetch<{
        mode: string;
        message?: string;
        items: LawCandidate[];
      }>("/api/v1/ehs/compliance/laws/search", {
        method: "POST",
        body: JSON.stringify({ query: searchQuery }),
      });
      setSearchMode(res.mode);
      setCandidates(res.items);
      if (res.message) setNotice(res.message);
      else setNotice(`후보 법령 ${res.items.length}건 조회됨 (${res.mode})`);
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "법령 검색 실패");
    }
  }

  async function handleConfirmLaw(c: LawCandidate) {
    try {
      await ehsFetch("/api/v1/ehs/compliance/laws/confirm", {
        method: "POST",
        body: JSON.stringify({
          lawId: c.lawId,
          lawName: c.lawName,
          kind: c.kind,
          ministry: c.ministry,
          category: searchCategory,
        }),
      });
      setNotice(`${c.lawName} (${c.lawId}) 확정 등록됨`);
      await loadAll();
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "법령 확정 실패");
    }
  }

  async function handleSyncLaws() {
    try {
      const res = await ehsFetch<{
        mode: string;
        checked: number;
        baselineSet: number;
        changed: number;
        failed: number;
      }>("/api/v1/ehs/compliance/sync-laws", { method: "POST" });
      setNotice(
        `법령 동기화(${res.mode}): 대상 ${res.checked} / 기준선 ${res.baselineSet} / 변경 ${res.changed} / 실패 ${res.failed}`
      );
      await loadAll();
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "법령 동기화 실패");
    }
  }

  async function handleDailyCheck() {
    try {
      const res = await ehsFetch<{
        checked: number;
        overdue: number;
        notified: number;
      }>("/api/v1/ehs/compliance/daily-check", { method: "POST" });
      setNotice(
        `일일 만기 점검: 대상 ${res.checked} / 지연 ${res.overdue} / 신규 알림 ${res.notified}`
      );
      await loadAll();
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "일일 점검 실패");
    }
  }

  function exportCsv() {
    downloadCsv(
      "ax-ehs-iso-docs.csv",
      [
        "코드",
        "사업장",
        "서류명",
        "ISO표준",
        "조항",
        "근거법령",
        "주기",
        "차기만기일",
        "D-Day",
        "날짜상태",
        "개정플래그",
        "담당자",
        "검증필요",
      ],
      docs.map((d) => [
        d.docCode,
        d.siteCode,
        d.title,
        d.isoStd,
        d.isoClause,
        d.legalBasis,
        d.cycleType,
        d.nextDueDate ?? "",
        d.dDay ?? "",
        d.baseStatus,
        d.lawFlag,
        d.ownerEmpNo,
        d.needsVerification ? "Y" : "N",
      ])
    );
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold text-slate-900">
            법령 개정 자동 확인 · ISO 45001/14001 법정서류 알림
          </h1>
          <p className="text-sm text-slate-600">
            날짜 상태(base_status)와 개정 플래그(law_flag) 분리 · 정책 B 고정 주기 만기 재계산
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            onClick={handleSyncLaws}
            className="rounded-lg bg-slate-900 px-3 py-1.5 text-xs font-medium text-white hover:bg-slate-700"
          >
            법령 동기화 실행
          </button>
          <button
            onClick={handleDailyCheck}
            className="rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:bg-slate-50"
          >
            D-Day 점검 실행
          </button>
          <button
            onClick={exportCsv}
            className="rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 hover:bg-slate-50"
          >
            CSV 내보내기
          </button>
        </div>
      </div>

      {notice && (
        <div className="rounded-lg border border-blue-200 bg-blue-50 px-3 py-2 text-xs text-blue-800">
          {notice}
        </div>
      )}

      {/* KPI 카드 */}
      <div className="grid grid-cols-2 gap-3 md:grid-cols-5">
        <div className="rounded-xl border border-slate-200 bg-white p-3">
          <div className="text-xs text-slate-500">지연(OVERDUE)</div>
          <div className="mt-1 text-2xl font-bold text-red-600">
            {dashboard?.overdueDocs ?? "-"}
          </div>
        </div>
        <div className="rounded-xl border border-slate-200 bg-white p-3">
          <div className="text-xs text-slate-500">개정 재검토</div>
          <div className="mt-1 text-2xl font-bold text-indigo-600">
            {dashboard?.lawChangedDocs ?? "-"}
          </div>
        </div>
        <div className="rounded-xl border border-slate-200 bg-white p-3">
          <div className="text-xs text-slate-500">만기 임박(D-30)</div>
          <div className="mt-1 text-2xl font-bold text-amber-600">
            {dashboard?.dueSoonDocs ?? "-"}
          </div>
        </div>
        <div className="rounded-xl border border-slate-200 bg-white p-3">
          <div className="text-xs text-slate-500">추적 법령 / 실패</div>
          <div className="mt-1 text-2xl font-bold text-slate-900">
            {dashboard ? `${dashboard.totalLaws} / ${dashboard.failedLaws}` : "-"}
          </div>
        </div>
        <div className="rounded-xl border border-slate-200 bg-white p-3">
          <div className="text-xs text-slate-500">연동 상태</div>
          <div className="mt-1 flex flex-wrap gap-1 text-[11px]">
            <span
              className={`rounded px-1.5 py-0.5 ${
                dashboard?.lawApiConfigured
                  ? "bg-emerald-100 text-emerald-700"
                  : "bg-slate-100 text-slate-600"
              }`}
            >
              LAW_OC {dashboard?.lawApiConfigured ? "ON" : "대기"}
            </span>
            <span
              className={`rounded px-1.5 py-0.5 ${
                dashboard?.geminiConfigured
                  ? "bg-emerald-100 text-emerald-700"
                  : "bg-slate-100 text-slate-600"
              }`}
            >
              Gemini {dashboard?.geminiConfigured ? "ON" : "대기"}
            </span>
          </div>
        </div>
      </div>

      {/* 서브 탭 */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-200">
        <div className="flex gap-2">
          {(
            [
              ["docs", "ISO 법정서류"],
              ["updates", "법령 개정 이력"],
              ["laws", "법령ID 검수·관리"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              onClick={() => setSubTab(id)}
              className={`border-b-2 px-3 py-2 text-sm font-medium ${
                subTab === id
                  ? "border-slate-900 text-slate-900"
                  : "border-transparent text-slate-500 hover:text-slate-800"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
        {subTab === "docs" && (
          <select
            value={siteFilter}
            onChange={(e) => setSiteFilter(e.target.value)}
            className="mb-1 rounded border border-slate-300 bg-white px-2 py-1 text-xs"
          >
            <option value="ALL">전체 사업장</option>
            <option value="P01">P01 국내 1공장</option>
            <option value="P02">P02 국내 2공장</option>
            <option value="P03">P03 국내 3공장</option>
            <option value="P04">P04 중국</option>
            <option value="P05">P05 베트남</option>
            <option value="P06">P06 미국</option>
            <option value="P07">P07 멕시코</option>
          </select>
        )}
      </div>

      {/* 1. ISO 법정서류 */}
      {subTab === "docs" && (
        <div className="space-y-4">
          <div className="overflow-x-auto rounded-xl border border-slate-200 bg-white">
            <table className="w-full text-left text-xs">
              <thead className="border-b border-slate-200 bg-slate-50 text-slate-600">
                <tr>
                  <th className="px-3 py-2">우선순위 / 상태</th>
                  <th className="px-3 py-2">사업장 / 코드</th>
                  <th className="px-3 py-2">서류명 (ISO 조항)</th>
                  <th className="px-3 py-2">주기</th>
                  <th className="px-3 py-2">차기 만기일 (D-Day)</th>
                  <th className="px-3 py-2">담당자</th>
                  <th className="px-3 py-2 text-right">조치</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {docs.map((doc) => (
                  <tr key={doc.id} className="hover:bg-slate-50">
                    <td className="px-3 py-2">
                      <div className="flex flex-wrap gap-1">
                        <span
                          className={`rounded border px-1.5 py-0.5 font-medium ${baseBadgeClass(
                            doc.baseStatus
                          )}`}
                        >
                          {doc.baseStatus}
                        </span>
                        {doc.lawFlag === "LAW_CHANGED" && (
                          <span className="rounded border border-indigo-200 bg-indigo-100 px-1.5 py-0.5 font-medium text-indigo-800">
                            LAW_CHANGED
                          </span>
                        )}
                      </div>
                    </td>
                    <td className="px-3 py-2 font-mono text-[11px]">
                      {doc.siteCode} · {doc.docCode}
                    </td>
                    <td className="px-3 py-2">
                      <div className="font-medium text-slate-900">
                        {doc.title}{" "}
                        {doc.needsVerification && (
                          <span className="ml-1 rounded bg-amber-50 px-1 text-[10px] text-amber-700">
                            [검증]
                          </span>
                        )}
                      </div>
                      <div className="text-[11px] text-slate-500">
                        ISO {doc.isoStd} · {doc.isoClause} · {doc.legalBasis}
                      </div>
                    </td>
                    <td className="px-3 py-2">{doc.cycleType}</td>
                    <td className="px-3 py-2 font-mono">
                      {doc.nextDueDate ? (
                        <>
                          {doc.nextDueDate}{" "}
                          <span className="text-slate-500">
                            (
                            {doc.dDay === null
                              ? "-"
                              : doc.dDay < 0
                              ? `D+${Math.abs(doc.dDay)}`
                              : `D-${doc.dDay}`}
                            )
                          </span>
                        </>
                      ) : (
                        <span className="text-slate-400">EVENT</span>
                      )}
                    </td>
                    <td className="px-3 py-2">{doc.ownerEmpNo || "미지정"}</td>
                    <td className="px-3 py-2 text-right">
                      <div className="flex justify-end gap-1">
                        <button
                          onClick={() => setSelectedDoc(doc)}
                          className="rounded border border-slate-300 px-2 py-1 text-[11px] hover:bg-slate-100"
                        >
                          증빙
                        </button>
                        <button
                          onClick={() => handleComplete(doc)}
                          className="rounded bg-emerald-600 px-2 py-1 text-[11px] text-white hover:bg-emerald-700"
                        >
                          완료
                        </button>
                        {doc.lawFlag === "LAW_CHANGED" && (
                          <button
                            onClick={() => handleAckLaw(doc, "NO_IMPACT")}
                            className="rounded bg-indigo-600 px-2 py-1 text-[11px] text-white hover:bg-indigo-700"
                          >
                            개정확인
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                ))}
                {docs.length === 0 && (
                  <tr>
                    <td
                      colSpan={7}
                      className="px-3 py-6 text-center text-slate-400"
                    >
                      표시할 ISO 법정서류가 없습니다.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>

          {selectedDoc && (
            <div className="rounded-xl border border-slate-200 bg-white p-4">
              <div className="mb-2 flex items-center justify-between">
                <h2 className="text-sm font-semibold">
                  [{selectedDoc.docCode}] {selectedDoc.title} — 법정 증빙 첨부
                </h2>
                <button
                  onClick={() => setSelectedDoc(null)}
                  className="text-xs text-slate-500 hover:text-slate-800"
                >
                  닫기
                </button>
              </div>
              <AttachmentPanel
                entityType="ISO_DOC"
                entityId={selectedDoc.id}
                plantCode={selectedDoc.siteCode}
                title="ISO 법정서류 증빙 파일"
              />
            </div>
          )}
        </div>
      )}

      {/* 2. 법령 개정 이력 */}
      {subTab === "updates" && (
        <div className="space-y-3">
          {updates.map((u) => (
            <div
              key={u.id}
              className="rounded-xl border border-slate-200 bg-white p-4"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span
                    className={`rounded px-2 py-0.5 text-xs font-medium ${lawStatusClass(
                      u.detectedStatus
                    )}`}
                  >
                    {u.detectedStatus}
                  </span>
                  <span className="font-semibold text-slate-900">
                    {u.lawName}
                  </span>
                  <span className="font-mono text-xs text-slate-500">
                    MST {u.prevMst ?? "-"} → {u.newMst}
                  </span>
                </div>
                <div className="flex items-center gap-2 text-xs">
                  <span className="rounded bg-amber-50 px-2 py-0.5 text-amber-800">
                    {u.disclaimer}
                  </span>
                  <a
                    href={u.originalUrl}
                    target="_blank"
                    rel="noreferrer"
                    className="text-blue-600 underline"
                  >
                    법제처 원문
                  </a>
                </div>
              </div>
              {u.aiSummary && (
                <div className="mt-3 grid gap-2 text-xs text-slate-700 md:grid-cols-3">
                  <div>
                    <div className="font-semibold text-slate-900">핵심 요약</div>
                    <ul className="mt-1 list-disc pl-4">
                      {(u.aiSummary.summary ?? []).map((s, i) => (
                        <li key={i}>{s}</li>
                      ))}
                    </ul>
                  </div>
                  <div>
                    <div className="font-semibold text-slate-900">신규/변경 의무</div>
                    <ul className="mt-1 list-disc pl-4">
                      {(u.aiSummary.obligations ?? []).map((s, i) => (
                        <li key={i}>{s}</li>
                      ))}
                    </ul>
                  </div>
                  <div>
                    <div className="font-semibold text-slate-900">
                      영향 서류 (신뢰도: {u.aiSummary.confidence ?? "low"})
                    </div>
                    <ul className="mt-1 list-disc pl-4">
                      {(u.aiSummary.doc_impact ?? []).map((s, i) => (
                        <li key={i}>{s}</li>
                      ))}
                    </ul>
                  </div>
                </div>
              )}
            </div>
          ))}
          {updates.length === 0 && (
            <div className="rounded-xl border border-slate-200 bg-white p-6 text-center text-sm text-slate-400">
              감지된 법령 개정 이력이 없습니다. (최초 동기화는 기준선 설정으로 알림 0건)
            </div>
          )}
        </div>
      )}

      {/* 3. 법령ID 검수·관리 */}
      {subTab === "laws" && (
        <div className="space-y-4">
          <form
            onSubmit={handleSearchLaws}
            className="flex flex-wrap items-end gap-2 rounded-xl border border-slate-200 bg-white p-4"
          >
            <div className="flex-1 min-w-[220px]">
              <label className="block text-xs text-slate-600">
                국가법령정보 법령명 검색 (법·시행령·시행규칙 개별 검색)
              </label>
              <input
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="mt-1 w-full rounded border border-slate-300 px-3 py-1.5 text-sm"
                placeholder="예: 산업안전보건법 시행령"
              />
            </div>
            <div>
              <label className="block text-xs text-slate-600">분류</label>
              <select
                value={searchCategory}
                onChange={(e) => setSearchCategory(e.target.value)}
                className="mt-1 rounded border border-slate-300 bg-white px-2 py-1.5 text-sm"
              >
                <option value="안전보건">안전보건</option>
                <option value="화학">화학</option>
                <option value="환경">환경</option>
                <option value="소방·에너지">소방·에너지</option>
              </select>
            </div>
            <button
              type="submit"
              className="rounded-lg bg-slate-900 px-4 py-1.5 text-sm font-medium text-white hover:bg-slate-700"
            >
              후보 검색
            </button>
          </form>

          {candidates.length > 0 && (
            <div className="overflow-x-auto rounded-xl border border-blue-200 bg-white">
              <div className="border-b border-blue-100 bg-blue-50 px-3 py-1.5 text-xs text-blue-800">
                검색 결과 ({searchMode}) — 정확 일치 여부를 사람 검수 후 확정하세요.
              </div>
              <table className="w-full text-left text-xs">
                <thead className="border-b border-slate-200 bg-slate-50">
                  <tr>
                    <th className="px-3 py-2">일치</th>
                    <th className="px-3 py-2">법령ID</th>
                    <th className="px-3 py-2">법령명</th>
                    <th className="px-3 py-2">구분 / 소관</th>
                    <th className="px-3 py-2">시행일</th>
                    <th className="px-3 py-2 text-right">등록</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {candidates.map((c) => (
                    <tr key={`${c.lawId}-${c.mst}`}>
                      <td className="px-3 py-2 font-semibold">{c.match}</td>
                      <td className="px-3 py-2 font-mono">{c.lawId}</td>
                      <td className="px-3 py-2">{c.lawName}</td>
                      <td className="px-3 py-2">
                        {c.kind} · {c.ministry}
                      </td>
                      <td className="px-3 py-2 font-mono">{c.effectiveDate}</td>
                      <td className="px-3 py-2 text-right">
                        <button
                          onClick={() => handleConfirmLaw(c)}
                          className="rounded bg-blue-600 px-2 py-1 text-[11px] text-white hover:bg-blue-700"
                        >
                          확정 등록
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}

          <div className="overflow-x-auto rounded-xl border border-slate-200 bg-white">
            <table className="w-full text-left text-xs">
              <thead className="border-b border-slate-200 bg-slate-50 text-slate-600">
                <tr>
                  <th className="px-3 py-2">상태</th>
                  <th className="px-3 py-2">법령ID</th>
                  <th className="px-3 py-2">법령명</th>
                  <th className="px-3 py-2">현행 MST / 시행일</th>
                  <th className="px-3 py-2">시행예정 MST</th>
                  <th className="px-3 py-2">오류 / 최근 확인</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {laws.map((l) => (
                  <tr key={l.lawId}>
                    <td className="px-3 py-2">
                      <span
                        className={`rounded px-1.5 py-0.5 font-medium ${lawStatusClass(
                          l.updateStatus
                        )}`}
                      >
                        {l.updateStatus}
                      </span>
                    </td>
                    <td className="px-3 py-2 font-mono">{l.lawId}</td>
                    <td className="px-3 py-2">
                      <div className="font-medium text-slate-900">
                        {l.lawName}
                      </div>
                      <div className="text-[11px] text-slate-500">
                        {l.category} · {l.kind} · {l.ministry}
                      </div>
                    </td>
                    <td className="px-3 py-2 font-mono">
                      {l.knownMst ?? "기준선 대기"}
                      {l.knownEffectiveDate ? ` (${l.knownEffectiveDate})` : ""}
                    </td>
                    <td className="px-3 py-2 font-mono">
                      {l.knownPendingMst ?? "-"}
                    </td>
                    <td className="px-3 py-2 text-[11px] text-slate-500">
                      {l.lastError ?? l.lastCheckedAt ?? "-"}
                    </td>
                  </tr>
                ))}
                {laws.length === 0 && (
                  <tr>
                    <td
                      colSpan={6}
                      className="px-3 py-6 text-center text-slate-400"
                    >
                      확정된 추적 대상 법령이 없습니다. 상단에서 법령ID를 검색해 확정하세요.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </div>
      )}
      <SapaChecksPanel />
    </div>
  );
}
