import { test } from "node:test";
import assert from "node:assert/strict";
import { HintScheduler } from "../core/scheduler";
import type { HintResult } from "../core/runner";

/** Manually advanced clock so debounce behaviour is deterministic. */
class FakeClock {
  now = 0;
  private nextId = 1;
  private timers = new Map<number, { at: number; fn: () => void }>();
  setTimer = (fn: () => void, ms: number): number => {
    const id = this.nextId++;
    this.timers.set(id, { at: this.now + ms, fn });
    return id;
  };
  clearTimer = (id: unknown): void => {
    this.timers.delete(id as number);
  };
  advance(ms: number): void {
    const target = this.now + ms;
    for (;;) {
      const due = [...this.timers.entries()]
        .filter(([, t]) => t.at <= target)
        .sort((a, b) => a[1].at - b[1].at)[0];
      if (!due) break;
      this.timers.delete(due[0]);
      this.now = due[1].at;
      due[1].fn();
    }
    this.now = target;
  }
  get pending(): number {
    return this.timers.size;
  }
}

interface Deferred {
  path: string;
  resolve: (r: HintResult) => void;
}

function setup(debounceMs = 500, autoResolve: HintResult | null = { ok: true, project: "p", changed: true }) {
  const clock = new FakeClock();
  const calls: string[] = [];
  const deferred: Deferred[] = [];
  const results: Array<{ path: string; result: HintResult }> = [];
  const scheduler = new HintScheduler({
    debounceMs,
    setTimer: clock.setTimer,
    clearTimer: clock.clearTimer,
    send: (path) => {
      calls.push(path);
      if (autoResolve) return Promise.resolve(autoResolve);
      return new Promise<HintResult>((resolve) => deferred.push({ path, resolve }));
    },
    onResult: (path, result) => results.push({ path, result }),
  });
  return { clock, calls, deferred, results, scheduler };
}

test("waits for the debounce delay before sending", async () => {
  const { clock, calls, scheduler } = setup(500);
  scheduler.request("/a");
  clock.advance(499);
  assert.deepEqual(calls, []);
  clock.advance(1);
  await scheduler.idle();
  assert.deepEqual(calls, ["/a"]);
});

test("coalesces bursts and sends only the last path", async () => {
  const { clock, calls, scheduler } = setup(500);
  scheduler.request("/a");
  clock.advance(300);
  scheduler.request("/b");
  clock.advance(300);
  scheduler.request("/c");
  clock.advance(500);
  await scheduler.idle();
  assert.deepEqual(calls, ["/c"]);
});

test("does not resend the same path consecutively", async () => {
  const { clock, calls, scheduler } = setup(100);
  scheduler.request("/a");
  clock.advance(100);
  await scheduler.idle();
  scheduler.request("/a");
  clock.advance(100);
  await scheduler.idle();
  scheduler.request("/b");
  clock.advance(100);
  await scheduler.idle();
  scheduler.request("/a");
  clock.advance(100);
  await scheduler.idle();
  assert.deepEqual(calls, ["/a", "/b", "/a"]);
});

test("reset() forgets the last path so it is sent again (e.g. after window blur)", async () => {
  const { clock, calls, scheduler } = setup(100);
  scheduler.request("/a");
  clock.advance(100);
  await scheduler.idle();
  scheduler.reset();
  scheduler.request("/a");
  clock.advance(100);
  await scheduler.idle();
  assert.deepEqual(calls, ["/a", "/a"]);
});

test("retries the same path after a failed send", async () => {
  const { clock, calls, scheduler } = setup(100, { ok: false, kind: "not-found", message: "x" });
  scheduler.request("/a");
  clock.advance(100);
  await scheduler.idle();
  scheduler.request("/a");
  clock.advance(100);
  await scheduler.idle();
  assert.deepEqual(calls, ["/a", "/a"]);
});

test("sendNow() bypasses debounce and dedupe", async () => {
  const { clock, calls, scheduler } = setup(500);
  scheduler.request("/a");
  clock.advance(500);
  await scheduler.idle();
  await scheduler.sendNow("/a");
  assert.deepEqual(calls, ["/a", "/a"]);
});

test("sendNow() cancels a pending debounced request", async () => {
  const { clock, calls, scheduler } = setup(500);
  scheduler.request("/a");
  await scheduler.sendNow("/b");
  clock.advance(1000);
  await scheduler.idle();
  assert.deepEqual(calls, ["/b"]);
});

test("never runs two sends at once; the latest queued path runs afterwards", async () => {
  const { clock, calls, deferred, scheduler } = setup(10, null);
  scheduler.request("/a");
  clock.advance(10);
  assert.deepEqual(calls, ["/a"]);
  scheduler.request("/b");
  clock.advance(10);
  scheduler.request("/c");
  clock.advance(10);
  assert.deepEqual(calls, ["/a"], "no second process while the first is running");
  deferred[0]!.resolve({ ok: true, project: null, changed: true });
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(calls, ["/a", "/c"]);
  deferred[1]!.resolve({ ok: true, project: null, changed: false });
  await scheduler.idle();
  assert.deepEqual(calls, ["/a", "/c"]);
});

test("reports every result to onResult", async () => {
  const { clock, results, scheduler } = setup(10);
  scheduler.request("/a");
  clock.advance(10);
  await scheduler.idle();
  assert.deepEqual(results, [{ path: "/a", result: { ok: true, project: "p", changed: true } }]);
});

test("a rejected send is reported as a failure, not swallowed", async () => {
  const clock = new FakeClock();
  const results: Array<{ path: string; result: HintResult }> = [];
  const scheduler = new HintScheduler({
    debounceMs: 10,
    setTimer: clock.setTimer,
    clearTimer: clock.clearTimer,
    send: () => Promise.reject(new Error("boom")),
    onResult: (path, result) => results.push({ path, result }),
  });
  scheduler.request("/a");
  clock.advance(10);
  await scheduler.idle();
  assert.equal(results.length, 1);
  const r = results[0]!.result;
  assert.equal(r.ok, false);
  assert.equal(r.ok === false && r.kind, "failed");
  assert.match(r.ok === false ? r.message : "", /boom/);
});

test("setDebounceMs() applies to subsequent requests", async () => {
  const { clock, calls, scheduler } = setup(500);
  scheduler.setDebounceMs(50);
  scheduler.request("/a");
  clock.advance(50);
  await scheduler.idle();
  assert.deepEqual(calls, ["/a"]);
});

test("dispose() cancels pending work and ignores later requests", async () => {
  const { clock, calls, scheduler } = setup(100);
  scheduler.request("/a");
  scheduler.dispose();
  assert.equal(clock.pending, 0);
  scheduler.request("/b");
  clock.advance(1000);
  await scheduler.idle();
  assert.deepEqual(calls, []);
});

test("cancel() drops a pending request without disposing", async () => {
  const { clock, calls, scheduler } = setup(100);
  scheduler.request("/a");
  scheduler.cancel();
  clock.advance(1000);
  scheduler.request("/b");
  clock.advance(100);
  await scheduler.idle();
  assert.deepEqual(calls, ["/b"]);
});
