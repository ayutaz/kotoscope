import "./styles.css";
import { dictionaryView } from "./ui/dictionary";
import { exportView } from "./ui/exporting";
import { privacyView } from "./ui/privacy";
import { projectsView } from "./ui/projects";
import { statusView } from "./ui/status";
import type { View } from "./ui/view";

const factories: Record<string, (root: HTMLElement) => View> = {
  status: statusView,
  projects: projectsView,
  dictionary: dictionaryView,
  export: exportView,
  privacy: privacyView,
};

const views = new Map<string, View>();

function panel(name: string): HTMLElement {
  const p = document.querySelector<HTMLElement>(`[data-panel="${name}"]`);
  if (!p) {
    throw new Error(`missing panel ${name}`);
  }
  return p;
}

function select(name: string): void {
  for (const tab of document.querySelectorAll<HTMLButtonElement>("[data-tab]")) {
    const on = tab.dataset["tab"] === name;
    tab.setAttribute("aria-selected", String(on));
    tab.tabIndex = on ? 0 : -1;
    panel(tab.dataset["tab"] ?? "").hidden = !on;
  }
  let view = views.get(name);
  if (!view) {
    const factory = factories[name];
    if (!factory) {
      return;
    }
    view = factory(panel(name));
    views.set(name, view);
  }
  void view.show();
}

for (const tab of document.querySelectorAll<HTMLButtonElement>("[data-tab]")) {
  tab.addEventListener("click", () => select(tab.dataset["tab"] ?? "status"));
}
select("status");
