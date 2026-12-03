import { test } from "node:test";
import assert from "node:assert/strict";
import { buildHintArgs, parseHintOutput } from "../core/hintCommand";

test("builds the documented CLI arguments", () => {
  assert.deepEqual(buildHintArgs("/work/my project"), [
    "context",
    "hint",
    "--path",
    "/work/my project",
    "--app",
    "vscode",
    "--json",
  ]);
});

test("keeps shell metacharacters as a single literal argument", () => {
  const p = "/work/$(rm -rf ~); echo `x` 'q' \"d\"";
  const args = buildHintArgs(p);
  assert.equal(args[3], p);
  assert.equal(args.length, 7);
});

test("rejects relative paths instead of sending them", () => {
  assert.throws(() => buildHintArgs("relative/dir"), /absolute/);
  assert.throws(() => buildHintArgs(""), /absolute/);
});

test("accepts Windows absolute paths", () => {
  assert.equal(buildHintArgs("C:\\work\\proj")[3], "C:\\work\\proj");
});

test("parses a project result", () => {
  assert.deepEqual(parseHintOutput('{"project":"acme-crm","changed":true}\n'), {
    project: "acme-crm",
    changed: true,
  });
});

test("parses a null project (no registered project matched)", () => {
  assert.deepEqual(parseHintOutput('{"project": null, "changed": false}'), {
    project: null,
    changed: false,
  });
});

test("reports malformed output as an error", () => {
  assert.throws(() => parseHintOutput(""), /JSON/);
  assert.throws(() => parseHintOutput("not json"), /JSON/);
  assert.throws(() => parseHintOutput('{"project":1,"changed":true}'), /project/);
  assert.throws(() => parseHintOutput('{"project":"a"}'), /changed/);
  assert.throws(() => parseHintOutput("[]"), /object/);
});
