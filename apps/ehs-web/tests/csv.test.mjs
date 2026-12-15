// Node 22 내장 테스트 러너로 RFC 4180 CSV 직렬화 및 UTF-8 BOM 규칙을 검증한다.

import test from "node:test";
import assert from "node:assert/strict";

function escapeCell(value) {
  const s = value == null ? "" : String(value);
  if (/[",\r\n]/.test(s)) {
    return `"${s.replace(/"/g, '""')}"`;
  }
  return s;
}

function serializeCsv(headers, rows) {
  const lines = [
    headers.map(escapeCell).join(","),
    ...rows.map((r) => r.map(escapeCell).join(",")),
  ];
  return "\uFEFF" + lines.join("\r\n");
}

test("UTF-8 BOM과 RFC 4180 쉼표·따옴표 이스케이프를 준수한다", () => {
  const out = serializeCsv(
    ["사업장", "제목"],
    [["P01", '배터리 "고온", 경보']]
  );
  assert.ok(out.startsWith("\uFEFF"));
  assert.equal(out, '\uFEFF사업장,제목\r\nP01,"배터리 ""고온"", 경보"');
});
