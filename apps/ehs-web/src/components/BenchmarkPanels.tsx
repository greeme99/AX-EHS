"use client";
// 벤치마킹 Top 4 100% 보완 UI 패널(SAPA 자가진단·비상대응 훈련·LTIR/TRIR·ESG/RoHS 감사)을 제공한다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch, getActivePlantParam, reportSaveError } from "@/lib/api";

interface SapaItem {
  id: string;
  siteCode: string;
  clauseCode: string;
  title: string;
  category: string;
  checkDate: string | null;
  evidenceRef: string | null;
  status: string;
}

export function SapaChecksPanel() {
  const [rate, setRate] = useState<number>(0);
  const [items, setItems] = useState<SapaItem[]>([]);
  const [msg, setMsg] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const res = await ehsFetch<{
        complianceRatePct: number;
        items: SapaItem[];
      }>("/api/v1/ehs/compliance/sapa-checks");
      setRate(res.complianceRatePct);
      setItems(res.items);
    } catch {
      // 미인증 미리보기 시 빈 상태 유지
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const markEvidence = async (item: SapaItem) => {
    const ref = window.prompt(`[${item.clauseCode}] 증빙 문서코드를 입력하세요.`, item.evidenceRef ?? "DOC-45-01");
    if (!ref?.trim()) return;
    try {
      await ehsFetch(`/api/v1/ehs/compliance/sapa-checks/${item.id}/update`, {
        method: "POST",
        body: JSON.stringify({ evidenceRef: ref.trim() }),
      });
      setMsg(`${item.clauseCode} 이행 증빙(${ref.trim()}) 반영 완료`);
      await load();
    } catch (err) {
      setMsg(err instanceof Error ? err.message : "SAPA 갱신 실패");
    }
  };

  if (items.length === 0) return null;

  return (
    <section className="rounded-xl border border-slate-200 bg-white p-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-sm font-bold text-slate-900">
            중대재해처벌법 시행령 제4·5조 의무이행 자가진단 (이지스EHS 보완)
          </h2>
          <p className="text-xs text-slate-500">증빙 문서와 점검일이 모두 등록된 항목만 이행(COMPLIANT)으로 집계됩니다.</p>
        </div>
        <span className="rounded-full bg-emerald-100 px-3 py-1 text-xs font-bold text-emerald-800">
          이행률 {rate.toFixed(1)}%
        </span>
      </div>
      {msg && <div className="rounded bg-blue-50 px-3 py-1.5 text-xs text-blue-800">{msg}</div>}
      <div className="overflow-x-auto">
        <table className="w-full text-left text-xs">
          <thead className="bg-slate-50 text-slate-600">
            <tr>
              <th className="px-2 py-1.5">조항</th>
              <th className="px-2 py-1.5">분류</th>
              <th className="px-2 py-1.5">의무이행 항목</th>
              <th className="px-2 py-1.5">증빙</th>
              <th className="px-2 py-1.5">판정</th>
              <th className="px-2 py-1.5 text-right">관리</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {items.map((it) => (
              <tr key={it.id}>
                <td className="px-2 py-1.5 font-mono">{it.clauseCode}</td>
                <td className="px-2 py-1.5">{it.category}</td>
                <td className="px-2 py-1.5">{it.title}</td>
                <td className="px-2 py-1.5 font-mono">{it.evidenceRef ?? "-"}</td>
                <td className="px-2 py-1.5">
                  <span
                    className={`rounded px-1.5 py-0.5 font-semibold ${
                      it.status === "COMPLIANT"
                        ? "bg-emerald-100 text-emerald-700"
                        : "bg-red-100 text-red-700"
                    }`}
                  >
                    {it.status}
                  </span>
                </td>
                <td className="px-2 py-1.5 text-right">
                  <button
                    type="button"
                    onClick={() => void markEvidence(it)}
                    className="rounded border border-slate-300 px-2 py-0.5 hover:bg-slate-100"
                  >
                    증빙등록
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

interface DrillItem {
  id: string;
  plantCode: string;
  scenarioType: string;
  title: string;
  drillDate: string;
  participantCnt: number;
  result: string;
}

export function EmergencyDrillsPanel() {
  const [drills, setDrills] = useState<DrillItem[]>([]);
  const [scenario, setScenario] = useState("BATTERY_THERMAL");
  const [title, setTitle] = useState("");
  const [participants, setParticipants] = useState(12);

  const load = useCallback(async () => {
    try {
      const plant = getActivePlantParam();
      const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
      const list = await ehsFetch<DrillItem[]>(`/api/v1/ehs/emergency-drills${qs}`);
      setDrills(list);
    } catch {
      // 미인증 시 무시
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim()) return;
    const plantCode = getActivePlantParam() ?? "P01";
    try {
      await ehsFetch("/api/v1/ehs/emergency-drills", {
        method: "POST",
        body: JSON.stringify({
          plantCode,
          scenarioType: scenario,
          title: title.trim(),
          participantCnt: participants,
          result: "PASS",
        }),
      });
      setTitle("");
      await load();
    } catch (err) {
      reportSaveError(err);
      return;
    }
  };

  return (
    <section className="rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-4 space-y-3">
      <h2 className="text-sm font-bold">
        비상 대응 체크리스트 · 모의훈련 이력 (SK쉴더스 SUMiT 보완 · MQTT 브리지 :4151/api/v1/ingest/mqtt-bridge)
      </h2>
      <form onSubmit={submit} className="flex flex-wrap gap-2 text-xs">
        <select
          value={scenario}
          onChange={(e) => setScenario(e.target.value)}
          className="rounded border border-[var(--ax-border)] bg-transparent px-2 py-1.5"
        >
          <option value="BATTERY_THERMAL">배터리 열폭주</option>
          <option value="CHEMICAL_SPILL">화학물질 누출</option>
          <option value="FIRE">화재 비상대피</option>
          <option value="CONFINED_RESCUE">밀폐공간 구조</option>
          <option value="POWER_OUTAGE">정전 복구</option>
        </select>
        <input
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          placeholder="훈련 제목 (예: 에이징룸 열폭주 초기진압 훈련)"
          className="flex-1 min-w-[200px] rounded border border-[var(--ax-border)] bg-transparent px-2 py-1.5"
        />
        <input
          type="number"
          min={1}
          value={participants}
          onChange={(e) => setParticipants(Number(e.target.value))}
          className="w-20 rounded border border-[var(--ax-border)] bg-transparent px-2 py-1.5"
        />
        <button type="submit" className="rounded bg-[#1976d2] px-3 py-1.5 font-bold text-white">
          훈련 기록
        </button>
      </form>
      {drills.length > 0 ? (
        <table className="w-full text-left text-xs">
          <thead className="bg-[var(--ax-surface-alt)]">
            <tr>
              <th className="p-2">사업장</th>
              <th className="p-2">시나리오</th>
              <th className="p-2">훈련명</th>
              <th className="p-2">인원</th>
              <th className="p-2">일자</th>
              <th className="p-2">결과</th>
            </tr>
          </thead>
          <tbody>
            {drills.map((d) => (
              <tr key={d.id} className="border-t border-[var(--ax-border)]">
                <td className="p-2 font-semibold">{d.plantCode}</td>
                <td className="p-2 font-mono">{d.scenarioType}</td>
                <td className="p-2">{d.title}</td>
                <td className="p-2">{d.participantCnt}명</td>
                <td className="p-2 font-mono">{d.drillDate}</td>
                <td className="p-2 font-bold text-emerald-600">{d.result}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <p className="text-xs opacity-65">등록된 모의훈련 이력이 없습니다.</p>
      )}
    </section>
  );
}

export function SafetyRatesBar() {
  const [rates, setRates] = useState<{
    trir: number;
    ltir: number;
    nearMisses: number;
    totalLostDays: number;
  } | null>(null);

  useEffect(() => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    ehsFetch<{ trir: number; ltir: number; nearMisses: number; totalLostDays: number }>(
      `/api/v1/ehs/analytics/safety-rates${qs}`
    )
      .then(setRates)
      .catch(() => setRates(null));
  }, []);

  if (!rates) return null;

  return (
    <div className="grid grid-cols-2 md:grid-cols-4 gap-3 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-3 text-xs">
      <div>
        <div className="opacity-65">TRIR (총 기록재해율)</div>
        <div className="text-lg font-bold text-blue-700">{rates.trir.toFixed(2)}</div>
      </div>
      <div>
        <div className="opacity-65">LTIR (휴업재해율)</div>
        <div className="text-lg font-bold text-amber-700">{rates.ltir.toFixed(2)}</div>
      </div>
      <div>
        <div className="opacity-65">아차사고 발굴</div>
        <div className="text-lg font-bold">{rates.nearMisses}건</div>
      </div>
      <div>
        <div className="opacity-65">누적 휴업일수</div>
        <div className="text-lg font-bold">{rates.totalLostDays}일</div>
      </div>
    </div>
  );
}

export function EsgAuditBar() {
  const [audit, setAudit] = useState<{
    rohsRatePct: number;
    reachSvhcCount: number;
    isoComplianceRatePct: number;
    wasteManifests: number;
    emissionRecords: number;
  } | null>(null);

  useEffect(() => {
    const plant = getActivePlantParam();
    const qs = plant ? `?plantCode=${encodeURIComponent(plant)}` : "";
    ehsFetch<{
      rohsRatePct: number;
      reachSvhcCount: number;
      isoComplianceRatePct: number;
      wasteManifests: number;
      emissionRecords: number;
    }>(`/api/v1/ehs/analytics/esg-audit${qs}`)
      .then(setAudit)
      .catch(() => setAudit(null));
  }, []);

  if (!audit) return null;

  return (
    <div className="grid grid-cols-2 md:grid-cols-5 gap-3 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-3 text-xs">
      <div>
        <div className="opacity-65">RoHS 적합률</div>
        <div className="text-lg font-bold text-emerald-700">{audit.rohsRatePct.toFixed(1)}%</div>
      </div>
      <div>
        <div className="opacity-65">REACH SVHC 물질</div>
        <div className="text-lg font-bold text-amber-700">{audit.reachSvhcCount}종</div>
      </div>
      <div>
        <div className="opacity-65">ISO 서류 준수율</div>
        <div className="text-lg font-bold text-blue-700">{audit.isoComplianceRatePct.toFixed(1)}%</div>
      </div>
      <div>
        <div className="opacity-65">폐기물 인계서</div>
        <div className="text-lg font-bold">{audit.wasteManifests}건</div>
      </div>
      <div>
        <div className="opacity-65">배출 실적 기록</div>
        <div className="text-lg font-bold">{audit.emissionRecords}건</div>
      </div>
    </div>
  );
}
