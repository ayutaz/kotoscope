/**
 * VS Code / Cursor glue: watches the active editor, workspace folders and
 * window focus, and tells the local KotoScope CLI which project is active.
 *
 * No telemetry, no network. Paths are handed only to the local `kotoscope`
 * executable. Nothing runs in untrusted workspaces.
 */
import * as path from "node:path";
import * as vscode from "vscode";
import { FailureNotifier } from "./core/failureNotifier";
import { runHint } from "./core/runner";
import { HintScheduler } from "./core/scheduler";
import { selectHintPath } from "./core/selectPath";

const SECTION = "kotoscope";
const TIMEOUT_MS = 3000;
const DEFAULT_DEBOUNCE_MS = 500;

interface Settings {
  enabled: boolean;
  executablePath: string;
  debounceMs: number;
}

function readSettings(): Settings {
  const c = vscode.workspace.getConfiguration(SECTION);
  const debounce = c.get<number>("debounceMs", DEFAULT_DEBOUNCE_MS);
  const exe = c.get<string>("executablePath", "kotoscope").trim();
  return {
    enabled: c.get<boolean>("enabled", true),
    executablePath: exe.length > 0 ? exe : "kotoscope",
    debounceMs: Number.isFinite(debounce) ? Math.max(0, debounce) : DEFAULT_DEBOUNCE_MS,
  };
}

function currentHintPath(): string | undefined {
  return selectHintPath(
    {
      activeFile: vscode.window.activeTextEditor?.document.uri,
      folders: (vscode.workspace.workspaceFolders ?? []).map((f) => f.uri),
    },
    path,
  );
}

export function activate(context: vscode.ExtensionContext): void {
  const output = vscode.window.createOutputChannel("KotoScope");
  context.subscriptions.push(output);
  const log = (message: string): void => output.appendLine(`[${new Date().toISOString()}] ${message}`);

  let settings = readSettings();
  const notifier = new FailureNotifier({
    log,
    popup: (message) => {
      void vscode.window.showWarningMessage(message, "Show Log").then((choice) => {
        if (choice === "Show Log") output.show(true);
      });
    },
  });
  const scheduler = new HintScheduler({
    debounceMs: settings.debounceMs,
    send: (p) => runHint(settings.executablePath, p, { timeoutMs: TIMEOUT_MS }),
    onResult: (p, result) => notifier.report(p, result),
    setTimer: (fn, ms) => setTimeout(fn, ms),
    clearTimer: (h) => clearTimeout(h as ReturnType<typeof setTimeout>),
  });
  context.subscriptions.push({ dispose: () => scheduler.dispose() });

  const active = (): boolean => settings.enabled && vscode.workspace.isTrusted;
  const trigger = (): void => {
    if (!active()) return;
    const p = currentHintPath();
    if (p !== undefined) scheduler.request(p);
  };

  context.subscriptions.push(
    vscode.window.onDidChangeActiveTextEditor(trigger),
    vscode.workspace.onDidChangeWorkspaceFolders(trigger),
    vscode.window.onDidChangeWindowState((state) => {
      if (state.focused) {
        trigger();
      } else {
        // Another window or a terminal may change the active project while we
        // are in the background, so resend on the next focus.
        scheduler.cancel();
        scheduler.reset();
      }
    }),
    vscode.workspace.onDidGrantWorkspaceTrust(trigger),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (!e.affectsConfiguration(SECTION)) return;
      const before = settings;
      settings = readSettings();
      scheduler.setDebounceMs(settings.debounceMs);
      if (!settings.enabled) {
        scheduler.cancel();
        log("disabled by kotoscope.enabled");
      } else if (!before.enabled || before.executablePath !== settings.executablePath) {
        scheduler.reset();
        trigger();
      }
    }),
    vscode.commands.registerCommand("kotoscope.sendHintNow", async () => {
      if (!vscode.workspace.isTrusted) {
        void vscode.window.showInformationMessage("KotoScope: context hints are disabled in untrusted workspaces.");
        return;
      }
      if (!settings.enabled) {
        void vscode.window.showInformationMessage("KotoScope: context hints are disabled (kotoscope.enabled).");
        return;
      }
      const p = currentHintPath();
      if (p === undefined) {
        log("no local folder or file to report");
        return;
      }
      await scheduler.sendNow(p);
    }),
    vscode.commands.registerCommand("kotoscope.showLog", () => output.show(true)),
  );

  if (!vscode.workspace.isTrusted) {
    log("workspace is not trusted; context hints are paused until trust is granted");
  }
  if (vscode.window.state.focused) trigger();
}

export function deactivate(): void {
  // Disposables registered in activate() clean up the scheduler.
}
