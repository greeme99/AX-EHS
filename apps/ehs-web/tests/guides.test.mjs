// 플레이북·사용설명서 레지스트리의 링크 유효성, ID 전역 유일성, 상단 메뉴 노출을 검증한다.

import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";

const APP_DIR = path.resolve("src/app");
const REGISTRY_PATH = path.resolve("src/data/guidesRegistry.ts");
const SHELL_PATH = path.resolve("src/components/EhsShell.tsx");

function collectRoutes(dir, base = "") {
  const routes = new Set();
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      for (const r of collectRoutes(full, `${base}/${entry.name}`)) routes.add(r);
    } else if (entry.name === "page.tsx") {
      routes.add(base || "/");
    }
  }
  return routes;
}

test("guidesRegistry.ts의 모든 링크가 실제 src/app 라우트와 일치한다", () => {
  const routes = collectRoutes(APP_DIR);
  const src = fs.readFileSync(REGISTRY_PATH, "utf8");
  const links = [...src.matchAll(/to:\s*"([^"]+)"/g)].map((m) => m[1]);
  assert.ok(links.length >= 10, `expected >= 10 links, got ${links.length}`);
  for (const to of links) {
    const clean = to.split(/[?#]/)[0] || "/";
    assert.ok(routes.has(clean), `broken registry route link: ${to}`);
  }
});

test("플레이북 시나리오 및 사용설명서 주제 ID가 전역에서 유일하다", () => {
  const src = fs.readFileSync(REGISTRY_PATH, "utf8");
  const ids = [...src.matchAll(/id:\s*"((?:MAN|PB)-[A-Z0-9-]+)"/g)].map((m) => m[1]);
  assert.equal(ids.length, new Set(ids).size, `duplicate IDs found: ${ids.join(", ")}`);
  assert.ok(ids.length >= 13, `expected >= 13 manual+playbook IDs, got ${ids.length}`);
});

test("STD-UI-10: EhsShell 헤더에 GuideMenu(사용자 가이드)만 노출되고 탭바 중복(/playbooks, /manual)이 없다", () => {
  const shell = fs.readFileSync(SHELL_PATH, "utf8");
  assert.ok(shell.includes("<GuideMenu />"), "missing <GuideMenu /> in GNB header");
  assert.ok(!shell.includes('href: "/playbooks"'), "duplicate /playbooks tab must be removed from TABS");
  assert.ok(!shell.includes('href: "/manual"'), "duplicate /manual tab must be removed from TABS");
});
