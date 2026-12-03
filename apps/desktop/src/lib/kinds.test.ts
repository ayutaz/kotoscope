import { describe, expect, it } from "vitest";
import { TERM_KINDS, kindLabel } from "./kinds";

describe("TERM_KINDS", () => {
  it("covers every kind the CLI knows, with other last", () => {
    expect(TERM_KINDS.map((k) => k.id)).toEqual([
      "project",
      "type",
      "function",
      "module",
      "library",
      "tech_term",
      "file_path",
      "command",
      "product",
      "organization",
      "brand",
      "person",
      "business_term",
      "abbreviation",
      "identifier",
      "other",
    ]);
  });

  it("labels kinds in Japanese and keeps unknown ids", () => {
    expect(kindLabel("tech_term")).toBe("技術用語");
    expect(kindLabel("other")).toBe("その他");
    expect(kindLabel("new_kind")).toBe("new_kind");
  });
});
