import * as api from "../lib/api";
import { el, replace } from "../lib/dom";
import { TERM_KINDS, kindLabel } from "../lib/kinds";
import { layerLabel } from "../lib/layers";
import type { Entry } from "../lib/types";
import { checkLimit, checkReading, checkSurface } from "../lib/validate";
import type { View } from "./view";
import { button, errorBox, section, toast, withBusy } from "./common";

const DEFAULT_LIMIT = 100;

export function dictionaryView(root: HTMLElement): View {
  const layerSelect = el("select", { "aria-label": "層" });
  const limitField = el("input", { type: "number", min: "1", max: "500", value: String(DEFAULT_LIMIT), "aria-label": "表示件数" });
  const queryField = el("input", { type: "search", placeholder: "表記か読みで検索", autocomplete: "off", spellcheck: "false" });
  const resultOut = el("div");
  const tableOut = el("div");
  let lastQuery: (() => Promise<Entry[]>) | null = null;

  function limit(): number | null {
    const n = Number(limitField.value);
    const err = checkLimit(n);
    if (err !== null) {
      replace(resultOut, el("p", { class: "field-error" }, err));
      return null;
    }
    return n;
  }

  function selectedLayer(): string | null {
    return layerSelect.value === "" ? null : layerSelect.value;
  }

  async function runQuery(q: () => Promise<Entry[]>, b: HTMLButtonElement | null): Promise<void> {
    lastQuery = q;
    replace(resultOut);
    await withBusy(b, resultOut, async () => {
      renderEntries(await q());
    });
  }

  const listButton = button("層の語を表示", (b) => {
    const layer = selectedLayer();
    const n = limit();
    if (layer === null) {
      replace(resultOut, el("p", { class: "field-error" }, "層を選んでください。"));
      return;
    }
    if (n === null) {
      return;
    }
    void runQuery(() => api.listEntries(layer, n), b);
  });

  const searchButton = button(
    "検索",
    (b) => {
      const query = queryField.value.trim();
      const n = limit();
      if (query === "") {
        replace(resultOut, el("p", { class: "field-error" }, "検索する語を入力してください。"));
        return;
      }
      if (n === null) {
        return;
      }
      const layer = selectedLayer();
      void runQuery(() => api.searchEntries(query, layer, n), b);
    },
    "primary",
  );
  queryField.addEventListener("keydown", (ev) => {
    if (ev.key === "Enter") {
      searchButton.click();
    }
  });

  async function rerun(): Promise<void> {
    if (lastQuery) {
      await runQuery(lastQuery, null);
    }
  }

  function correctionRow(e: Entry, colspan: number): HTMLTableRowElement {
    const oldSelect = el("select", { "aria-label": "直す読み" }, ...e.readings.map((r) => el("option", { value: r }, r)));
    const newField = el("input", { type: "text", placeholder: "新しい読み（ひらがな）", autocomplete: "off", spellcheck: "false" });
    const out = el("div");
    const save = button(
      "読みを直す",
      (b) => {
        const err = checkReading(newField.value);
        if (err !== null) {
          replace(out, el("p", { class: "field-error" }, err));
          return;
        }
        void withBusy(b, out, async () => {
          const r = await api.correctReading({ surface: e.surface, oldReading: oldSelect.value, newReading: newField.value.trim(), layer: e.layer });
          toast(`${r.surface}: ${r.old} → ${r.new}`);
          await rerun();
        });
      },
      "primary",
    );
    const td = el("td", { colspan: String(colspan) }, el("div", { class: "row" }, oldSelect, "→", newField, save), out);
    return el("tr", { class: "correction", hidden: true }, td);
  }

  function renderEntries(entries: Entry[]): void {
    if (entries.length === 0) {
      replace(tableOut, el("p", { class: "muted" }, "該当する語はありません。"));
      return;
    }
    const body = el("tbody");
    for (const e of entries) {
      const rowOut = el("div");
      const fix = correctionRow(e, 6);
      const toggle = button(e.enabled ? "無効にする" : "有効にする", (b) =>
        void withBusy(b, rowOut, async () => {
          // An entry is keyed by (layer, surface, reading); the first reading identifies it.
          const reading = e.readings[0];
          if (reading === undefined) {
            throw { kind: "invalid_input", message: "この語には読みがありません", exit_code: null };
          }
          const r = await api.setEntryEnabled({ surface: e.surface, reading, layer: e.layer, enabled: !e.enabled });
          toast(`${r.surface} を${r.enabled ? "有効" : "無効"}にしました（${layerLabel(r.layer)}）`);
          await rerun();
        }),
      );
      const edit = button("読みを修正", () => {
        fix.hidden = !fix.hidden;
      });
      body.append(
        el(
          "tr",
          { class: e.enabled ? "" : "disabled" },
          el("td", {}, e.surface),
          el("td", {}, e.readings.join("、")),
          el("td", {}, kindLabel(e.kind)),
          el("td", {}, layerLabel(e.layer)),
          el("td", {}, e.enabled ? "有効" : "無効"),
          el("td", { class: "row-actions" }, toggle, edit, rowOut),
        ),
        fix,
      );
    }
    replace(
      tableOut,
      el(
        "table",
        { class: "entries" },
        el(
          "thead",
          {},
          el("tr", {}, el("th", {}, "表記"), el("th", {}, "読み"), el("th", {}, "種類"), el("th", {}, "層"), el("th", {}, "状態"), el("th", {}, "操作")),
        ),
        body,
      ),
    );
  }

  // --- add form ---
  const surfaceField = el("input", { type: "text", placeholder: "例: KotoScope", autocomplete: "off", spellcheck: "false" });
  const readingField = el("input", { type: "text", placeholder: "例: ことすこーぷ", autocomplete: "off", spellcheck: "false" });
  const kindSelect = el("select", { "aria-label": "種類" }, ...TERM_KINDS.map((k) => el("option", { value: k.id, selected: k.id === "other" }, k.label)));
  const addOut = el("div");
  const addButton = button(
    "ユーザー辞書に追加",
    (b) => {
      const err = checkSurface(surfaceField.value) ?? checkReading(readingField.value);
      if (err !== null) {
        replace(addOut, el("p", { class: "field-error" }, err));
        return;
      }
      void withBusy(b, addOut, async () => {
        const e = await api.addEntry({ surface: surfaceField.value, reading: readingField.value.trim(), kind: kindSelect.value, layer: null });
        replace(addOut, el("p", { class: "success" }, `追加しました: ${e.surface}（${e.readings.join("、")}）→ ${layerLabel(e.layer)}`));
        surfaceField.value = "";
        readingField.value = "";
        await loadLayers();
      });
    },
    "primary",
  );

  async function loadLayers(): Promise<void> {
    try {
      const layers = await api.listLayers();
      const current = layerSelect.value;
      replace(
        layerSelect,
        el("option", { value: "" }, "（すべての層）"),
        ...layers.map((l) =>
          el("option", { value: l.layer, selected: l.layer === current }, `${layerLabel(l.layer)}（${l.enabled_entries} / ${l.entries} 語）`),
        ),
      );
    } catch (e) {
      replace(resultOut, errorBox(e));
    }
  }

  root.append(
    section(
      "辞書を見る",
      el(
        "div",
        { class: "row" },
        el("label", {}, "層 ", layerSelect),
        el("label", {}, "表示件数 ", limitField),
        listButton,
      ),
      el("div", { class: "row" }, queryField, searchButton),
      resultOut,
      tableOut,
    ),
    section(
      "語を追加",
      el("p", { class: "muted" }, "追加した語と修正した読みは、再スキャンしても残ります。"),
      el("div", { class: "row" }, el("label", {}, "表記 ", surfaceField), el("label", {}, "読み ", readingField), el("label", {}, "種類 ", kindSelect), addButton),
      addOut,
    ),
  );

  return { show: loadLayers };
}
