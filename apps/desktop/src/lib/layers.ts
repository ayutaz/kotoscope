export interface ParsedLayer {
  kind: string;
  scope: string | null;
}

const KIND_LABELS: Record<string, string> = {
  global: "共通辞書",
  role: "職種",
  team: "チーム",
  app: "アプリ",
  project: "プロジェクト",
  document: "文書",
  user: "ユーザー辞書",
  temporary: "一時辞書",
};

const ROLE_LABELS: Record<string, string> = {
  engineer: "エンジニア",
  marketing: "マーケティング",
  bizdev: "ビジネス開発",
};

/** `"project:demo"` → `{ kind: "project", scope: "demo" }`. */
export function parseLayer(layer: string): ParsedLayer {
  const i = layer.indexOf(":");
  if (i < 0) {
    return { kind: layer, scope: null };
  }
  return { kind: layer.slice(0, i), scope: layer.slice(i + 1) };
}

/** Japanese label for a layer string. Unknown kinds are shown as they are. */
export function roleLabel(role: string): string {
  return ROLE_LABELS[role] ?? role;
}

export function layerLabel(layer: string): string {
  const { kind, scope } = parseLayer(layer);
  const label = KIND_LABELS[kind];
  if (label === undefined) {
    return layer;
  }
  if (scope === null) {
    return label;
  }
  return `${label}: ${kind === "role" ? roleLabel(scope) : scope}`;
}

/** Layers from highest to lowest priority, joined with `>`. */
export function layersInPriorityText(layers: readonly string[]): string {
  if (layers.length === 0) {
    return "（なし）";
  }
  return layers.map(layerLabel).join(" > ");
}
