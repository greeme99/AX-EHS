// 5개국어(KO·EN·ZH·VI·ES) 다국어 사전 키 정합성을 Node 내장 테스트 러너로 검증한다.

import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

test("i18n.ts에 5개 언어(ko, en, zh, vi, es) 키가 동일하게 정의되어 있다", () => {
  const src = fs.readFileSync(
    path.resolve(import.meta.dirname, "../src/lib/i18n.ts"),
    "utf8"
  );
  const langs = ["ko", "en", "zh", "vi", "es"];
  const extractKeys = (lang) => {
    const re = new RegExp(`\\b${lang}:\\s*\\{([\\s\\S]*?)\\n  \\},`);
    const block = src.match(re)?.[1] ?? "";
    return [...block.matchAll(/^\s*([a-zA-Z0-9_]+)\s*:/gm)]
      .map((m) => m[1])
      .sort();
  };

  const base = extractKeys("ko");
  assert.ok(base.length >= 10, "최소 10개 이상의 다국어 키가 있어야 한다");
  for (const lang of langs.slice(1)) {
    assert.deepEqual(extractKeys(lang), base, `${lang} 키가 ko와 일치해야 한다`);
  }
});
