/**
 * Log every hint result; show a user-facing popup only for the first failure
 * in a session so a missing CLI never nags the user repeatedly.
 */
import type { HintResult } from "./runner";

export interface NotifierSinks {
  log(message: string): void;
  popup(message: string): void;
}

export class FailureNotifier {
  private poppedUp = false;

  constructor(private readonly sinks: NotifierSinks) {}

  report(path: string, result: HintResult): void {
    if (result.ok) {
      const project = result.project ?? "(none)";
      this.sinks.log(`hint ${path} -> project ${project}${result.changed ? " (changed)" : ""}`);
      return;
    }
    this.sinks.log(`hint ${path} failed [${result.kind}]: ${result.message}`);
    if (this.poppedUp) return;
    this.poppedUp = true;
    this.sinks.popup(
      result.kind === "not-found"
        ? "KotoScope: the kotoscope executable was not found. Install the CLI or set kotoscope.executablePath. Details are in the KotoScope output channel."
        : "KotoScope: sending the project context to kotoscope failed. Details are in the KotoScope output channel.",
    );
  }
}
