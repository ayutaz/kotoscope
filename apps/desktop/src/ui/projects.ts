import { open } from "@tauri-apps/plugin-dialog";
import * as api from "../lib/api";
import { el, replace } from "../lib/dom";
import { roleLabel } from "../lib/layers";
import { summarizeScan } from "../lib/scan";
import type { Project, ScanResult } from "../lib/types";
import { checkProjectId } from "../lib/validate";
import type { View } from "./view";
import { button, confirmDialog, definitionList, errorBox, section, toast, withBusy } from "./common";

export function projectsView(root: HTMLElement): View {
  const listOut = el("div");
  const addOut = el("div");
  const pathField = el("input", { type: "text", readonly: true, placeholder: "フォルダを選んでください", "aria-label": "フォルダ" });
  const idField = el("input", { type: "text", placeholder: "省略するとフォルダ名から作ります", autocomplete: "off", spellcheck: "false" });
  const idError = el("p", { class: "field-error" });
  const activateBox = el("input", { type: "checkbox", checked: true });
  let selectedPath: string | null = null;
  let preview: { path: string; id: string | null; result: ScanResult } | null = null;

  idField.addEventListener("input", () => {
    idError.textContent = checkProjectId(idField.value.trim()) ?? "";
    preview = null;
    replace(addOut);
  });

  const chooseButton = button("フォルダを選ぶ…", (b) =>
    void withBusy(b, addOut, async () => {
      const picked = await open({ directory: true, multiple: false, title: "スキャンするフォルダ" });
      if (typeof picked === "string") {
        selectedPath = picked;
        pathField.value = picked;
        preview = null;
        replace(addOut);
      }
    }),
  );

  const previewButton = button(
    "試し読み（保存しない）",
    (b) => {
      const id = idField.value.trim();
      const err = checkProjectId(id);
      if (selectedPath === null) {
        replace(addOut, el("p", { class: "field-error" }, "先にフォルダを選んでください。"));
        return;
      }
      if (err !== null) {
        idError.textContent = err;
        return;
      }
      const path = selectedPath;
      void withBusy(b, addOut, async () => {
        replace(addOut, el("p", { class: "muted" }, "読み込んでいます…"));
        const result = await api.scanProject({ path, id: id === "" ? null : id, dryRun: true, activate: false });
        preview = { path, id: id === "" ? null : id, result };
        renderPreview(result);
      });
    },
    "primary",
  );

  function renderPreview(r: ScanResult): void {
    const s = summarizeScan(r);
    const registerButton = button(
      "登録してスキャン",
      (b) => {
        if (!preview) {
          return;
        }
        const p = preview;
        void withBusy(b, addOut, async () => {
          const done = await api.scanProject({ path: p.path, id: p.id, dryRun: false, activate: activateBox.checked });
          const ds = summarizeScan(done);
          replace(addOut, el("p", { class: "success" }, ds.headline), el("ul", {}, ...ds.facts.map((f) => el("li", {}, f))));
          toast(ds.headline);
          preview = null;
          await loadList();
        });
      },
      "primary",
    );
    replace(
      addOut,
      el("h3", {}, s.headline),
      el("p", { class: "muted" }, r.root),
      el("ul", {}, ...s.facts.map((f) => el("li", {}, f))),
      s.top.length === 0
        ? el("p", { class: "muted" }, "用語は見つかりませんでした。")
        : el(
            "table",
            { class: "entries" },
            el("thead", {}, el("tr", {}, el("th", {}, "表記"), el("th", {}, "読み"), el("th", {}, "種類"))),
            el("tbody", {}, ...s.top.map((t) => el("tr", {}, el("td", {}, t.surface), el("td", {}, t.readings), el("td", {}, t.kind)))),
          ),
      el("label", { class: "check" }, activateBox, "スキャン後にこのプロジェクトを有効にする"),
      el("div", { class: "actions" }, registerButton),
    );
  }

  function projectRow(p: Project): HTMLElement {
    const rowOut = el("div");
    const actions = el("div", { class: "actions" });
    if (p.active) {
      actions.append(
        button("無効にする", (b) =>
          void withBusy(b, rowOut, async () => {
            await api.deactivateProject();
            toast("プロジェクトを無効にしました（共通の辞書だけを使います）");
            await loadList();
          }),
        ),
      );
    } else {
      actions.append(
        button("有効にする", (b) =>
          void withBusy(b, rowOut, async () => {
            await api.activateProject(p.id);
            toast(`有効にしました: ${p.id}`);
            await loadList();
          }),
        ),
      );
    }
    actions.append(
      button("再スキャン", (b) =>
        void withBusy(b, rowOut, async () => {
          const r = await api.scanProject({ path: p.root, id: p.id, dryRun: false, activate: false });
          const s = summarizeScan(r);
          replace(rowOut, el("p", { class: "success" }, s.headline));
          await loadList();
        }),
      ),
      button(
        "削除…",
        (b) =>
          void withBusy(b, rowOut, async () => {
            const plan = await api.removeProject(p.id, true);
            const yes = await confirmDialog({
              title: `プロジェクト「${plan.project}」を削除しますか？`,
              body: [
                el("p", {}, "このプロジェクトの登録、辞書、学習の記録を削除します。フォルダの中のファイルは消しません。"),
                el("p", {}, el("code", {}, plan.root)),
              ],
              confirmLabel: "削除する",
              danger: true,
            });
            if (!yes) {
              return;
            }
            await api.removeProject(p.id, false);
            toast(`削除しました: ${p.id}`);
            await loadList();
          }),
        "danger",
      ),
    );
    return el(
      "li",
      { class: p.active ? "project active" : "project" },
      el(
        "div",
        { class: "project-head" },
        el("strong", {}, p.id),
        p.active ? el("span", { class: "badge ok" }, "有効") : null,
        el("span", { class: "muted" }, `${p.entries} 語`),
        p.role === null ? null : el("span", { class: "muted" }, roleLabel(p.role)),
      ),
      el("p", { class: "path" }, p.root),
      actions,
      rowOut,
    );
  }

  async function loadList(): Promise<void> {
    try {
      const projects = await api.listProjects();
      replace(
        listOut,
        projects.length === 0
          ? el("p", { class: "muted" }, "まだプロジェクトがありません。下からフォルダを追加してください。")
          : el("ul", { class: "projects" }, ...projects.map(projectRow)),
      );
    } catch (e) {
      replace(listOut, errorBox(e));
    }
  }

  root.append(
    section("登録したプロジェクト", listOut),
    section(
      "プロジェクトを追加",
      el(
        "p",
        { class: "muted" },
        "選んだフォルダの中だけを読みます。.env や秘密鍵などの秘密ファイルは読みません。まず試し読みで、抽出される語を確かめてから登録します。",
      ),
      definitionList([
        ["フォルダ", el("div", { class: "row" }, pathField, chooseButton)],
        ["ID（任意）", el("div", {}, idField, idError)],
      ]),
      el("div", { class: "actions" }, previewButton),
      addOut,
    ),
  );

  return { show: loadList };
}
