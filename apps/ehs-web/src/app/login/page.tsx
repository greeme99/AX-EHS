"use client";
// STD-AUTH-01 준수 단일 Keycloak OIDC(PKCE) 로그인 진입 화면이다.

const KEYCLOAK_ISSUER =
  process.env.NEXT_PUBLIC_KEYCLOAK_ISSUER ??
  "http://localhost:8081/realms/ax-enterprise";
const CLIENT_ID = "ax-ehs-web";

export default function LoginPage() {
  const handleKeycloakLogin = () => {
    const redirectUri = encodeURIComponent(`${window.location.origin}/auth/callback`);
    const scope = encodeURIComponent("openid email profile ax-claims");
    window.location.href = `${KEYCLOAK_ISSUER}/protocol/openid-connect/auth?client_id=${CLIENT_ID}&response_type=code&scope=${scope}&redirect_uri=${redirectUri}`;
  };

  return (
    <div className="min-h-screen flex items-center justify-center p-6">
      <div className="w-full max-w-sm p-6 rounded-xl border border-[var(--ax-border)] bg-[var(--ax-surface)] space-y-4 text-center">
        <h1 className="text-xl font-bold">AX-EHS 로그인</h1>
        <p className="text-xs opacity-75">
          AX-EP 통합 계정(Keycloak SSO)으로만 접속할 수 있습니다.
        </p>
        <button
          type="button"
          onClick={handleKeycloakLogin}
          className="w-full py-2.5 px-4 rounded bg-[#1976d2] hover:bg-[#1565c0] text-white font-semibold text-sm"
        >
          Keycloak SSO 로그인
        </button>
      </div>
    </div>
  );
}
