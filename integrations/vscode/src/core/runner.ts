/**
 * Run `kotoscope context hint` as a child process without a shell.
 */
import { execFile } from "node:child_process";
import { buildHintArgs, parseHintOutput } from "./hintCommand";

export type HintFailureKind =
  | "not-found"
  | "invalid-arguments"
  | "failed"
  | "timeout"
  | "bad-output";

export type HintResult =
  | { readonly ok: true; readonly project: string | null; readonly changed: boolean }
  | { readonly ok: false; readonly kind: HintFailureKind; readonly message: string };

export interface RunOptions {
  readonly timeoutMs: number;
}

const MAX_OUTPUT_BYTES = 64 * 1024;

interface ExecError extends Error {
  code?: string | number | null;
  killed?: boolean;
  signal?: NodeJS.Signals | null;
}

export function runHint(executable: string, hintPath: string, opts: RunOptions): Promise<HintResult> {
  let args: string[];
  try {
    args = buildHintArgs(hintPath);
  } catch (e) {
    return Promise.resolve({ ok: false, kind: "invalid-arguments", message: (e as Error).message });
  }
  return new Promise<HintResult>((resolve) => {
    execFile(
      executable,
      args,
      {
        shell: false,
        windowsHide: true,
        timeout: opts.timeoutMs,
        killSignal: "SIGKILL",
        maxBuffer: MAX_OUTPUT_BYTES,
        encoding: "utf8",
      },
      (error: ExecError | null, stdout: string, stderr: string) => {
        if (error) {
          const detail = stderr.trim();
          if (error.code === "ENOENT" || error.code === "EACCES") {
            resolve({
              ok: false,
              kind: "not-found",
              message: `cannot run ${JSON.stringify(executable)}: ${error.code}`,
            });
          } else if (error.killed && error.signal) {
            resolve({
              ok: false,
              kind: "timeout",
              message: `kotoscope did not finish within ${opts.timeoutMs} ms`,
            });
          } else if (error.code === 2) {
            resolve({
              ok: false,
              kind: "invalid-arguments",
              message: `kotoscope rejected the arguments (exit 2)${detail ? `: ${detail}` : ""}`,
            });
          } else {
            resolve({
              ok: false,
              kind: "failed",
              message: `kotoscope failed (exit ${String(error.code ?? error.signal)})${detail ? `: ${detail}` : ""}`,
            });
          }
          return;
        }
        try {
          const out = parseHintOutput(stdout);
          resolve({ ok: true, project: out.project, changed: out.changed });
        } catch (e) {
          resolve({ ok: false, kind: "bad-output", message: (e as Error).message });
        }
      },
    );
  });
}
