// KO/EN 다국어 사전 키 정합성을 Node 내장 테스트 러너로 검증한다.

import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

test("i18n.ts에 ko와 en 키가 동일하게 정의되어 있다", () => {
  const src = fs.readFileSync(
    path.resolve(import.meta.dirname, "../src/lib/i18n.ts"),
    "utf8"
  );
  const koBlock = src.match(/ko:\s*\{([\s\S]*?)\},\s*en:/)?.[1] ?? "";
  const enBlock = src.match(/en:\s*\{([\s\S]*?)\},\s*\}\s*as const/)?.[1] ?? "";
  const keys = (block) =>
    [...block.matchAll(/^\s*([a-zA-Z0-9_]+)\s*:/gm)].map((m) => m[1]).sort();

  const koKeys = keys(koBlock);
  const enKeys = keys(enBlock);
  assert.ok(koKeys.length >= 10, "최소 10개 이상의 다국어 키가 있어야 한다");
  assert.deepEqual(koKeys, enKeys);
});
