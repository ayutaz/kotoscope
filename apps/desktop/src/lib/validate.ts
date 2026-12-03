// Client-side checks that mirror the CLI's rules. They give early feedback only; the Rust
// layer and the CLI validate again and remain the authority.

export const PURGE_CONFIRMATION_WORD = "削除";
export const MAX_SURFACE_CHARS = 256;
export const MAX_LIMIT = 500;

const PROJECT_ID = /^[a-z0-9][a-z0-9._-]{0,63}$/;
// Hiragana, katakana (incl. ヴ, small kana), the prolonged sound mark and the middle dot.
const READING = /^[ぁ-ゖゝゞァ-ヺーヽヾ・]+$/;
// eslint-disable-next-line no-control-regex
const CONTROL = /[\u0000-\u001f\u007f-\u009f]/;

/** Empty means "derive from the folder name". Returns an error message or null. */
export function checkProjectId(id: string): string | null {
  if (id === "") {
    return null;
  }
  if (!PROJECT_ID.test(id) || id.includes("..")) {
    return "ID は英小文字・数字で始め、英小文字・数字・「.」「_」「-」だけの 64 文字以内にしてください（「..」は使えません）。";
  }
  return null;
}

export function checkReading(reading: string): string | null {
  const r = reading.trim();
  if (r === "") {
    return "読みを入力してください。";
  }
  if (!READING.test(r)) {
    return "読みはひらがなかカタカナで入力してください。";
  }
  return null;
}

export function checkSurface(surface: string): string | null {
  if (surface.trim() === "") {
    return "表記を入力してください。";
  }
  if (CONTROL.test(surface)) {
    return "表記に制御文字（タブや改行など）は使えません。";
  }
  if ([...surface].length > MAX_SURFACE_CHARS) {
    return `表記は ${MAX_SURFACE_CHARS} 文字以内にしてください。`;
  }
  return null;
}

export function checkLimit(limit: number): string | null {
  if (!Number.isInteger(limit) || limit < 1 || limit > MAX_LIMIT) {
    return `表示件数は 1〜${MAX_LIMIT} の整数にしてください。`;
  }
  return null;
}

export function isPurgeConfirmed(input: string): boolean {
  return input.trim() === PURGE_CONFIRMATION_WORD;
}
