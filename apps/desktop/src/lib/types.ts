// Shapes returned by the Tauri commands (src-tauri). Field names are snake_case, as in the
// `kotoscope --json` output; the Rust layer only converts dictionary layers to strings.

/** Rejection value of every Tauri command. */
export interface AppError {
  kind: string;
  message: string;
  exit_code: number | null;
}

export interface CliInfo {
  path: string;
  source: "sidecar" | "path";
}

export interface InitResult {
  data_dir: string;
  created: boolean;
  dry_run: boolean;
  config: string;
  database: string;
}

export type CheckStatus = "ok" | "warn" | "fail";

export interface DoctorCheck {
  name: string;
  status: CheckStatus;
  detail: string;
}

export interface DoctorReport {
  checks: DoctorCheck[];
  failed: number;
}

export interface ContextStatus {
  project: string | null;
  source: string | null;
  app: string | null;
  agent: string | null;
  role: string | null;
  /** Highest priority first, e.g. `["temporary", "user", "project:demo", "global"]`. */
  layers: string[];
}

export interface Project {
  id: string;
  name: string;
  root: string;
  role: string | null;
  entries: number;
  active: boolean;
}

export interface TopTerm {
  surface: string;
  readings: string[];
  kind: string;
  score: number;
}

export interface Timings {
  scan_ms: number;
  extract_ms: number;
  reading_ms: number;
  store_ms: number;
}

export interface ScanResult {
  project: string;
  root: string;
  dry_run: boolean;
  regenerated: boolean;
  files_indexed: number;
  files_skipped: number;
  documents: number;
  terms: number;
  entries: number;
  unreadable: number;
  added: number;
  updated: number;
  removed: number;
  unchanged: number;
  preserved_user_edits: number;
  layer_version: number | null;
  timings: Timings | null;
  total_ms: number;
  top: TopTerm[];
}

export interface ActiveChange {
  project: string | null;
  changed: boolean;
}

export interface RemoveResult {
  project: string;
  root: string;
  dry_run: boolean;
}

export interface LayerSummary {
  /** `"project:demo"`, `"user"`, `"role:engineer"`, ... */
  layer: string;
  entries: number;
  enabled_entries: number;
  version: number;
  updated_at: number | null;
}

export interface Entry {
  surface: string;
  readings: string[];
  kind: string;
  layer: string;
  weight: number;
  enabled: boolean;
}

export interface ToggleResult {
  surface: string;
  reading: string;
  layer: string;
  enabled: boolean;
  dry_run: boolean;
}

export interface CorrectResult {
  surface: string;
  old: string;
  new: string;
  layer: string;
  dry_run: boolean;
}

export interface ExportResult {
  format: string;
  written: number;
  skipped: number;
  output: string | null;
  dry_run: boolean;
}

export interface ValidationWarning {
  line: number | null;
  code: string;
  message: string;
}

export interface Validation {
  format: string;
  entries: number;
  valid: boolean;
  warnings: ValidationWarning[];
}

export interface ExportOutcome {
  export: ExportResult;
  validation: Validation;
}

export interface LearningReset {
  project: string | null;
  removed: number;
  dry_run: boolean;
}

export interface PurgeResult {
  dry_run: boolean;
  removed: string[];
}
