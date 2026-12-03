/**
 * Debounce, de-duplicate and serialize context hints.
 *
 * - `request(path)` waits `debounceMs`; bursts collapse to the last path.
 * - A path equal to the last *successfully* sent one is not resent.
 * - At most one CLI process runs at a time; while one runs, only the newest
 *   requested path is kept and sent afterwards.
 */
import type { HintResult } from "./runner";

export interface SchedulerDeps {
  debounceMs: number;
  send(path: string): Promise<HintResult>;
  onResult(path: string, result: HintResult): void;
  setTimer(fn: () => void, ms: number): unknown;
  clearTimer(handle: unknown): void;
}

export class HintScheduler {
  private debounceMs: number;
  private timer: unknown = undefined;
  private pendingPath: string | undefined;
  private queued: { path: string; force: boolean } | undefined;
  private lastSent: string | undefined;
  private running: Promise<void> | undefined;
  private disposed = false;

  constructor(private readonly deps: SchedulerDeps) {
    this.debounceMs = deps.debounceMs;
  }

  setDebounceMs(ms: number): void {
    this.debounceMs = Math.max(0, ms);
  }

  /** Debounced request; `undefined`-free by design (callers skip when nothing to send). */
  request(path: string): void {
    if (this.disposed) return;
    this.pendingPath = path;
    this.clearPendingTimer();
    this.timer = this.deps.setTimer(() => {
      this.timer = undefined;
      const p = this.pendingPath;
      this.pendingPath = undefined;
      if (p !== undefined) this.enqueue(p, false);
    }, this.debounceMs);
  }

  /** Send immediately, ignoring debounce and de-duplication. */
  sendNow(path: string): Promise<void> {
    if (this.disposed) return Promise.resolve();
    this.cancel();
    this.enqueue(path, true);
    return this.idle();
  }

  /** Forget the last sent path so the next request is sent even if unchanged. */
  reset(): void {
    this.lastSent = undefined;
  }

  /** Drop a pending debounced request (keeps the scheduler usable). */
  cancel(): void {
    this.clearPendingTimer();
    this.pendingPath = undefined;
  }

  /** Resolves once no send is running or queued. */
  async idle(): Promise<void> {
    while (this.running) {
      await this.running;
    }
  }

  dispose(): void {
    this.disposed = true;
    this.cancel();
    this.queued = undefined;
  }

  private clearPendingTimer(): void {
    if (this.timer !== undefined) {
      this.deps.clearTimer(this.timer);
      this.timer = undefined;
    }
  }

  private enqueue(path: string, force: boolean): void {
    if (this.running) {
      this.queued = { path, force };
      return;
    }
    if (!force && path === this.lastSent) return;
    this.running = this.run(path).finally(() => {
      this.running = undefined;
      const next = this.queued;
      this.queued = undefined;
      if (next && !this.disposed) this.enqueue(next.path, next.force);
    });
  }

  private async run(path: string): Promise<void> {
    let result: HintResult;
    try {
      result = await this.deps.send(path);
    } catch (e) {
      result = { ok: false, kind: "failed", message: e instanceof Error ? e.message : String(e) };
    }
    this.lastSent = result.ok ? path : undefined;
    this.deps.onResult(path, result);
  }
}
