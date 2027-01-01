// AX-EHS REST API 클라이언트 래퍼로 PKCE Bearer 토큰 첨부 및 RFC 9457 오류 응답을 처리한다.

import { getAccessToken } from "./auth";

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
  explicitToken?: string
): Promise<T> {
  const headers = new Headers(init?.headers);
  headers.set("Content-Type", "application/json");
  const method = (init?.method ?? "GET").toUpperCase();
  if (method === "POST" && !headers.has("Idempotency-Key") && typeof crypto !== "undefined" && "randomUUID" in crypto) {
    headers.set("Idempotency-Key", crypto.randomUUID());
  }
  const token = explicitToken ?? getAccessToken();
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

/** 저장 실패를 셸의 오류 배너에 알린다. 실패한 입력을 성공처럼 보이게 하지 않는다. */
export function reportSaveError(err: unknown) {
  const reason = err instanceof Error ? err.message : "알 수 없는 오류";
  window.dispatchEvent(new CustomEvent("ehs-save-error", { detail: reason }));
}

/** 현재 선택된 사업장 코드를 조회한다 (ALL이면 undefined). */
export function getActivePlantParam(): string | undefined {
  if (typeof window === "undefined") return undefined;
  const site = sessionStorage.getItem("ehs_selected_site");
  if (!site || site === "ALL") return undefined;
  return site;
}
