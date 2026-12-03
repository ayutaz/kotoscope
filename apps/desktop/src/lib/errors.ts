import type { AppError } from "./types";

export interface ErrorDescription {
  /** Short Japanese explanation of the error class. */
  title: string;
  /** What the user can do about it, if anything useful can be said. */
  hint: string | null;
  /** The original message (from the CLI or the app), shown verbatim. */
  detail: string;
  /** Machine code, with the CLI exit code when known. */
  code: string;
}

/** Normalize whatever a rejected `invoke` produced into an [`AppError`]. */
export function toAppError(err: unknown): AppError {
  if (typeof err === "object" && err !== null && !(err instanceof Error)) {
    const o = err as Record<string, unknown>;
    if (typeof o["kind"] === "string" && typeof o["message"] === "string") {
      const exit = o["exit_code"];
      return {
        kind: o["kind"],
        message: o["message"],
        exit_code: typeof exit === "number" && Number.isInteger(exit) ? exit : null,
      };
    }
    return { kind: "unexpected_output", message: safeStringify(err), exit_code: null };
  }
  if (err instanceof Error) {
    return { kind: "unexpected_output", message: err.message, exit_code: null };
  }
  return { kind: "unexpected_output", message: String(err), exit_code: null };
}

function safeStringify(v: unknown): string {
  try {
    return JSON.stringify(v);
  } catch {
    return String(v);
  }
}

const TABLE: Record<string, { title: string; hint: string | null }> = {
  cli_not_found: {
    title: "kotoscope CLI が見つかりません",
    hint: "アプリに同梱された kotoscope があるか、kotoscope が PATH の通った場所にあるかを確認してください。",
  },
  spawn_failed: {
    title: "kotoscope CLI を起動できませんでした",
    hint: "実行権限やセキュリティソフトによる制限がないかを確認してください。",
  },
  unexpected_output: {
    title: "kotoscope CLI から想定外の応答がありました",
    hint: "CLI と設定アプリの版が合っているかを確認してください。",
  },
  invalid_input: { title: "入力が正しくありません", hint: "入力した値を確認してください。" },
  not_found: { title: "対象が見つかりません", hint: "フォルダやプロジェクトが存在するかを確認してください。" },
  policy_denied: {
    title: "安全のための規則により拒否されました",
    hint: "秘密ファイルや登録したフォルダの外は読みません。",
  },
  limit_exceeded: { title: "上限を超えました", hint: "ファイルの数や大きさの上限は設定ファイルで変えられます。" },
  io: { title: "ファイルの読み書きに失敗しました", hint: "場所と権限を確認してください。" },
  storage: {
    title: "辞書データベースの操作に失敗しました",
    hint: "ほかの kotoscope が動いていないかを確認し、もう一度試してください。",
  },
  parse: { title: "内容を解釈できませんでした", hint: null },
  unsupported: { title: "対応していない形式・機能です", hint: null },
  conflict: { title: "既存のものと衝突しました", hint: "同じ ID のプロジェクトが別のフォルダで登録されていないかを確認してください。" },
  internal: { title: "kotoscope の内部エラーです", hint: "不具合の可能性があります。報告していただけると助かります。" },
};

/** Japanese description of an error for display. Unknown kinds are shown as they are. */
export function describeError(err: AppError): ErrorDescription {
  const known = TABLE[err.kind];
  return {
    title: known?.title ?? `不明なエラー（${err.kind}）`,
    hint: known?.hint ?? null,
    detail: err.message,
    code: err.exit_code === null ? err.kind : `${err.kind} (終了コード ${err.exit_code})`,
  };
}
