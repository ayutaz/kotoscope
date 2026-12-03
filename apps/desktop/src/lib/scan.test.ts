import { describe, expect, it } from "vitest";
import { summarizeScan } from "./scan";
import type { ScanResult } from "./types";

const base: ScanResult = {
  project: "demo",
  root: "/Users/example/work/proj",
  dry_run: true,
  regenerated: false,
  files_indexed: 1,
  files_skipped: 1,
  documents: 2,
  terms: 3,
  entries: 3,
  unreadable: 0,
  added: 0,
  updated: 0,
  removed: 0,
  unchanged: 0,
  preserved_user_edits: 0,
  layer_version: null,
  timings: { scan_ms: 22, extract_ms: 13, reading_ms: 87, store_ms: 0 },
  total_ms: 122,
  top: [
    { kind: "tech_term", readings: ["えすきゅーらいと", "すくらいと"], score: 0.51, surface: "SQLite" },
  ],
};

describe("summarizeScan", () => {
  it("describes a dry run without claiming anything was saved", () => {
    const s = summarizeScan(base);
    expect(s.headline).toBe("試し読み（保存していません）: demo");
    expect(s.facts).toContain("読んだファイル 1 件（除外 1 件）");
    expect(s.facts).toContain("用語 3 件 → 辞書の語 3 件");
    expect(s.facts).toContain("所要 122 ms");
    expect(s.facts.join("\n")).not.toMatch(/追加/);
  });

  it("reports the diff of a real scan", () => {
    const s = summarizeScan({
      ...base,
      dry_run: false,
      regenerated: true,
      added: 3,
      updated: 1,
      removed: 2,
      unchanged: 4,
      preserved_user_edits: 5,
      layer_version: 2,
    });
    expect(s.headline).toBe("スキャンしました: demo（版 2）");
    expect(s.facts).toContain("追加 3 / 更新 1 / 削除 2 / 変更なし 4");
    expect(s.facts).toContain("利用者の修正 5 件を保持");
  });

  it("says when nothing changed since the last scan", () => {
    const s = summarizeScan({ ...base, dry_run: false, regenerated: false, total_ms: 9 });
    expect(s.headline).toBe("前回のスキャンから変更はありません: demo");
  });

  it("mentions terms that had no reading", () => {
    expect(summarizeScan({ ...base, unreadable: 4 }).facts).toContain("読みを作れず除いた用語 4 件");
    expect(summarizeScan(base).facts.join("\n")).not.toMatch(/読みを作れず/);
  });

  it("lists the top terms with all readings", () => {
    const s = summarizeScan(base);
    expect(s.top).toEqual([{ surface: "SQLite", readings: "えすきゅーらいと、すくらいと", kind: "技術用語" }]);
  });
});
