"use client";
// QR 라벨용 무인증 공개 MSDS 경고표지 화면이다. 최소 필드 화이트리스트 API만 호출한다.

import { Suspense, useEffect, useState } from "react";
import { useSearchParams } from "next/navigation";

const API_BASE = process.env.NEXT_PUBLIC_EHS_API_URL ?? "http://127.0.0.1:4150";

interface PublicMsds {
  chemicalName: string;
  casNo: string;
  signalWord: string;
  ghsCodes: string[];
  hStatements: string[];
  pStatements: string[];
  emergencyAction: string;
  supplier: string;
  revisionDate: string | null;
  sdsVersion: string;
  siteCode: string;
}

function MsdsViewInner() {
  const params = useSearchParams();
  const token = params.get("t") ?? "";
  const [data, setData] = useState<PublicMsds | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!token) {
      setError("유효한 QR 토큰이 없습니다.");
      return;
    }
    let cancelled = false;
    fetch(`${API_BASE}/api/v1/public/msds/${encodeURIComponent(token)}`)
      .then(async (res) => {
        if (!res.ok) throw new Error("MSDS 정보를 찾을 수 없습니다.");
        return (await res.json()) as PublicMsds;
      })
      .then((json) => {
        if (!cancelled) setData(json);
      })
      .catch((err) => {
        if (!cancelled)
          setError(err instanceof Error ? err.message : "조회 실패");
      });
    return () => {
      cancelled = true;
    };
  }, [token]);

  if (error) {
    return (
      <main className="mx-auto max-w-xl p-6">
        <div className="rounded-xl border border-red-200 bg-red-50 p-6 text-center text-sm text-red-700">
          {error}
        </div>
      </main>
    );
  }

  if (!data) {
    return (
      <main className="mx-auto max-w-xl p-6 text-center text-sm text-slate-500">
        MSDS 경고표지를 불러오는 중입니다...
      </main>
    );
  }

  const validGhs = (data.ghsCodes ?? []).filter((c) => /^GHS0[1-9]$/.test(c));

  return (
    <main className="mx-auto max-w-xl space-y-4 p-4">
      <section className="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
        <div className="flex items-start justify-between gap-2">
          <div>
            <p className="text-xs font-medium text-slate-500">
              {data.siteCode} · SDS v{data.sdsVersion}
            </p>
            <h1 className="mt-1 text-2xl font-bold text-slate-900">
              {data.chemicalName}
            </h1>
            <p className="font-mono text-xs text-slate-600">
              CAS {data.casNo || "-"}
            </p>
          </div>
          {data.signalWord && (
            <span className="rounded bg-red-600 px-2.5 py-1 text-xs font-bold text-white">
              {data.signalWord}
            </span>
          )}
        </div>

        {validGhs.length > 0 && (
          <div className="mt-4 flex flex-wrap gap-2">
            {validGhs.map((code) => (
              <span
                key={code}
                className="rounded border-2 border-red-600 bg-red-50 px-2.5 py-1 font-mono text-xs font-bold text-red-800"
              >
                {code}
              </span>
            ))}
          </div>
        )}

        <div className="mt-4 space-y-3 text-sm text-slate-800">
          <div>
            <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
              유해·위험문구 (H)
            </h2>
            <ul className="mt-1 list-disc pl-5 text-xs">
              {(data.hStatements ?? []).length > 0 ? (
                data.hStatements.map((s, i) => <li key={i}>{s}</li>)
              ) : (
                <li className="text-slate-400">등록된 문구 없음</li>
              )}
            </ul>
          </div>

          <div>
            <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
              예방조치문구 (P)
            </h2>
            <ul className="mt-1 list-disc pl-5 text-xs">
              {(data.pStatements ?? []).length > 0 ? (
                data.pStatements.map((s, i) => <li key={i}>{s}</li>)
              ) : (
                <li className="text-slate-400">등록된 문구 없음</li>
              )}
            </ul>
          </div>

          <div>
            <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
              응급조치 요령
            </h2>
            <p className="mt-1 text-xs text-slate-700">
              {data.emergencyAction || "현장 비치본 MSDS 및 안전담당자에게 즉시 확인하세요."}
            </p>
          </div>
        </div>

        <footer className="mt-5 flex flex-wrap justify-between gap-2 border-t border-slate-100 pt-3 text-[11px] text-slate-500">
          <span>공급사: {data.supplier || "-"}</span>
          <span>자료 개정일: {data.revisionDate ?? "-"}</span>
        </footer>
      </section>
      <p className="text-center text-[11px] text-slate-400">
        본 QR 화면은 보조 수단이며 법정 경고표시·비치본 MSDS 원문을 함께 유지하세요.
      </p>
    </main>
  );
}

export default function MsdsViewPage() {
  return (
    <Suspense
      fallback={
        <main className="mx-auto max-w-xl p-6 text-center text-sm text-slate-500">
          불러오는 중...
        </main>
      }
    >
      <MsdsViewInner />
    </Suspense>
  );
}
