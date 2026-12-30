"use client";
// SDS PDF·사고 현장 사진·도급 안전서류 업로드 및 다운로드를 지원하는 공통 증적 첨부 패널이다.

import { useCallback, useEffect, useState } from "react";
import { ehsFetch } from "@/lib/api";
import { getAccessToken } from "@/lib/auth";

const API_BASE =
  process.env.NEXT_PUBLIC_EHS_API_URL ?? "http://127.0.0.1:4150";

interface AttachmentItem {
  id: string;
  fileName: string;
  contentType: string;
  sizeBytes: number;
  sha256Hex: string;
  uploadedBy: string;
  createdAt: string;
}

export function AttachmentPanel({
  entityType,
  entityId,
  plantCode,
  title,
}: {
  entityType: "CHEMICAL_SDS" | "INCIDENT" | "WORK_PERMIT" | "FORM_SUBMISSION" | "ISO_DOC";
  entityId: string;
  plantCode: string;
  title: string;
}) {
  const [items, setItems] = useState<AttachmentItem[]>([]);
  const [notice, setNotice] = useState<string | null>(null);
  const [uploading, setUploading] = useState(false);

  const loadList = useCallback(async () => {
    try {
      const data = await ehsFetch<AttachmentItem[]>(
        `/api/v1/ehs/attachments?entityType=${entityType}&entityId=${entityId}`
      );
      setItems(data);
    } catch {
      setItems([]);
    }
  }, [entityType, entityId]);

  useEffect(() => {
    void loadList();
  }, [loadList]);

  const handleUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setUploading(true);
    setNotice(null);
    try {
      const fd = new FormData();
      fd.append("plantCode", plantCode);
      fd.append("entityType", entityType);
      fd.append("entityId", entityId);
      fd.append("file", file);

      const headers = new Headers();
      const token = getAccessToken();
      if (token) headers.set("Authorization", `Bearer ${token}`);

      const res = await fetch(`${API_BASE}/api/v1/ehs/attachments`, {
        method: "POST",
        headers,
        body: fd,
      });
      if (!res.ok) {
        const body = await res.json().catch(() => null);
        throw new Error(body?.detail ?? `HTTP ${res.status}`);
      }
      setNotice(`업로드 완료 (${file.name})`);
      void loadList();
    } catch (err: unknown) {
      setNotice(err instanceof Error ? err.message : "업로드 실패");
    } finally {
      setUploading(false);
      e.target.value = "";
    }
  };

  const handleDownload = async (att: AttachmentItem) => {
    const headers = new Headers();
    const token = getAccessToken();
    if (token) headers.set("Authorization", `Bearer ${token}`);
    const res = await fetch(`${API_BASE}/api/v1/ehs/attachments/${att.id}/download`, {
      headers,
    });
    if (!res.ok) return;
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = att.fileName;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="pt-3 border-t border-[var(--ax-border)] space-y-2">
      <div className="flex items-center justify-between">
        <span className="text-xs font-bold">
          {title} ({items.length}건)
        </span>
        <label className="cursor-pointer px-2.5 py-1 rounded bg-[#1976d2] text-white text-xs font-semibold">
          {uploading ? "업로드 중..." : "증적 첨부 (PDF/이미지)"}
          <input
            type="file"
            accept=".pdf,.png,.jpg,.jpeg,.webp,.csv"
            disabled={uploading}
            onChange={(e) => void handleUpload(e)}
            className="hidden"
          />
        </label>
      </div>
      {notice ? <div className="text-xs text-[#1976d2] font-semibold">{notice}</div> : null}
      {items.length > 0 ? (
        <ul className="space-y-1 text-xs">
          {items.map((att) => (
            <li
              key={att.id}
              className="flex items-center justify-between p-2 rounded bg-[var(--ax-surface-alt)]"
            >
              <div>
                <span className="font-medium">{att.fileName}</span>
                <span className="opacity-65 ml-2">
                  ({Math.ceil(att.sizeBytes / 1024)} KB · SHA256 {att.sha256Hex.slice(0, 8)})
                </span>
              </div>
              <button
                type="button"
                onClick={() => void handleDownload(att)}
                className="px-2 py-0.5 rounded border border-[var(--ax-border)] font-semibold"
              >
                다운로드
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
