import * as api from "../lib/api";
import { el, replace } from "../lib/dom";
import { PURGE_CONFIRMATION_WORD, isPurgeConfirmed } from "../lib/validate";
import type { View } from "./view";
import { button, confirmDialog, errorBox, section, toast, withBusy } from "./common";

export function privacyView(root: HTMLElement): View {
  const scopeSelect = el("select", { "aria-label": "学習をリセットする範囲" });
  const learningOut = el("div");
  const purgeOut = el("div");

  const resetButton = button(
    "学習をリセット…",
    (b) =>
      void withBusy(b, learningOut, async () => {
        const project = scopeSelect.value === "" ? null : scopeSelect.value;
        const what = project === null ? "すべてのプロジェクトと共通" : `プロジェクト「${project}」`;
        const yes = await confirmDialog({
          title: "学習の記録を削除しますか？",
          body: [el("p", {}, `${what}の変換の学習（選んだ候補の記録）を削除します。辞書の語は消えません。元に戻せません。`)],
          confirmLabel: "削除する",
          danger: true,
        });
        if (!yes) {
          return;
        }
        const r = await api.resetLearning(project);
        replace(learningOut, el("p", { class: "success" }, `学習の記録を ${r.removed} 件削除しました。`));
      }),
    "danger",
  );

  const purgeButton = button(
    "すべてのデータを削除…",
    (b) =>
      void withBusy(b, purgeOut, async () => {
        const plan = await api.purgePreview();
        if (plan.removed.length === 0) {
          replace(purgeOut, el("p", { class: "muted" }, "削除するデータはありません。"));
          return;
        }
        const yes = await confirmDialog({
          title: "KotoScope のデータをすべて削除しますか？",
          body: [
            el("p", {}, "次のファイルを削除します。辞書・学習・設定がすべて消え、元に戻せません。スキャンしたフォルダの中のファイルは消しません。"),
            el("ul", { class: "paths" }, ...plan.removed.map((p) => el("li", {}, p))),
          ],
          confirmLabel: "完全に削除する",
          danger: true,
          typed: { prompt: `確認のため「${PURGE_CONFIRMATION_WORD}」と入力してください`, check: isPurgeConfirmed },
        });
        if (!yes) {
          return;
        }
        const r = await api.purgeData(true);
        replace(purgeOut, el("p", { class: "success" }, `${r.removed.length} 個のファイルを削除しました。`));
        toast("すべてのデータを削除しました");
        await loadProjects();
      }),
    "danger",
  );

  async function loadProjects(): Promise<void> {
    try {
      const projects = await api.listProjects();
      replace(scopeSelect, el("option", { value: "" }, "すべて"), ...projects.map((p) => el("option", { value: p.id }, `プロジェクト: ${p.id}`)));
    } catch (e) {
      replace(scopeSelect, el("option", { value: "" }, "すべて"));
      replace(learningOut, errorBox(e));
    }
  }

  root.append(
    section(
      "KotoScope の約束",
      el(
        "ul",
        {},
        el("li", {}, "テレメトリー（利用状況の送信）はありません。"),
        el("li", {}, "この設定アプリも変換も、外部と通信しません。データはこのコンピューターの中だけにあります。"),
        el("li", {}, "学習と辞書はプロジェクトごとに分けて保存します。"),
      ),
    ),
    section("学習のリセット", el("div", { class: "row" }, el("label", {}, "範囲 ", scopeSelect), resetButton), learningOut),
    section(
      "データの完全削除",
      el("p", { class: "muted" }, "辞書、学習の記録、状態、設定ファイルを削除します。削除の前に、消えるファイルの一覧を表示します。"),
      purgeButton,
      purgeOut,
    ),
  );

  return { show: loadProjects };
}
