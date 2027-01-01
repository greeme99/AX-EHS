"use client";
// AX-EHS 현장 플레이북: 사용자 가이드와 같은 데이터를 전체 화면으로 보여준다.

import { playbookStore } from "@/components/GuideMenu";
import { PlaybookBoard } from "@/components/PlaybookBoard";
import { PLAYBOOK_BOOKS } from "@/data/guide";

export default function PlaybooksPage() {
  return <PlaybookBoard books={PLAYBOOK_BOOKS} store={playbookStore} />;
}
