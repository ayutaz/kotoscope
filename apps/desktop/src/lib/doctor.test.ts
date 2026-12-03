import { describe, expect, it } from "vitest";
import { checkLabel, statusLabel, summarizeDoctor } from "./doctor";
import type { DoctorReport } from "./types";

const uninitialized: DoctorReport = {
  checks: [
    { name: "version", status: "ok", detail: "kotoscope 0.1.0 (macos aarch64)" },
    { name: "data_dir", status: "ok", detail: "/Users/example/Library/Application Support/kotoscope" },
    { name: "config", status: "fail", detail: "not initialized; run `kotoscope init`" },
    { name: "git", status: "ok", detail: "git version 2.50.1" },
  ],
  failed: 1,
};

describe("summarizeDoctor", () => {
  it("counts statuses and detects an uninitialized data directory", () => {
    const s = summarizeDoctor(uninitialized);
    expect(s).toEqual({ ok: 3, warn: 0, fail: 1, overall: "fail", needsInit: true });
  });

  it("reports ok when every check passed", () => {
    const s = summarizeDoctor({
      checks: [
        { name: "version", status: "ok", detail: "v" },
        { name: "config", status: "ok", detail: "/x/config.toml" },
      ],
      failed: 0,
    });
    expect(s).toEqual({ ok: 2, warn: 0, fail: 0, overall: "ok", needsInit: false });
  });

  it("reports warn when the worst check is a warning", () => {
    const s = summarizeDoctor({
      checks: [
        { name: "git", status: "warn", detail: "git not found" },
        { name: "config", status: "ok", detail: "c" },
      ],
      failed: 0,
    });
    expect(s.overall).toBe("warn");
    expect(s.needsInit).toBe(false);
  });

  it("does not ask for init when the config is broken rather than missing", () => {
    const s = summarizeDoctor({
      checks: [{ name: "config", status: "fail", detail: "invalid_input: bad toml" }],
      failed: 1,
    });
    expect(s.needsInit).toBe(false);
    expect(s.overall).toBe("fail");
  });

  it("treats an unknown status as a failure (safe side)", () => {
    const s = summarizeDoctor({
      checks: [{ name: "x", status: "weird" as never, detail: "" }],
      failed: 0,
    });
    expect(s.fail).toBe(1);
    expect(s.overall).toBe("fail");
  });
});

describe("labels", () => {
  it("names known checks in Japanese and keeps unknown names", () => {
    expect(checkLabel("config")).toBe("設定ファイル");
    expect(checkLabel("database")).toBe("辞書データベース");
    expect(checkLabel("something_new")).toBe("something_new");
  });

  it("names statuses", () => {
    expect(statusLabel("ok")).toBe("正常");
    expect(statusLabel("warn")).toBe("注意");
    expect(statusLabel("fail")).toBe("失敗");
  });
});
