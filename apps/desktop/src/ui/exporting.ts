import { open, save } from "@tauri-apps/plugin-dialog";
import * as api from "../lib/api";
import { el, replace } from "../lib/dom";
import { EXPORT_FORMATS, defaultFileName, summarizeExport, summarizeValidation } from "../lib/exporting";
import { layerLabel } from "../lib/layers";
import type { Validation } from "../lib/types";
import type { View } from "./view";
import { button, errorBox, section, withBusy } from "./common";

function validationBlock(v: Validation): HTMLElement {
  const s = summarizeValidation(v);
  return el(
    "div",
    { class: s.ok ? "validation ok" : "validation fail" },
    el("p", {}, s.headline),
    s.warnings.length === 0 ? null : el("ul", { class: "warnings" }, ...s.warnings.map((w) => el("li", {}, w))),
  );
}

function formatSelect(label: string): HTMLSelectElement {
  return el("select", { "aria-label": label }, ...EXPORT_FORMATS.map((f) => el("option", { value: f.id }, f.label)));
}

export function exportView(root: HTMLElement): View {
  const exportFormat = formatSelect("書き出す形式");
  const scopeInfo = el("p", { class: "muted" });
  const exportOut = el("div");
  const exportButton = button(
    "保存先を選んで書き出す…",
    (b) =>
      void withBusy(b, exportOut, async () => {
        const format = exportFormat.value;
        const output = await save({ title: "辞書の保存先", defaultPath: defaultFileName(format) });
        if (output === null) {
          return;
        }
        replace(exportOut, el("p", { class: "muted" }, "書き出しています…"));
        const r = await api.exportDictionary({ format, output, layers: [] });
        replace(exportOut, el("p", { class: "success" }, summarizeExport(r.export)), validationBlock(r.validation));
      }),
    "primary",
  );

  const validateFormat = formatSelect("検証する形式");
  const validateOut = el("div");
  const validateButton = button(
    "ファイルを選んで検証…",
    (b) =>
      void withBusy(b, validateOut, async () => {
        const file = await open({ multiple: false, directory: false, title: "検証する辞書ファイル" });
        if (typeof file !== "string") {
          return;
        }
        replace(validateOut, el("p", { class: "path" }, file), validationBlock(await api.validateDictionary(validateFormat.value, file)));
      }),
  );

  root.append(
    section(
      "既存の IME 向けに書き出す",
      scopeInfo,
      el("div", { class: "row" }, el("label", {}, "形式 ", exportFormat), exportButton),
      el(
        "p",
        { class: "notice" },
        "注意: 書き出したファイルをほかの IME に取り込むと、その IME の同期機能などで辞書がクラウドに送られることがあります。未公開の製品名や顧客名が含まれていないかを確かめてから取り込んでください。",
      ),
      exportOut,
    ),
    section(
      "辞書ファイルを検証する",
      el("p", { class: "muted" }, "取り込む前に、ファイルがその IME の形式に合っているかを確かめます。ファイルは読むだけで変更しません。"),
      el("div", { class: "row" }, el("label", {}, "形式 ", validateFormat), validateButton),
      validateOut,
    ),
  );

  return {
    async show() {
      try {
        const s = await api.contextStatus();
        scopeInfo.textContent = `書き出す範囲: いま使っている辞書（${s.layers.map(layerLabel).join("、")}）`;
      } catch (e) {
        replace(scopeInfo, errorBox(e));
      }
    },
  };
}
