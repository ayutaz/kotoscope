import { test } from "node:test";
import assert from "node:assert/strict";
import { FailureNotifier } from "../core/failureNotifier";

test("logs every failure but pops up only the first one", () => {
  const logs: string[] = [];
  const popups: string[] = [];
  const n = new FailureNotifier({ log: (m) => logs.push(m), popup: (m) => popups.push(m) });
  n.report("/a", { ok: false, kind: "not-found", message: "spawn kotoscope ENOENT" });
  n.report("/b", { ok: false, kind: "failed", message: "exit 1" });
  assert.equal(logs.length, 2);
  assert.match(logs[0]!, /\/a/);
  assert.match(logs[0]!, /ENOENT/);
  assert.match(logs[1]!, /exit 1/);
  assert.equal(popups.length, 1);
  assert.match(popups[0]!, /kotoscope/);
});

test("logs successes without popping up", () => {
  const logs: string[] = [];
  const popups: string[] = [];
  const n = new FailureNotifier({ log: (m) => logs.push(m), popup: (m) => popups.push(m) });
  n.report("/a", { ok: true, project: "acme", changed: true });
  n.report("/b", { ok: true, project: null, changed: false });
  assert.equal(popups.length, 0);
  assert.match(logs[0]!, /acme/);
  assert.match(logs[1]!, /\(none\)/);
});

test("the not-found popup mentions the executablePath setting", () => {
  const popups: string[] = [];
  const n = new FailureNotifier({ log: () => {}, popup: (m) => popups.push(m) });
  n.report("/a", { ok: false, kind: "not-found", message: "ENOENT" });
  assert.match(popups[0]!, /kotoscope\.executablePath/);
});
