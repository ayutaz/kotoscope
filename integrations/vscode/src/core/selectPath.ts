/**
 * Decide which local directory to report to KotoScope.
 *
 * Pure logic: no `vscode` import, so it can be unit-tested with Node alone.
 */

/** The subset of `vscode.Uri` we need. */
export interface UriLike {
  readonly scheme: string;
  readonly fsPath: string;
}

export interface SelectionInput {
  /** URI of the document in the active text editor, if any. */
  readonly activeFile: UriLike | undefined;
  /** Workspace folders in VS Code's order. */
  readonly folders: readonly UriLike[];
}

/** The subset of `node:path` we need (lets tests pass `path.win32`). */
export interface PathApi {
  readonly sep: string;
  normalize(p: string): string;
  dirname(p: string): string;
  parse(p: string): { root: string };
}

function stripTrailingSep(p: string, api: PathApi): string {
  const root = api.parse(p).root;
  let out = p;
  while (out.length > root.length && (out.endsWith("/") || out.endsWith(api.sep))) {
    out = out.slice(0, -1);
  }
  return out;
}

function canonical(p: string, api: PathApi): string {
  const n = stripTrailingSep(api.normalize(p), api);
  // Windows file systems are case-insensitive; compare accordingly.
  return api.sep === "\\" ? n.toLowerCase() : n;
}

function contains(folder: string, file: string, api: PathApi): boolean {
  if (file === folder) return true;
  const prefix = folder.endsWith(api.sep) ? folder : folder + api.sep;
  return file.startsWith(prefix);
}

/**
 * Pick the directory to send with `kotoscope context hint --path`.
 *
 * 1. The deepest local workspace folder containing the active file.
 * 2. Otherwise the first local workspace folder.
 * 3. Otherwise (no folder open) the directory of the active local file.
 * 4. Otherwise `undefined` (nothing local to report; remote/virtual
 *    workspaces are ignored because the path would not exist on this machine).
 */
export function selectHintPath(input: SelectionInput, api: PathApi): string | undefined {
  const folders = input.folders
    .filter((f) => f.scheme === "file" && f.fsPath.length > 0)
    .map((f) => stripTrailingSep(api.normalize(f.fsPath), api));
  const active =
    input.activeFile && input.activeFile.scheme === "file" && input.activeFile.fsPath.length > 0
      ? api.normalize(input.activeFile.fsPath)
      : undefined;

  if (active !== undefined) {
    const activeKey = canonical(active, api);
    let best: string | undefined;
    let bestLen = -1;
    for (const folder of folders) {
      const key = canonical(folder, api);
      if (contains(key, activeKey, api) && key.length > bestLen) {
        best = folder;
        bestLen = key.length;
      }
    }
    if (best !== undefined) return best;
  }

  if (folders.length > 0) return folders[0];
  if (active !== undefined) return api.dirname(active);
  return undefined;
}
