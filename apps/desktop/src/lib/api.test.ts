// @vitest-environment happy-dom
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import * as api from "./api";

interface Call {
  cmd: string;
  args: Record<string, unknown>;
}

function record(reply: (cmd: string) => unknown = () => null): Call[] {
  const calls: Call[] = [];
  mockIPC((cmd, args) => {
    calls.push({ cmd, args: (args ?? {}) as Record<string, unknown> });
    return reply(cmd);
  });
  return calls;
}

afterEach(() => clearMocks());

describe("api", () => {
  it("calls each command by its Rust name with camelCase arguments", async () => {
    const calls = record();
    await api.cliInfo();
    await api.initData();
    await api.doctor();
    await api.contextStatus();
    await api.listProjects();
    await api.scanProject({ path: "/w/p", id: null, dryRun: true, activate: false });
    await api.activateProject("demo");
    await api.deactivateProject();
    await api.removeProject("demo", true);
    await api.listLayers();
    await api.listEntries("project:demo", 50);
    await api.searchEntries("koto", null, 20);
    await api.setEntryEnabled({ surface: "KotoScope", reading: "ことすこーぷ", layer: "project:demo", enabled: false });
    await api.addEntry({ surface: "琴鏡", reading: "ことかがみ", kind: "other", layer: null });
    await api.correctReading({ surface: "琴鏡", oldReading: "ことかがみ", newReading: "きんきょう", layer: "user" });
    await api.exportDictionary({ format: "mozc", output: "/w/out.txt", layers: [] });
    await api.validateDictionary("mozc", "/w/out.txt");
    await api.resetLearning(null);
    await api.purgePreview();
    await api.purgeData(true);

    expect(calls).toEqual([
      { cmd: "cli_info", args: {} },
      { cmd: "init_data", args: {} },
      { cmd: "doctor", args: {} },
      { cmd: "context_status", args: {} },
      { cmd: "list_projects", args: {} },
      { cmd: "scan_project", args: { path: "/w/p", id: null, dryRun: true, activate: false } },
      { cmd: "activate_project", args: { id: "demo" } },
      { cmd: "deactivate_project", args: {} },
      { cmd: "remove_project", args: { id: "demo", dryRun: true } },
      { cmd: "list_layers", args: {} },
      { cmd: "list_entries", args: { layer: "project:demo", limit: 50 } },
      { cmd: "search_entries", args: { query: "koto", layer: null, limit: 20 } },
      {
        cmd: "set_entry_enabled",
        args: { surface: "KotoScope", reading: "ことすこーぷ", layer: "project:demo", enabled: false },
      },
      { cmd: "add_entry", args: { surface: "琴鏡", reading: "ことかがみ", kind: "other", layer: null } },
      {
        cmd: "correct_reading",
        args: { surface: "琴鏡", oldReading: "ことかがみ", newReading: "きんきょう", layer: "user" },
      },
      { cmd: "export_dictionary", args: { format: "mozc", output: "/w/out.txt", layers: [] } },
      { cmd: "validate_dictionary", args: { format: "mozc", file: "/w/out.txt" } },
      { cmd: "reset_learning", args: { project: null } },
      { cmd: "purge_preview", args: {} },
      { cmd: "purge_data", args: { confirm: true } },
    ]);
  });

  it("returns the command's value", async () => {
    record(() => ({ path: "/usr/local/bin/kotoscope", source: "path" }));
    await expect(api.cliInfo()).resolves.toEqual({ path: "/usr/local/bin/kotoscope", source: "path" });
  });

  it("rejects with a normalized AppError", async () => {
    mockIPC(() => {
      throw { kind: "not_found", message: "project nope is not registered", exit_code: 3 };
    });
    await expect(api.activateProject("nope")).rejects.toEqual({
      kind: "not_found",
      message: "project nope is not registered",
      exit_code: 3,
    });
  });

  it("normalizes a plain string rejection", async () => {
    mockIPC(() => {
      throw "command not allowed";
    });
    await expect(api.doctor()).rejects.toEqual({
      kind: "unexpected_output",
      message: "command not allowed",
      exit_code: null,
    });
  });
});
