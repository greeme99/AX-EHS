// AX-EHS REST API 클라이언트 래퍼로 Bearer 인증 및 RFC 9457 오류 응답을 처리한다.

const API_BASE =
  process.env.NEXT_PUBLIC_EHS_API_URL ?? "http://127.0.0.1:4150";

export interface ApiSuccess<T> {
  success: boolean;
  data: T;
}

export interface ProblemDetail {
  type: string;
  title: string;
  status: number;
  detail: string;
}

export async function ehsFetch<T>(
  path: string,
  init?: RequestInit,
  token?: string
): Promise<T> {
  const headers = new Headers(init?.headers);
  headers.set("Content-Type", "application/json");
  if (token) {
    headers.set("Authorization", `Bearer ${token}`);
  }

  const res = await fetch(`${API_BASE}${path}`, { ...init, headers });
  const body = await res.json().catch(() => null);
  if (!res.ok) {
    const detail = (body as ProblemDetail | null)?.detail ?? `HTTP ${res.status}`;
    throw new Error(detail);
  }
  return (body as ApiSuccess<T>).data;
}
