"use client";
// 사용자 가이드 버튼: 새 창의 전체 화면(/guide)으로 연다(STD-UI-10).
import type { PbProgress } from "@/components/PlaybookBoard";
import { ehsFetch } from "@/lib/api";

export function GuideMenu() {
  // 이 창에 이름을 붙여 가이드가 돌아올 수 있게 한다.
  const open = () => {
    window.name = "ax-ehs-main";
    window.open("/guide#playbook", "ax-ehs-guide")?.focus();
  };
  return (
    <button type="button" aria-label="사용자 가이드" title="새 창에서 열기" onClick={open}
      className="rounded border border-[#2e437d] bg-[#1b2a57] px-2.5 py-1 text-xs font-bold text-white hover:bg-[#233770]">
      사용자 가이드
    </button>
  );
}

const URL = "/api/v1/me/playbook-progress";
export const playbookStore = {
  load: () => ehsFetch<{ progress: PbProgress }>(URL).then((r) => r.progress),
  save: (cases: PbProgress) => ehsFetch(URL, { method: "PATCH", body: JSON.stringify({ cases }) }),
};
