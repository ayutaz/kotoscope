import * as api from "../lib/api";
import { checkLabel, statusClass, statusLabel, summarizeDoctor } from "../lib/doctor";
import { el, replace } from "../lib/dom";
import { layersInPriorityText, roleLabel } from "../lib/layers";
import type { View } from "./view";
import { button, definitionList, errorBox, section, toast, withBusy } from "./common";

const SOURCE_LABELS: Record<string, string> = { manual: "手動", hint: "連携（IDE・シェル）からの通知" };

export function statusView(root: HTMLElement): View {
  const cliOut = el("div");
  const contextOut = el("div");
  const doctorOut = el("div");
  const refreshButton = button("再確認", () => void refresh());

  root.append(
    el("div", { class: "toolbar" }, refreshButton),
    section("kotoscope CLI", cliOut),
    section("アクティブな文脈", contextOut),
    section("診断（doctor）", doctorOut),
  );

  async function loadCli(): Promise<void> {
    try {
      const info = await api.cliInfo();
      replace(
        cliOut,
        definitionList([
          ["場所", el("code", {}, info.path)],
          ["種類", info.source === "sidecar" ? "アプリに同梱" : "PATH 上の kotoscope"],
        ]),
      );
    } catch (e) {
      replace(cliOut, errorBox(e));
    }
  }

  async function loadContext(): Promise<void> {
    try {
      const s = await api.contextStatus();
      replace(
        contextOut,
        definitionList([
          ["プロジェクト", s.project ?? "なし（共通の辞書だけ）"],
          ["職種", s.role === null ? "未設定" : roleLabel(s.role)],
          ["切り替えの由来", s.source === null ? "―" : (SOURCE_LABELS[s.source] ?? s.source)],
          ["アプリ", s.app ?? "不明"],
          ["使う辞書（優先の高い順）", layersInPriorityText(s.layers)],
        ]),
      );
    } catch (e) {
      replace(contextOut, errorBox(e));
    }
  }

  async function loadDoctor(): Promise<void> {
    try {
      const report = await api.doctor();
      const sum = summarizeDoctor(report);
      const rows = report.checks.map((c) =>
        el(
          "tr",
          {},
          el("td", {}, el("span", { class: `badge ${statusClass(c.status)}` }, statusLabel(c.status))),
          el("td", {}, checkLabel(c.name)),
          el("td", { class: "detail" }, c.detail),
        ),
      );
      const initArea = el("div");
      if (sum.needsInit) {
        const out = el("div");
        const b = button(
          "初期化する",
          (btn) =>
            void withBusy(btn, out, async () => {
              const r = await api.initData();
              toast(r.created ? `初期化しました: ${r.data_dir}` : `初期化済みです: ${r.data_dir}`);
              await refresh();
            }),
          "primary",
        );
        initArea.append(
          el("p", { class: "notice" }, "まだ初期化されていません。設定ファイルと辞書データベースを作ります。"),
          b,
          out,
        );
      }
      replace(
        doctorOut,
        el(
          "p",
          { class: `summary ${sum.overall}` },
          `正常 ${sum.ok} / 注意 ${sum.warn} / 失敗 ${sum.fail}`,
        ),
        initArea,
        el("table", { class: "checks" }, el("tbody", {}, ...rows)),
      );
    } catch (e) {
      replace(doctorOut, errorBox(e));
    }
  }

  async function refresh(): Promise<void> {
    refreshButton.disabled = true;
    try {
      await Promise.all([loadCli(), loadContext(), loadDoctor()]);
    } finally {
      refreshButton.disabled = false;
    }
  }

  return { show: refresh };
}
