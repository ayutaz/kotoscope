import type { CheckStatus, DoctorReport } from "./types";

export interface DoctorSummary {
  ok: number;
  warn: number;
  fail: number;
  overall: CheckStatus;
  /** The data directory has not been initialized (`kotoscope init` is needed). */
  needsInit: boolean;
}

/** Aggregate a doctor report. Unknown statuses count as failures (safe side). */
export function summarizeDoctor(report: DoctorReport): DoctorSummary {
  let ok = 0;
  let warn = 0;
  let fail = 0;
  let needsInit = false;
  for (const c of report.checks) {
    if (c.status === "ok") {
      ok += 1;
    } else if (c.status === "warn") {
      warn += 1;
    } else {
      fail += 1;
      if (c.name === "config" && c.detail.includes("not initialized")) {
        needsInit = true;
      }
    }
  }
  const overall: CheckStatus = fail > 0 ? "fail" : warn > 0 ? "warn" : "ok";
  return { ok, warn, fail, overall, needsInit };
}

const CHECK_LABELS: Record<string, string> = {
  version: "版",
  data_dir: "データの場所",
  config: "設定ファイル",
  privacy: "プライバシー設定",
  database: "辞書データベース",
  active_project: "アクティブなプロジェクト",
  state: "状態ファイル",
  git: "git",
};

export function checkLabel(name: string): string {
  return CHECK_LABELS[name] ?? name;
}

export function statusLabel(status: string): string {
  switch (status) {
    case "ok":
      return "正常";
    case "warn":
      return "注意";
    case "fail":
      return "失敗";
    default:
      return status;
  }
}

/** CSS class for a status; unknown statuses are shown as failures. */
export function statusClass(status: string): CheckStatus {
  return status === "ok" || status === "warn" ? status : "fail";
}
