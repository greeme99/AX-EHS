// AX-EHS 전 화면 Playwright 브라우저 UI 자동화 E2E 테스트 스크립트다.
// 실행: NODE_PATH=/home/summm1/workspace/AX-EP/AX-PM/node_modules node scripts/e2e-playwright-ui.mjs

import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require(
  process.env.PLAYWRIGHT_MODULE ||
    "/home/summm1/workspace/AX-EP/AX-PM/node_modules/playwright"
);

const BASE_URL = process.env.EHS_WEB_URL || "http://127.0.0.1:3014";
const EXEC_PATH =
  process.env.CHROMIUM_PATH ||
  "/home/summm1/.cache/ms-playwright/chromium_headless_shell-1234/chrome-headless-shell-linux64/chrome-headless-shell";

const ROUTES = [
  { path: "/", mustContain: "AX-EHS" },
  { path: "/safety", mustContain: "8단계" },
  { path: "/incidents", mustContain: "CAPA" },
  { path: "/chemicals", mustContain: "QR" },
  { path: "/environment", mustContain: "ESG" },
  { path: "/monitoring", mustContain: "비상 대응" },
  { path: "/compliance", mustContain: "법령" },
  { path: "/msds-view", mustContain: "QR 토큰" },
  { path: "/guide", mustContain: "E2E 시나리오" },
];

let pass = 0;
let fail = 0;

function check(ok, label, detail = "") {
  if (ok) {
    pass += 1;
    console.log(`[PASS] ${label}`);
  } else {
    fail += 1;
    console.error(`[FAIL] ${label}${detail ? ` — ${detail}` : ""}`);
  }
}

const browser = await chromium.launch({
  executablePath: EXEC_PATH,
  headless: true,
});

try {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await context.newPage();

  const pageErrors = [];
  const severeConsoleErrors = [];

  page.on("pageerror", (err) => pageErrors.push(err.message));
  page.on("console", (msg) => {
    if (msg.type() !== "error") return;
    const text = msg.text();
    // 미인증 미리보기 모드의 401/네트워크 안내와 로컬 포털(3010) 미기동 시 ax-common.js 오류는 허용
    if (
      text.includes("401") ||
      text.includes("ERR_CONNECTION_REFUSED") ||
      text.includes("Failed to load resource") ||
      text.includes("service-map.json")
    ) {
      return;
    }
    severeConsoleErrors.push(text);
  });

  // 1) 8개 주요 라우트 렌더링 및 핵심 문구 확인
  for (const r of ROUTES) {
    const resp = await page.goto(`${BASE_URL}${r.path}`, {
      waitUntil: "domcontentloaded",
      timeout: 15000,
    });
    await page.waitForTimeout(300);
    const status = resp ? resp.status() : 0;
    const bodyText = await page.locator("body").innerText();
    const ok = status === 200 && bodyText.includes(r.mustContain);
    check(
      ok,
      `Route ${r.path} (HTTP ${status}, contains "${r.mustContain}")`,
      ok ? "" : `body length=${bodyText.length}`
    );
  }

  // 2) 공통 셸 7대 탭 및 언어 전환기(5개 언어) 인터랙션 검증
  await page.goto(`${BASE_URL}/`, { waitUntil: "domcontentloaded" });
  await page.waitForTimeout(300);

  const navLinks = await page.locator("nav a").count();
  const navText = await page.locator("nav").innerText();
  check(navLinks === 7, `GNB/Tab navigation links === 7 (found ${navLinks})`);
  check(
    !navText.includes("플레이북") && !navText.includes("사용설명서"),
    "STD-UI-10: no duplicate 플레이북/사용설명서 tabs in module nav"
  );

  const langSelect = page.locator("select").filter({ hasText: "KO" }).first();
  if ((await langSelect.count()) > 0) {
    await langSelect.selectOption("en");
    await page.waitForTimeout(200);
    const enText = await page.locator("body").innerText();
    check(
      enText.includes("Global Dashboard") || enText.includes("Safety & Health"),
      "5-language switcher KO -> EN updates UI text"
    );
    await langSelect.selectOption("ko");
  } else {
    check(false, "5-language switcher select found");
  }

  // 3) /compliance 서브탭 전환 검증
  await page.goto(`${BASE_URL}/compliance`, { waitUntil: "domcontentloaded" });
  await page.waitForTimeout(200);
  await page.getByRole("button", { name: "법령ID 검수·관리" }).click();
  await page.waitForTimeout(200);
  const lawsTabText = await page.locator("body").innerText();
  check(
    lawsTabText.includes("후보 검색"),
    "/compliance subtab switch to 법령ID 검수·관리"
  );

  // 4) JS 런타임 / 심각한 콘솔 오류 0건 검증
  check(
    pageErrors.length === 0,
    `No uncaught pageerror (count=${pageErrors.length})`,
    pageErrors.join(" | ")
  );
  check(
    severeConsoleErrors.length === 0,
    `No severe console error (count=${severeConsoleErrors.length})`,
    severeConsoleErrors.join(" | ")
  );
} finally {
  await browser.close();
}

console.log(`=== PLAYWRIGHT UI E2E SUMMARY: PASS=${pass} FAIL=${fail} ===`);
if (fail > 0) process.exit(1);
