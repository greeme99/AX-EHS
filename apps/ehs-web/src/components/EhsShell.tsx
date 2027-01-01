"use client";
// AX-EHS 공통 3단 셸(GNB·6대 탭바·LNB)과 ax-common.js 훅(STD-UI-00~09)을 제공한다.

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { GuideMenu } from "@/components/GuideMenu";
import { getAuthUser, logoutKeycloak } from "@/lib/auth";
import { ehsFetch } from "@/lib/api";
import { DICT, EhsLang, getStoredLang, LANG_OPTIONS, resolveLang } from "@/lib/i18n";

declare global {
  interface Window {
    AX_USER?: {
      name: string;
      email: string;
      empNo: string;
      dept: string;
      title: string;
      companyCode: string;
      plantCode: string;
      roles: string[];
    };
    AX_LOGOUT?: () => Promise<void>;
    AX_NOTIFICATIONS?: Array<{
      id: string;
      kind: string;
      tag: string;
      title: string;
      desc: string;
      time: string;
      url: string;
    }>;
    AXCommon?: {
      refreshNotifications?: () => void;
      getPreferences?: () => { lang?: string };
    };
  }
}

const TABS = [
  { href: "/", key: "tabHome" as const, isHome: true },
  { href: "/safety", key: "tabSafety" as const, isHome: false },
  { href: "/incidents", key: "tabIncidents" as const, isHome: false },
  { href: "/chemicals", key: "tabChemicals" as const, isHome: false },
  { href: "/environment", key: "tabEnvironment" as const, isHome: false },
  { href: "/monitoring", key: "tabMonitoring" as const, isHome: false },
  { href: "/compliance", key: "tabCompliance" as const, isHome: false },
  { href: "/playbooks", key: "tabPlaybooks" as const, isHome: false },
  { href: "/manual", key: "tabManual" as const, isHome: false },
];

const SITES = [
  { code: "ALL", label: "전 사업장 (7곳)" },
  { code: "P01", label: "P01 국내 1공장 (배터리/ESS)" },
  { code: "P02", label: "P02 국내 2공장 (의료기기/FPCB)" },
  { code: "P03", label: "P03 국내 3공장 (수처리 필터)" },
  { code: "P04", label: "P04 해외 1공장 (중국)" },
  { code: "P05", label: "P05 해외 2공장 (베트남)" },
  { code: "P06", label: "P06 해외 3공장 (미국)" },
  { code: "P07", label: "P07 해외 4공장 (멕시코)" },
];

export function EhsShell({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const [site, setSite] = useState("P01");
  const [lang, setLang] = useState<EhsLang>("ko");
  const [isAuthenticated, setIsAuthenticated] = useState(false);

  const t = DICT[lang];
  const [saveError, setSaveError] = useState("");

  useEffect(() => {
    const onError = (ev: Event) => setSaveError((ev as CustomEvent<string>).detail);
    window.addEventListener("ehs-save-error", onError);
    return () => window.removeEventListener("ehs-save-error", onError);
  }, []);
  useEffect(() => setSaveError(""), [pathname]);
  const activeTab = TABS.find((tab) => tab.href === pathname) ?? TABS[0];
  const activeLabel = t[activeTab.key];

  useEffect(() => {
    const savedSite = sessionStorage.getItem("ehs_selected_site");
    if (savedSite) setSite(savedSite);
    const commonLang = window.AXCommon?.getPreferences?.()?.lang;
    setLang(commonLang ? resolveLang(commonLang) : getStoredLang());

    const onPrefs = (ev: Event) => {
      const detail = (ev as CustomEvent<{ lang?: string }>).detail;
      if (detail?.lang) {
        const next = resolveLang(detail.lang);
        setLang(next);
        sessionStorage.setItem("ehs_lang", next);
      }
    };
    window.addEventListener("ax-prefs-change", onPrefs);
    return () => window.removeEventListener("ax-prefs-change", onPrefs);
  }, []);

  const handleLangChange = (next: EhsLang) => {
    setLang(next);
    sessionStorage.setItem("ehs_lang", next);
    window.dispatchEvent(new CustomEvent("ehs-lang-change", { detail: next }));
  };

  const handleSiteChange = (nextSite: string) => {
    setSite(nextSite);
    sessionStorage.setItem("ehs_selected_site", nextSite);
    window.dispatchEvent(new CustomEvent("ehs-site-change", { detail: nextSite }));
  };

  useEffect(() => {
    const authUser = getAuthUser();
    setIsAuthenticated(Boolean(authUser));
    window.AX_USER = authUser
      ? {
          name: authUser.name,
          email: authUser.email,
          empNo: authUser.empNo,
          dept: authUser.dept,
          title: authUser.title,
          companyCode: authUser.companyCode,
          plantCode: site === "ALL" ? authUser.plantCode : site,
          roles: authUser.roles,
        }
      : {
          name: "EHS 미리보기",
          email: "ehs@ax.local",
          empNo: "EHS-001",
          dept: "환경안전팀",
          title: "담당",
          companyCode: "AX",
          plantCode: site === "ALL" ? "P01" : site,
          roles: ["ehs:admin"],
        };
    window.AX_LOGOUT = async () => {
      await logoutKeycloak();
    };
    const defaultNotice = [
      {
        id: "ehs-live-1",
        kind: "alert",
        tag: "EHS",
        title: authUser ? "Keycloak SSO 연결됨" : "미인증 미리보기 모드",
        desc: authUser
          ? `${authUser.name} (${authUser.companyCode}/${site})`
          : "로그인 시 :4150 실 DB API와 동기화됩니다.",
        time: "방금",
        url: authUser ? "/" : "/login",
      },
    ];
    window.AX_NOTIFICATIONS = defaultNotice;
    window.AXCommon?.refreshNotifications?.();

    if (!authUser) return;
    const qs = site === "ALL" ? "" : `?plantCode=${encodeURIComponent(site)}`;
    const syncFeed = async () => {
      try {
        const feed = await ehsFetch<NonNullable<Window["AX_NOTIFICATIONS"]>>(
          `/api/v1/ehs/alerts/feed${qs}`
        );
        window.AX_NOTIFICATIONS = feed.length > 0 ? feed : defaultNotice;
        window.AXCommon?.refreshNotifications?.();
      } catch {
        // 오프라인 시 기존 알림 유지
      }
    };
    void syncFeed();
    const timer = window.setInterval(() => void syncFeed(), 15000);
    return () => window.clearInterval(timer);
    // pathname: 로그인 콜백 후 새로고침 없이 이동해도 인증 상태를 다시 읽는다.
  }, [site, pathname]);

  if (pathname === "/login" || pathname === "/auth/callback" || pathname === "/guide") {
    return <>{children}</>;
  }

  return (
    <div className="min-h-screen flex flex-col">
      {/* STD-UI-00: GNB 헤더 60px, #111b3d */}
      <header
        className="h-[60px] bg-[#111b3d] text-white px-4 flex items-center justify-between"
        data-ax-current-menu={activeLabel}
      >
        <div className="flex items-center gap-3">
          <span className="font-bold text-base tracking-tight">AX-EHS</span>
          <span className="text-xs font-semibold px-2 py-0.5 rounded bg-[#1976d2]">
            EHS HQ
          </span>
          <select
            aria-label="사업장 선택"
            value={site}
            onChange={(e) => handleSiteChange(e.target.value)}
            className="ml-2 text-xs bg-[#1b2a57] text-white border border-[#2e437d] rounded px-2 py-1"
          >
            {SITES.map((s) => (
              <option key={s.code} value={s.code}>
                {s.code === "ALL" ? t.siteAll : s.label}
              </option>
            ))}
          </select>
          <select
            aria-label="언어 선택"
            value={lang}
            onChange={(e) => handleLangChange(resolveLang(e.target.value))}
            className="text-xs px-2 py-1 rounded bg-[#1b2a57] hover:bg-[#233770] border border-[#2e437d] font-bold text-white"
          >
            {LANG_OPTIONS.map((opt) => (
              <option key={opt.code} value={opt.code}>
                {opt.label}
              </option>
            ))}
          </select>
        </div>
        {/* STD-UI-07: ax-common.js 공통 도구(EP 가기, 종 알림, 4대 사용자 메뉴) 삽입 영역 */}
        <div className="flex items-center gap-2">
          <GuideMenu />
          <div data-ax-tools className="flex items-center gap-2" />
        </div>
      </header>

      {/* STD-UI-00 / STD-UI-03 / STD-UI-05: 메뉴 탭바 52px, #1b2a57, 0.9rem 700, 첫 항목 MES 집 SVG */}
      <nav className="h-[52px] bg-[#1b2a57] text-white px-4 flex items-center gap-1 overflow-x-auto">
        {TABS.map((tab) => {
          const isActive = pathname === tab.href;
          return (
            <Link
              key={tab.href}
              href={tab.href}
              aria-current={isActive ? "page" : undefined}
              className={`px-3 py-2 rounded text-[0.9rem] font-bold flex items-center gap-1.5 transition-colors whitespace-nowrap ${
                isActive ? "bg-[#1976d2] text-white" : "hover:bg-[#233770] text-slate-200"
              }`}
            >
              {tab.isHome ? (
                <svg
                  width="16"
                  height="16"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="2"
                  aria-hidden="true"
                >
                  <path d="M3 10.5L12 3l9 7.5" />
                  <path d="M5 9.5V21h14V9.5" />
                </svg>
              ) : null}
              <span>{t[tab.key]}</span>
            </Link>
          );
        })}
      </nav>

      <div className="flex flex-1 min-h-0">
        {/* STD-UI-08: 좌측 사이드바(#1b2a57 머리글) */}
        <aside className="w-56 border-r border-[var(--ax-border)] bg-[var(--ax-surface)] flex flex-col">
          <div className="h-10 bg-[#1b2a57] text-white px-3 flex items-center justify-between text-xs font-bold">
            <span>{activeLabel}</span>
          </div>
          <div className="p-3 text-xs space-y-2">
            <div className="font-semibold opacity-70">{t.contextTitle}</div>
            <div className="p-2 rounded bg-[var(--ax-surface-alt)]">
              AX · {site} ({lang.toUpperCase()})
            </div>
            {!isAuthenticated ? (
              <Link
                href="/login"
                className="block text-center py-1.5 px-2 rounded bg-[#1976d2] text-white font-semibold"
              >
                {t.ssoLogin}
              </Link>
            ) : null}
          </div>
        </aside>

        <main className="flex-1 p-6 overflow-auto">
          {saveError ? (
            <div role="alert" className="mb-3 flex items-center justify-between gap-3 rounded border border-red-200 bg-red-50 px-3 py-2 text-xs font-semibold text-red-700">
              <span>저장하지 못했습니다: {saveError}</span>
              <button type="button" onClick={() => setSaveError("")} className="underline">닫기</button>
            </div>
          ) : null}
          {children}
        </main>
      </div>
    </div>
  );
}
