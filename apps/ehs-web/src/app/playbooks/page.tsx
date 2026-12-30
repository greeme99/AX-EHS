"use client";
// AX-EHS 현장 실무 플레이북 목록 페이지로 각 시나리오의 메뉴 경로 링크가 실제 화면으로 연결된다.

import Link from "next/link";
import { PLAYBOOKS } from "@/data/guidesRegistry";

export default function PlaybooksPage() {
  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-xl font-bold text-slate-900">현장 실무 플레이북</h1>
        <p className="text-sm text-slate-600">
          업무 상황별 질문 → 메뉴 경로 → 데모 데이터 → 검증 결과 → 의사결정 기준을 정리한 사례집입니다.
        </p>
      </div>

      {PLAYBOOKS.map((book) => (
        <section
          key={book.id}
          id={book.id}
          className="rounded-xl border border-[var(--ax-border)] bg-[var(--ax-surface)] p-5 space-y-4"
        >
          <div className="border-b border-[var(--ax-border)] pb-3">
            <span className="rounded bg-blue-100 px-2 py-0.5 text-xs font-bold text-blue-800">
              {book.code}
            </span>
            <h2 className="mt-1 text-lg font-bold">{book.title}</h2>
            <p className="text-xs opacity-75">
              {book.summary} · 대상: {book.audience}
            </p>
          </div>

          <div className="space-y-4">
            {book.scenarios.map((sc) => (
              <article
                key={sc.id}
                id={sc.id}
                className="rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface-alt)] p-4 text-xs space-y-2"
              >
                <h3 className="text-sm font-bold text-slate-900">
                  {sc.id}. {sc.question}
                </h3>
                <div className="flex flex-wrap items-center gap-1">
                  <span className="font-semibold">화면:</span>
                  {sc.path.map((p, idx) => (
                    <span key={`${sc.id}-${p.to}`} className="inline-flex items-center gap-1">
                      {idx > 0 ? <span>›</span> : null}
                      <Link
                        href={p.to}
                        className="text-blue-700 underline hover:text-blue-900"
                      >
                        {p.label}
                      </Link>
                    </span>
                  ))}
                </div>
                <div>
                  <span className="font-semibold">테스트 데이터:</span>{" "}
                  {sc.datasets.map((d) => `${d.label} (${d.note})`).join(" / ")}
                </div>
                <div>
                  <span className="font-semibold">준비:</span> {sc.setup}
                </div>
                <div>
                  <span className="font-semibold">진행:</span>
                  <ol className="mt-1 list-decimal pl-5 space-y-0.5">
                    {sc.steps.map((st, i) => (
                      <li key={i}>{st}</li>
                    ))}
                  </ol>
                </div>
                <div className="rounded bg-emerald-50 border border-emerald-200 px-3 py-1.5 text-emerald-900">
                  <strong>결과:</strong> {sc.result}
                </div>
                <div>
                  <span className="font-semibold">의미:</span> {sc.meaning}
                </div>
                <div>
                  <span className="font-semibold">의사결정:</span> {sc.decision}
                </div>
                <div>
                  <span className="font-semibold">현장 착안점:</span> {sc.tips.join(" · ")}
                </div>
              </article>
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}
