export interface TermKindInfo {
  id: string;
  label: string;
}

/** Term kinds accepted by `kotoscope dictionary add --kind`. */
export const TERM_KINDS: readonly TermKindInfo[] = [
  { id: "project", label: "プロジェクト名" },
  { id: "type", label: "型" },
  { id: "function", label: "関数" },
  { id: "module", label: "モジュール" },
  { id: "library", label: "ライブラリ" },
  { id: "tech_term", label: "技術用語" },
  { id: "file_path", label: "ファイルパス" },
  { id: "command", label: "コマンド" },
  { id: "product", label: "製品名" },
  { id: "organization", label: "組織名" },
  { id: "brand", label: "ブランド" },
  { id: "person", label: "人名" },
  { id: "business_term", label: "業務用語" },
  { id: "abbreviation", label: "略語" },
  { id: "identifier", label: "識別子" },
  { id: "other", label: "その他" },
];

export function kindLabel(id: string): string {
  return TERM_KINDS.find((k) => k.id === id)?.label ?? id;
}
