import { describe, expect, it } from "vitest";
import { EXPORT_FORMATS, defaultFileName, formatLabel, summarizeExport, summarizeValidation } from "./exporting";

describe("EXPORT_FORMATS", () => {
  it("lists exactly the formats the CLI accepts", () => {
    expect(EXPORT_FORMATS.map((f) => f.id)).toEqual([
      "mozc",
      "google",
      "microsoft-ime",
      "macos",
      "atok",
      "csv",
      "json",
      "jsonl",
    ]);
  });

  it("gives every format a Japanese label and an extension", () => {
    for (const f of EXPORT_FORMATS) {
      expect(f.label.length).toBeGreaterThan(0);
      expect(f.extension).toMatch(/^[a-z]+$/);
    }
    expect(formatLabel("google")).toBe("Google 日本語入力");
    expect(formatLabel("unknown")).toBe("unknown");
  });
});

describe("defaultFileName", () => {
  it("uses the format's extension", () => {
    expect(defaultFileName("mozc")).toBe("kotoscope-mozc.txt");
    expect(defaultFileName("macos")).toBe("kotoscope-macos.plist");
    expect(defaultFileName("jsonl")).toBe("kotoscope-jsonl.jsonl");
  });
});

describe("summarizeExport", () => {
  it("states what was written and where", () => {
    expect(
      summarizeExport({ format: "mozc", written: 3, skipped: 1, output: "/Users/example/out.txt", dry_run: false }),
    ).toBe("Mozc の形式で 3 語を書き出しました（除外 1 語）: /Users/example/out.txt");
  });
});

describe("summarizeValidation", () => {
  it("describes a valid file without warnings", () => {
    const s = summarizeValidation({ format: "mozc", entries: 3, valid: true, warnings: [] });
    expect(s.ok).toBe(true);
    expect(s.headline).toBe("検証に合格しました（Mozc、3 語）");
    expect(s.warnings).toEqual([]);
  });

  it("lists warnings with line numbers", () => {
    const s = summarizeValidation({
      format: "atok",
      entries: 2,
      valid: true,
      warnings: [
        { line: 4, code: "long_reading", message: "読みが長い" },
        { line: null, code: "bom", message: "BOM がない" },
      ],
    });
    expect(s.headline).toBe("検証に合格しました（ATOK、2 語、警告 2 件）");
    expect(s.warnings).toEqual(["4 行目 [long_reading] 読みが長い", "[bom] BOM がない"]);
  });

  it("never reports an invalid report as passed", () => {
    const s = summarizeValidation({ format: "mozc", entries: 0, valid: false, warnings: [] });
    expect(s.ok).toBe(false);
    expect(s.headline).toBe("検証で問題が見つかりました（Mozc）");
  });
});
