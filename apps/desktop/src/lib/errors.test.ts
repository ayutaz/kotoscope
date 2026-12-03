import { describe, expect, it } from "vitest";
import { describeError, toAppError } from "./errors";

describe("toAppError", () => {
  it("keeps a structured rejection from a Tauri command", () => {
    const e = toAppError({ kind: "not_found", message: "project nope is not registered", exit_code: 3 });
    expect(e).toEqual({ kind: "not_found", message: "project nope is not registered", exit_code: 3 });
  });

  it("wraps a plain string rejection as unexpected output", () => {
    const e = toAppError("command scan_project not found");
    expect(e.kind).toBe("unexpected_output");
    expect(e.message).toBe("command scan_project not found");
    expect(e.exit_code).toBeNull();
  });

  it("wraps a JS Error and keeps its message", () => {
    const e = toAppError(new Error("boom"));
    expect(e.kind).toBe("unexpected_output");
    expect(e.message).toBe("boom");
  });

  it("treats an object without a string kind as unexpected", () => {
    const e = toAppError({ kind: 3, message: "x" });
    expect(e.kind).toBe("unexpected_output");
  });

  it("drops a non-numeric exit code", () => {
    const e = toAppError({ kind: "io", message: "m", exit_code: "6" });
    expect(e.exit_code).toBeNull();
  });
});

describe("describeError", () => {
  it("explains a missing CLI and how to fix it", () => {
    const d = describeError({ kind: "cli_not_found", message: "not on PATH", exit_code: null });
    expect(d.title).toContain("kotoscope CLI が見つかりません");
    expect(d.hint).toContain("PATH");
    expect(d.detail).toBe("not on PATH");
  });

  it("explains each CLI error code in Japanese and keeps the CLI message", () => {
    const codes = [
      "invalid_input",
      "not_found",
      "policy_denied",
      "limit_exceeded",
      "io",
      "storage",
      "parse",
      "unsupported",
      "conflict",
      "internal",
      "spawn_failed",
      "unexpected_output",
    ];
    const titles = new Set<string>();
    for (const kind of codes) {
      const d = describeError({ kind, message: `msg-${kind}`, exit_code: 2 });
      expect(d.title).toMatch(/[぀-ヿ一-鿿]/);
      expect(d.detail).toBe(`msg-${kind}`);
      titles.add(d.title);
    }
    expect(titles.size).toBe(codes.length);
  });

  it("falls back to a generic title for an unknown kind and shows the kind", () => {
    const d = describeError({ kind: "brand_new", message: "m", exit_code: 42 });
    expect(d.title).toContain("brand_new");
    expect(d.detail).toBe("m");
  });

  it("mentions the exit code when known", () => {
    const d = describeError({ kind: "storage", message: "locked", exit_code: 7 });
    expect(d.hint ?? "").not.toBe("");
    expect(describeError({ kind: "storage", message: "locked", exit_code: 7 }).code).toBe("storage (終了コード 7)");
    expect(describeError({ kind: "spawn_failed", message: "x", exit_code: null }).code).toBe("spawn_failed");
  });
});
