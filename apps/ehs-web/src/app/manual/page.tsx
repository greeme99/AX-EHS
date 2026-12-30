"use client";
// AX-EHS 화면별 사용설명서(목적·메뉴 경로·사용법·용어·알아 둘 지식) 페이지다.

import Link from "next/link";
import { MANUAL_TOPICS } from "@/data/guidesRegistry";

export default function ManualPage() {
  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-xl font-bold text-slate-900">화면별 사용설명서</h1>
        <p className="text-sm text-slate-600">
          각 메뉴의 목적, 조작 순서, 핵심 용어와 운영 기준을 안내합니다. 업무 사례는{" "}
          <Link href="/playbooks" className="text-blue-700 underline">
            플레이북
          </Link>
          에서 확인하세요.
        </p>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {MANUAL_TOPICS.map((topic) => (
          <article
            key={topic.id}
            id={topic.id}
            className="rounded-xl border border-[var(--ax-border)] bg-[var(--ax-surface)] p-4 text-xs space-y-2.5"
          >
            <div className="border-b border-[var(--ax-border)] pb-2">
              <div className="font-mono text-[10px] opacity-60">{topic.id}</div>
              <h2 className="text-sm font-bold text-slate-900">{topic.title}</h2>
              <p className="mt-1 opacity-80">{topic.purpose}</p>
            </div>

            <div className="flex flex-wrap items-center gap-1">
              <span className="font-semibold">메뉴 경로:</span>
              {topic.path.map((p, idx) => (
                <span key={`${topic.id}-${p.to}`} className="inline-flex items-center gap-1">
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
              <span className="font-semibold">사용법:</span>
              <ol className="mt-1 list-decimal pl-5 space-y-0.5">
                {topic.steps.map((st, i) => (
                  <li key={i}>{st}</li>
                ))}
              </ol>
            </div>

            <div>
              <span className="font-semibold">용어:</span>
              <ul className="mt-1 list-disc pl-5 space-y-0.5">
                {topic.terms.map((t) => (
                  <li key={t.term}>
                    <strong>{t.term}:</strong> {t.meaning}
                  </li>
                ))}
              </ul>
            </div>

            <div className="rounded bg-slate-50 border border-slate-200 px-3 py-2 text-slate-700">
              <span className="font-semibold">알아 둘 지식:</span>{" "}
              {topic.knowledge.join(" ")}
            </div>
          </article>
        ))}
      </div>
    </div>
  );
}
