/**
 * Arguments and output format of `kotoscope context hint`.
 *
 * Contract:
 *   kotoscope context hint --path <absolute path> [--app <app-id>] [--json]
 *   --json prints {"project": "<id>" | null, "changed": true | false}
 */
import * as path from "node:path";

export const APP_ID = "vscode";

export interface HintOutput {
  readonly project: string | null;
  readonly changed: boolean;
}

function isAbsoluteAnywhere(p: string): boolean {
  return path.posix.isAbsolute(p) || path.win32.isAbsolute(p);
}

/** Build argv for execFile (no shell is involved, so no quoting is needed). */
export function buildHintArgs(hintPath: string): string[] {
  if (!isAbsoluteAnywhere(hintPath)) {
    throw new Error(`hint path must be absolute: ${JSON.stringify(hintPath)}`);
  }
  return ["context", "hint", "--path", hintPath, "--app", APP_ID, "--json"];
}

/** Parse and validate the CLI's `--json` output. Throws on anything unexpected. */
export function parseHintOutput(stdout: string): HintOutput {
  let value: unknown;
  try {
    value = JSON.parse(stdout);
  } catch (e) {
    throw new Error(`kotoscope printed invalid JSON: ${JSON.stringify(stdout.slice(0, 200))}`);
  }
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw new Error("kotoscope JSON output is not an object");
  }
  const obj = value as Record<string, unknown>;
  const project = obj["project"];
  if (!(project === null || typeof project === "string")) {
    throw new Error("kotoscope JSON output: \"project\" must be a string or null");
  }
  const changed = obj["changed"];
  if (typeof changed !== "boolean") {
    throw new Error("kotoscope JSON output: \"changed\" must be a boolean");
  }
  return { project, changed };
}
