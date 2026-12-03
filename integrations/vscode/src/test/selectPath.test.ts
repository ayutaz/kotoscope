import { test } from "node:test";
import assert from "node:assert/strict";
import * as path from "node:path";
import { selectHintPath, type UriLike } from "../core/selectPath";

const file = (fsPath: string): UriLike => ({ scheme: "file", fsPath });

test("uses the workspace folder that contains the active file", () => {
  const result = selectHintPath(
    {
      activeFile: file("/work/b/src/main.rs"),
      folders: [file("/work/a"), file("/work/b")],
    },
    path.posix,
  );
  assert.equal(result, "/work/b");
});

test("prefers the deepest folder when workspace folders are nested", () => {
  const result = selectHintPath(
    {
      activeFile: file("/work/mono/packages/app/index.ts"),
      folders: [file("/work/mono"), file("/work/mono/packages/app")],
    },
    path.posix,
  );
  assert.equal(result, "/work/mono/packages/app");
});

test("does not treat a sibling with a common name prefix as containing", () => {
  const result = selectHintPath(
    {
      activeFile: file("/work/app-old/x.ts"),
      folders: [file("/work/app"), file("/work/zzz")],
    },
    path.posix,
  );
  // /work/app is NOT a parent of /work/app-old, so fall back to the first folder.
  assert.equal(result, "/work/app");
  const other = selectHintPath(
    {
      activeFile: file("/work/app-old/x.ts"),
      folders: [file("/work/zzz"), file("/work/app")],
    },
    path.posix,
  );
  assert.equal(other, "/work/zzz");
});

test("falls back to the first folder when there is no active editor", () => {
  const result = selectHintPath(
    { activeFile: undefined, folders: [file("/work/a"), file("/work/b")] },
    path.posix,
  );
  assert.equal(result, "/work/a");
});

test("ignores non-file editors such as untitled or output panels", () => {
  const result = selectHintPath(
    {
      activeFile: { scheme: "untitled", fsPath: "Untitled-1" },
      folders: [file("/work/a")],
    },
    path.posix,
  );
  assert.equal(result, "/work/a");
});

test("uses the file's directory when no folder is open", () => {
  const result = selectHintPath(
    { activeFile: file("/notes/memo.md"), folders: [] },
    path.posix,
  );
  assert.equal(result, "/notes");
});

test("returns undefined when there is nothing local to report", () => {
  assert.equal(selectHintPath({ activeFile: undefined, folders: [] }, path.posix), undefined);
  assert.equal(
    selectHintPath(
      {
        activeFile: { scheme: "vscode-remote", fsPath: "/remote/x.ts" },
        folders: [{ scheme: "vscode-remote", fsPath: "/remote" }],
      },
      path.posix,
    ),
    undefined,
  );
});

test("skips remote folders but keeps local ones", () => {
  const result = selectHintPath(
    {
      activeFile: undefined,
      folders: [{ scheme: "vscode-remote", fsPath: "/remote" }, file("/work/local")],
    },
    path.posix,
  );
  assert.equal(result, "/work/local");
});

test("matches Windows paths case-insensitively and returns the folder as configured", () => {
  const result = selectHintPath(
    {
      activeFile: file("c:\\Users\\me\\Proj\\src\\a.ts"),
      folders: [file("C:\\Users\\me\\proj"), file("C:\\Other")],
    },
    path.win32,
  );
  assert.equal(result, "C:\\Users\\me\\proj");
});

test("handles a folder at the filesystem root", () => {
  const result = selectHintPath(
    { activeFile: file("/etc/hosts"), folders: [file("/srv"), file("/")] },
    path.posix,
  );
  assert.equal(result, "/");
});

test("normalizes trailing separators in folder paths", () => {
  const result = selectHintPath(
    { activeFile: file("/work/b/x.ts"), folders: [file("/work/b/")] },
    path.posix,
  );
  assert.equal(result, "/work/b");
});
