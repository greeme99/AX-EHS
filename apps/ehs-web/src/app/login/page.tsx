"use client";
// STD-AUTH-01 준수 단일 Keycloak OIDC(PKCE S256) 로그인 진입 화면이다.

import { useState } from "react";
import { buildKeycloakLoginUrl } from "@/lib/auth";

export default function LoginPage() {
  const [loading, setLoading] = useState(false);

  const handleKeycloakLogin = async () => {
    setLoading(true);
    try {
      const url = await buildKeycloakLoginUrl();
      window.location.href = url;
    } catch {
      setLoading(false);
    }
  };

  return (
    <div className="min-h-screen flex items-center justify-center p-6">
      <div className="w-full max-w-sm p-6 rounded-xl border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-4 text-center">
        <h1 className="text-xl font-bold">AX-EHS 로그인</h1>
        <p className="text-xs opacity-75">
          AX-EP 통합 계정(Keycloak SSO · PKCE S256)으로만 접속할 수 있습니다.
        </p>
        <button
          type="button"
          disabled={loading}
          onClick={handleKeycloakLogin}
          className="w-full py-2.5 px-4 rounded bg-[#1976d2] hover:bg-[#1565c0] disabled:opacity-60 text-white font-semibold text-sm"
        >
          {loading ? "Keycloak 이동 중..." : "Keycloak SSO 로그인"}
        </button>
      </div>
    </div>
  );
}
