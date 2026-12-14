"use client";
// Keycloak OIDC PKCE 인가 코드를 토큰으로 교환하는 /auth/callback 페이지다.

import { Suspense, useEffect, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { exchangeCodeForTokens } from "@/lib/auth";

function CallbackHandler() {
  const router = useRouter();
  const params = useSearchParams();
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const code = params.get("code");
    const err = params.get("error_description") ?? params.get("error");
    if (err) {
      setError(err);
      return;
    }
    if (!code) {
      setError("인가 코드(code)가 전달되지 않았습니다.");
      return;
    }

    exchangeCodeForTokens(code)
      .then(() => router.replace("/"))
      .catch((e: unknown) => {
        setError(e instanceof Error ? e.message : "토큰 교환 중 오류가 발생했습니다.");
      });
  }, [params, router]);

  return (
    <div className="min-h-screen flex items-center justify-center p-6">
      <div className="w-full max-w-sm p-6 rounded-xl border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-3 text-center">
        <h1 className="text-base font-bold">Keycloak SSO 인증 처리</h1>
        {error ? (
          <>
            <p className="text-xs text-red-500">{error}</p>
            <button
              type="button"
              onClick={() => router.replace("/login")}
              className="px-4 py-2 rounded bg-[#1976d2] text-white text-xs font-bold"
            >
              로그인 화면으로 돌아가기
            </button>
          </>
        ) : (
          <p className="text-xs opacity-75">토큰을 검증하고 AX-EHS로 이동 중입니다.</p>
        )}
      </div>
    </div>
  );
}

export default function AuthCallbackPage() {
  return (
    <Suspense
      fallback={
        <div className="min-h-screen flex items-center justify-center text-xs">
          인증 처리 중...
        </div>
      }
    >
      <CallbackHandler />
    </Suspense>
  );
}
