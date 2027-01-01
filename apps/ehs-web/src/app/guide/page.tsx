"use client";
// AX-EHS 사용자 가이드 전체 화면.
import { playbookStore } from "@/components/GuideMenu";
import { GuideScreen } from "@/components/GuideScreen";
import { E2E_SCENARIOS, PLAYBOOK_BOOKS } from "@/data/guide";
import { MANUAL_TOPICS, type ScreenLink } from "@/data/guidesRegistry";

const links = (path: ScreenLink[]) => path.map((p) => ({ label: p.label, href: p.to }));
const scenarios = E2E_SCENARIOS.map((s) => ({ ...s, links: links(s.path) }));
const manual = MANUAL_TOPICS.map((t) => ({ ...t, links: links(t.path) }));

export default function GuidePage() {
  return <GuideScreen brand="AX-EHS" badge="EHS HQ" mainName="ax-ehs-main" scenarios={scenarios} books={PLAYBOOK_BOOKS}
    manual={manual} store={playbookStore} note="실측 결과는 2027-01-01 개발 환경 기준이며 운영 환경 검증은 별도입니다." />;
}
