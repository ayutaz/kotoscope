import type { ExportResult, Validation } from "./types";

export interface ExportFormatInfo {
  id: string;
  label: string;
  extension: string;
}

/** Formats accepted by `kotoscope dictionary export --format`, in the CLI's order. */
export const EXPORT_FORMATS: readonly ExportFormatInfo[] = [
  { id: "mozc", label: "Mozc", extension: "txt" },
  { id: "google", label: "Google 日本語入力", extension: "txt" },
  { id: "microsoft-ime", label: "Microsoft IME", extension: "txt" },
  { id: "macos", label: "macOS ユーザ辞書（plist）", extension: "plist" },
  { id: "atok", label: "ATOK", extension: "txt" },
  { id: "csv", label: "CSV（データ）", extension: "csv" },
  { id: "json", label: "JSON（データ）", extension: "json" },
  { id: "jsonl", label: "JSONL（KotoScope 形式）", extension: "jsonl" },
];

export function formatLabel(id: string): string {
  return EXPORT_FORMATS.find((f) => f.id === id)?.label ?? id;
}

export function defaultFileName(id: string): string {
  const ext = EXPORT_FORMATS.find((f) => f.id === id)?.extension ?? "txt";
  return `kotoscope-${id}.${ext}`;
}

export function summarizeExport(r: ExportResult): string {
  const where = r.output === null ? "" : `: ${r.output}`;
  const verb = r.dry_run ? "書き出せます（試し）" : "書き出しました";
  return `${formatLabel(r.format)} の形式で ${r.written} 語を${verb}（除外 ${r.skipped} 語）${where}`;
}

export interface ValidationSummary {
  ok: boolean;
  headline: string;
  warnings: string[];
}

export function summarizeValidation(v: Validation): ValidationSummary {
  const label = formatLabel(v.format);
  const warnings = v.warnings.map((w) =>
    w.line === null ? `[${w.code}] ${w.message}` : `${w.line} 行目 [${w.code}] ${w.message}`,
  );
  if (!v.valid) {
    return { ok: false, headline: `検証で問題が見つかりました（${label}）`, warnings };
  }
  const extra = warnings.length > 0 ? `、警告 ${warnings.length} 件` : "";
  return { ok: true, headline: `検証に合格しました（${label}、${v.entries} 語${extra}）`, warnings };
}
