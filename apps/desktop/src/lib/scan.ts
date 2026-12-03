import { kindLabel } from "./kinds";
import type { ScanResult } from "./types";

export interface ScanSummary {
  headline: string;
  facts: string[];
  top: { surface: string; readings: string; kind: string }[];
}

export function summarizeScan(r: ScanResult): ScanSummary {
  let headline: string;
  if (r.dry_run) {
    headline = `試し読み（保存していません）: ${r.project}`;
  } else if (!r.regenerated) {
    headline = `前回のスキャンから変更はありません: ${r.project}`;
  } else {
    headline =
      r.layer_version === null ? `スキャンしました: ${r.project}` : `スキャンしました: ${r.project}（版 ${r.layer_version}）`;
  }
  const facts = [
    `読んだファイル ${r.files_indexed} 件（除外 ${r.files_skipped} 件）`,
    `用語 ${r.terms} 件 → 辞書の語 ${r.entries} 件`,
  ];
  if (!r.dry_run && r.regenerated) {
    facts.push(`追加 ${r.added} / 更新 ${r.updated} / 削除 ${r.removed} / 変更なし ${r.unchanged}`);
    if (r.preserved_user_edits > 0) {
      facts.push(`利用者の修正 ${r.preserved_user_edits} 件を保持`);
    }
  }
  if (r.unreadable > 0) {
    facts.push(`読みを作れず除いた用語 ${r.unreadable} 件`);
  }
  facts.push(`所要 ${r.total_ms} ms`);
  return {
    headline,
    facts,
    top: r.top.map((t) => ({ surface: t.surface, readings: t.readings.join("、"), kind: kindLabel(t.kind) })),
  };
}
