"use client";
// 위험성평가 항목(AI 제안 검토·대책·잔여 위험)과 근로자 참여를 입력한다. 단계 전이 가드는 서버가 판정한다.

import { useState } from "react";
import { ehsFetch, reportSaveError } from "@/lib/api";

export type RiskItem = Record<string, unknown> & { itemId: string };
export type Participation = { step: string; kind: string; name: string; at: string };

export type RiskDetail = {
  id: string;
  title: string;
  likelihood: number;
  severity: number;
  workflowState?: string;
  rev?: number;
  items?: RiskItem[];
  participation?: Participation[];
};

const STEPS = [
  ["IDENTIFY", "위험 파악"],
  ["DECIDE", "위험성 결정"],
  ["PLAN", "대책 수립"],
  ["VERIFY", "이행 후 확인"],
] as const;

const INPUT = "w-full rounded border border-[var(--ax-border)] bg-transparent p-1.5";

export function RiskReviewPanel({ risk, onSaved, onClose }: { risk: RiskDetail; onSaved: () => Promise<void>; onClose: () => void }) {
  const [items, setItems] = useState<RiskItem[]>(risk.items ?? []);
  const [participation, setParticipation] = useState<Participation[]>(risk.participation ?? []);
  const [step, setStep] = useState<string>("IDENTIFY");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const state = risk.workflowState ?? "DRAFT";
  const locked = state === "APPROVED" || state === "CLOSED" || state === "CANCELLED";

  const patch = (index: number, key: string, value: unknown) =>
    setItems((prev) => prev.map((it, i) => (i === index ? { ...it, [key]: value } : it)));

  const save = async (body: Record<string, unknown>) => {
    setBusy(true);
    try {
      await ehsFetch(`/api/v1/ehs/risk-workflow/${risk.id}/items`, {
        method: "POST",
        body: JSON.stringify({ baseRev: risk.rev ?? 1, ...body }),
      });
      await onSaved();
    } catch (err) {
      reportSaveError(err);
    } finally {
      setBusy(false);
    }
  };

  const field = (index: number, key: string, label: string, type = "text") => (
    <label className="space-y-0.5">
      <span className="font-semibold">{label}</span>
      <input
        type={type}
        min={type === "number" ? 1 : undefined}
        max={type === "number" ? 5 : undefined}
        disabled={locked}
        value={String(items[index][key] ?? "")}
        onChange={(e) =>
          patch(index, key, type === "number" ? (e.target.value ? Number(e.target.value) : null) : e.target.value)
        }
        className={INPUT}
      />
    </label>
  );

  return (
    <section aria-label="평가 상세 입력" className="space-y-3 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)] p-4 text-xs">
      <div className="flex items-center justify-between gap-2">
        <h2 className="text-sm font-bold">
          상세 입력 — {risk.title} <span className="font-mono opacity-60">{state} v{risk.rev ?? 1}</span>
        </h2>
        <button type="button" onClick={onClose} className="underline">닫기</button>
      </div>

      {items.map((it, i) => (
        <fieldset key={it.itemId} className="space-y-2 rounded border border-[var(--ax-border)] p-3">
          <legend className="px-1 font-mono font-bold">
            {it.itemId}{it.source === "AI" ? " · AI 제안" : ""}
          </legend>
          {field(i, "hazard", "유해·위험요인")}
          <div className="grid grid-cols-2 gap-2 md:grid-cols-4">
            {field(i, "frequency", "빈도(1~5)", "number")}
            {field(i, "severity", "강도(1~5)", "number")}
            {field(i, "residualFrequency", "잔여 빈도", "number")}
            {field(i, "residualSeverity", "잔여 강도", "number")}
          </div>
          {field(i, "countermeasure", "감소대책")}
          <div className="grid grid-cols-1 gap-2 md:grid-cols-3">
            {field(i, "ownerEmpNo", "담당자 사번")}
            {field(i, "dueDate", "기한", "date")}
            {field(i, "evidenceRef", "조치 증빙(문서코드)")}
          </div>
          <div className="flex flex-wrap gap-4">
            {it.source === "AI" ? (
              <label className="flex items-center gap-1 font-semibold">
                <input type="checkbox" disabled={locked} checked={it.review !== "PENDING"}
                  onChange={(e) => patch(i, "review", e.target.checked ? "ACCEPTED" : "PENDING")} />
                AI 제안 검토 완료
              </label>
            ) : null}
            <label className="flex items-center gap-1 font-semibold">
              <input type="checkbox" disabled={locked} checked={it.actionState === "DONE"}
                onChange={(e) => patch(i, "actionState", e.target.checked ? "DONE" : "OPEN")} />
              조치 완료
            </label>
          </div>
        </fieldset>
      ))}

      {!locked ? (
        <button type="button" className="rounded border border-[var(--ax-border)] px-2 py-1 font-semibold"
          onClick={() => setItems((prev) => [...prev, {
            itemId: `H-${prev.length + 1}`, source: "MANUAL", hazard: "",
            frequency: risk.likelihood, severity: risk.severity, actionState: "OPEN",
          }])}>
          항목 추가
        </button>
      ) : null}

      <div className="space-y-1">
        <h3 className="font-bold">근로자 참여 기록</h3>
        {participation.length === 0 ? <p className="opacity-60">아직 없습니다.</p> : null}
        <ul className="list-disc pl-5">
          {participation.map((p, i) => (
            <li key={`${p.step}-${p.name}-${i}`}>
              {STEPS.find(([v]) => v === p.step)?.[1] ?? p.step} — {p.name}
            </li>
          ))}
        </ul>
        {!locked ? (
          <div className="flex flex-wrap gap-2">
            <select aria-label="참여 단계" value={step} onChange={(e) => setStep(e.target.value)} className="rounded border border-[var(--ax-border)] bg-transparent p-1.5">
              {STEPS.map(([v, label]) => <option key={v} value={v}>{label}</option>)}
            </select>
            <input aria-label="참여 근로자" placeholder="참여 근로자 이름" value={name} onChange={(e) => setName(e.target.value)} className="rounded border border-[var(--ax-border)] bg-transparent p-1.5" />
            <button type="button" disabled={!name.trim()} className="rounded border border-[var(--ax-border)] px-2 py-1 font-semibold disabled:opacity-40"
              onClick={() => {
                setParticipation((prev) => [...prev, { step, kind: "WORKER", name: name.trim(), at: new Date().toISOString() }]);
                setName("");
              }}>
              참여 추가
            </button>
          </div>
        ) : null}
      </div>

      {!locked ? (
        <button type="button" disabled={busy} onClick={() => void save({ items, participation })}
          className="rounded bg-[#1976d2] px-3 py-1.5 font-semibold text-white disabled:opacity-40">
          저장
        </button>
      ) : null}
      {state === "APPROVED" ? (
        <button type="button" disabled={busy} onClick={() => void save({ markShared: true })}
          className="rounded bg-[#1976d2] px-3 py-1.5 font-semibold text-white disabled:opacity-40">
          근로자 결과 공유 기록
        </button>
      ) : null}
    </section>
  );
}
