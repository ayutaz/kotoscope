import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";
import { runHint } from "../core/runner";

// A stand-in executable that records its argv so we can verify how the
// extension invokes the CLI. It is a test double for the process boundary,
// not a replacement for the real kotoscope CLI. These tests need a POSIX
// system (shebang scripts); run them on macOS or Linux.
let dir: string;
let fakeBin: string;
let argLog: string;

function writeFake(name: string, body: string): string {
  const p = path.join(dir, name);
  fs.writeFileSync(p, `#!${process.execPath}\n${body}\n`, { mode: 0o755 });
  return p;
}

before(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), "kotoscope-vscode-test-"));
  argLog = path.join(dir, "args.json");
  fakeBin = writeFake(
    "fake-kotoscope",
    `require("fs").writeFileSync(${JSON.stringify(argLog)}, JSON.stringify(process.argv.slice(2)));
process.stdout.write('{"project":"acme","changed":true}\\n');`,
  );
});

after(() => {
  fs.rmSync(dir, { recursive: true, force: true });
});

test("runs the executable without a shell and returns the parsed result", async () => {
  const target = "/work/$(touch pwned) ; x";
  const result = await runHint(fakeBin, target, { timeoutMs: 5000 });
  assert.deepEqual(result, { ok: true, project: "acme", changed: true });
  assert.deepEqual(JSON.parse(fs.readFileSync(argLog, "utf8")), [
    "context",
    "hint",
    "--path",
    target,
    "--app",
    "vscode",
    "--json",
  ]);
  assert.equal(fs.existsSync(path.join(dir, "pwned")), false);
  assert.equal(fs.existsSync("pwned"), false);
});

test("reports a missing executable as not-found", async () => {
  const result = await runHint(path.join(dir, "does-not-exist"), "/work", { timeoutMs: 5000 });
  assert.equal(result.ok, false);
  assert.equal(result.ok === false && result.kind, "not-found");
});

test("reports exit code 2 as invalid-arguments with stderr", async () => {
  const bin = writeFake("exit2", `process.stderr.write("bad --path\\n"); process.exit(2);`);
  const result = await runHint(bin, "/work", { timeoutMs: 5000 });
  assert.equal(result.ok, false);
  if (result.ok) return;
  assert.equal(result.kind, "invalid-arguments");
  assert.match(result.message, /bad --path/);
});

test("reports other non-zero exits as failed", async () => {
  const bin = writeFake("exit1", `process.stderr.write("state file locked\\n"); process.exit(1);`);
  const result = await runHint(bin, "/work", { timeoutMs: 5000 });
  assert.equal(result.ok, false);
  if (result.ok) return;
  assert.equal(result.kind, "failed");
  assert.match(result.message, /state file locked/);
  assert.match(result.message, /1/);
});

test("kills a hung process after the timeout", async () => {
  const bin = writeFake("hang", `setTimeout(() => {}, 60000);`);
  const started = Date.now();
  const result = await runHint(bin, "/work", { timeoutMs: 200 });
  assert.ok(Date.now() - started < 5000);
  assert.equal(result.ok, false);
  assert.equal(result.ok === false && result.kind, "timeout");
});

test("reports unparseable output as bad-output", async () => {
  const bin = writeFake("garbage", `process.stdout.write("hello");`);
  const result = await runHint(bin, "/work", { timeoutMs: 5000 });
  assert.equal(result.ok, false);
  assert.equal(result.ok === false && result.kind, "bad-output");
});
