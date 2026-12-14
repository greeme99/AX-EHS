// Keycloak OIDC Authorization Code + PKCE(S256) 인증 및 세션 관리 유틸리티다 (STD-AUTH-01~06).

export interface EhsAuthUser {
  sub: string;
  name: string;
  email: string;
  empNo: string;
  dept: string;
  title: string;
  companyCode: string;
  plantCode: string;
  roles: string[];
}

const KEYCLOAK_ISSUER =
  process.env.NEXT_PUBLIC_KEYCLOAK_ISSUER ??
  "http://localhost:8081/realms/ax-enterprise";
const CLIENT_ID = "ax-ehs-web";

const KEY_VERIFIER = "ehs_pkce_verifier";
const KEY_ACCESS_TOKEN = "ehs_access_token";
const KEY_ID_TOKEN = "ehs_id_token";
const KEY_USER = "ehs_auth_user";

function base64UrlEncode(bytes: Uint8Array): string {
  let binary = "";
  for (const b of bytes) {
    binary += String.fromCharCode(b);
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function generateVerifier(): string {
  const arr = new Uint8Array(32);
  crypto.getRandomValues(arr);
  return base64UrlEncode(arr);
}

async function generateChallenge(verifier: string): Promise<string> {
  const data = new TextEncoder().encode(verifier);
  const digest = await crypto.subtle.digest("SHA-256", data);
  return base64UrlEncode(new Uint8Array(digest));
}

function decodeJwtPayload(token: string): Record<string, unknown> {
  const parts = token.split(".");
  if (parts.length < 2) return {};
  const b64 = parts[1].replace(/-/g, "+").replace(/_/g, "/");
  const json = atob(b64.padEnd(b64.length + ((4 - (b64.length % 4)) % 4), "="));
  return JSON.parse(json) as Record<string, unknown>;
}

/** PKCE S256 기반 Keycloak 로그인 URL을 생성한다. */
export async function buildKeycloakLoginUrl(): Promise<string> {
  const verifier = generateVerifier();
  sessionStorage.setItem(KEY_VERIFIER, verifier);
  const challenge = await generateChallenge(verifier);
  const redirectUri = `${window.location.origin}/auth/callback`;
  const params = new URLSearchParams({
    client_id: CLIENT_ID,
    response_type: "code",
    scope: "openid email profile ax-claims",
    redirect_uri: redirectUri,
    code_challenge: challenge,
    code_challenge_method: "S256",
  });
  return `${KEYCLOAK_ISSUER}/protocol/openid-connect/auth?${params.toString()}`;
}

/** 인가 코드를 PKCE 토큰으로 교환하고 사용자 클레임을 세션에 저장한다. */
export async function exchangeCodeForTokens(code: string): Promise<EhsAuthUser> {
  const verifier = sessionStorage.getItem(KEY_VERIFIER);
  if (!verifier) {
    throw new Error("PKCE code_verifier가 누락되었습니다. 다시 로그인해 주세요.");
  }

  const body = new URLSearchParams({
    grant_type: "authorization_code",
    client_id: CLIENT_ID,
    code,
    redirect_uri: `${window.location.origin}/auth/callback`,
    code_verifier: verifier,
  });

  const res = await fetch(`${KEYCLOAK_ISSUER}/protocol/openid-connect/token`, {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded" },
    body: body.toString(),
  });
  if (!res.ok) {
    throw new Error(`Keycloak 토큰 교환 실패 (HTTP ${res.status})`);
  }

  const tokens = (await res.json()) as {
    access_token: string;
    id_token?: string;
  };
  sessionStorage.removeItem(KEY_VERIFIER);
  sessionStorage.setItem(KEY_ACCESS_TOKEN, tokens.access_token);
  if (tokens.id_token) {
    sessionStorage.setItem(KEY_ID_TOKEN, tokens.id_token);
  }

  const claims = decodeJwtPayload(tokens.access_token);
  const roles = Array.isArray(claims.roles)
    ? claims.roles.map(String)
    : [];
  const user: EhsAuthUser = {
    sub: String(claims.sub ?? ""),
    name: String(claims.name ?? claims.preferred_username ?? "EHS 사용자"),
    email: String(claims.email ?? ""),
    empNo: String(claims.emp_no ?? claims.preferred_username ?? ""),
    dept: String(claims.dept ?? "환경안전팀"),
    title: String(claims.title ?? "담당"),
    companyCode: String(claims.company_code ?? "AX"),
    plantCode: String(claims.plant_code ?? "P01"),
    roles,
  };
  sessionStorage.setItem(KEY_USER, JSON.stringify(user));
  return user;
}

export function getAccessToken(): string | null {
  if (typeof window === "undefined") return null;
  return sessionStorage.getItem(KEY_ACCESS_TOKEN);
}

export function getAuthUser(): EhsAuthUser | null {
  if (typeof window === "undefined") return null;
  const raw = sessionStorage.getItem(KEY_USER);
  if (!raw) return null;
  try {
    return JSON.parse(raw) as EhsAuthUser;
  } catch {
    return null;
  }
}

/** 모듈 세션 정리 후 Keycloak 단일 로그아웃(id_token_hint 포함)을 수행한다. */
export async function logoutKeycloak(): Promise<void> {
  const idToken = sessionStorage.getItem(KEY_ID_TOKEN);
  sessionStorage.removeItem(KEY_ACCESS_TOKEN);
  sessionStorage.removeItem(KEY_ID_TOKEN);
  sessionStorage.removeItem(KEY_USER);
  sessionStorage.removeItem(KEY_VERIFIER);

  const params = new URLSearchParams({
    post_logout_redirect_uri: `${window.location.origin}/login`,
    client_id: CLIENT_ID,
  });
  if (idToken) {
    params.set("id_token_hint", idToken);
  }
  window.location.href = `${KEYCLOAK_ISSUER}/protocol/openid-connect/logout?${params.toString()}`;
}
