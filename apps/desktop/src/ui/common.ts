// Shared UI pieces: error panels, busy state, notices and the confirmation dialog.

import { el, replace, type Child } from "../lib/dom";
import { describeError, toAppError } from "../lib/errors";

/** A panel describing an error from a command (kind explained in Japanese + CLI message). */
export function errorBox(err: unknown): HTMLElement {
  const d = describeError(toAppError(err));
  return el(
    "div",
    { class: "error-box", role: "alert" },
    el("p", { class: "error-title" }, d.title),
    d.hint === null ? null : el("p", { class: "error-hint" }, d.hint),
    el("pre", { class: "error-detail" }, d.detail),
    el("p", { class: "error-code" }, d.code),
  );
}

/**
 * Run `task` while `button` is disabled, and show any error in `out`.
 * Returns the result, or null when the task failed (the error is displayed, not hidden).
 */
export async function withBusy<T>(button: HTMLButtonElement | null, out: HTMLElement, task: () => Promise<T>): Promise<T | null> {
  if (button) {
    button.disabled = true;
    button.classList.add("busy");
  }
  try {
    return await task();
  } catch (e) {
    replace(out, errorBox(e));
    return null;
  } finally {
    if (button) {
      button.disabled = false;
      button.classList.remove("busy");
    }
  }
}

let toastTimer: number | undefined;

export function toast(message: string): void {
  const t = document.getElementById("toast");
  if (!t) {
    return;
  }
  t.textContent = message;
  t.hidden = false;
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    t.hidden = true;
  }, 4000);
}

export interface ConfirmOptions {
  title: string;
  body: Child[];
  confirmLabel: string;
  danger?: boolean;
  /** When set, the confirm button stays disabled until `check(input)` returns true. */
  typed?: { prompt: string; check: (input: string) => boolean };
}

/** Modal confirmation built on <dialog> (no dialog-plugin permission needed). */
export function confirmDialog(o: ConfirmOptions): Promise<boolean> {
  return new Promise((resolve) => {
    const ok = el("button", { type: "button", class: o.danger ? "danger" : "primary" }, o.confirmLabel);
    const cancel = el("button", { type: "button" }, "やめる");
    let input: HTMLInputElement | null = null;
    if (o.typed) {
      input = el("input", { type: "text", autocomplete: "off", "aria-label": o.typed.prompt });
      ok.disabled = true;
      const typed = o.typed;
      const field = input;
      field.addEventListener("input", () => {
        ok.disabled = !typed.check(field.value);
      });
    }
    const dialog = el(
      "dialog",
      { class: "confirm" },
      el("h2", {}, o.title),
      el("div", { class: "confirm-body" }, ...o.body),
      o.typed ? el("label", { class: "typed" }, o.typed.prompt, input) : null,
      el("div", { class: "actions" }, cancel, ok),
    );
    let result = false;
    ok.addEventListener("click", () => {
      result = true;
      dialog.close();
    });
    cancel.addEventListener("click", () => dialog.close());
    dialog.addEventListener("close", () => {
      dialog.remove();
      resolve(result);
    });
    document.body.appendChild(dialog);
    dialog.showModal();
    (input ?? cancel).focus();
  });
}

export function section(title: string, ...children: Child[]): HTMLElement {
  return el("section", { class: "card" }, el("h2", {}, title), ...children);
}

export function button(label: string, onClick: (b: HTMLButtonElement) => void, cls = ""): HTMLButtonElement {
  const b = el("button", { type: "button", class: cls || undefined }, label);
  b.addEventListener("click", () => onClick(b));
  return b;
}

export function definitionList(rows: [string, Child][]): HTMLElement {
  const dl = el("dl", { class: "facts" });
  for (const [k, v] of rows) {
    dl.append(el("dt", {}, k), el("dd", {}, v));
  }
  return dl;
}
