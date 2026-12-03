// The only place that talks to the Rust side. Every command is typed; the frontend cannot
// pass arbitrary CLI arguments. Argument names are camelCase (Tauri maps them to snake_case).

import { invoke } from "@tauri-apps/api/core";
import { toAppError } from "./errors";
import type {
  ActiveChange,
  CliInfo,
  ContextStatus,
  CorrectResult,
  DoctorReport,
  Entry,
  ExportOutcome,
  InitResult,
  LayerSummary,
  LearningReset,
  Project,
  PurgeResult,
  RemoveResult,
  ScanResult,
  ToggleResult,
  Validation,
} from "./types";

async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toAppError(e);
  }
}

export const cliInfo = () => call<CliInfo>("cli_info");
export const initData = () => call<InitResult>("init_data");
export const doctor = () => call<DoctorReport>("doctor");
export const contextStatus = () => call<ContextStatus>("context_status");
export const listProjects = () => call<Project[]>("list_projects");

export interface ScanParams {
  path: string;
  id: string | null;
  dryRun: boolean;
  activate: boolean;
}
export const scanProject = (p: ScanParams) => call<ScanResult>("scan_project", { ...p });
export const activateProject = (id: string) => call<ActiveChange>("activate_project", { id });
export const deactivateProject = () => call<ActiveChange>("deactivate_project");
export const removeProject = (id: string, dryRun: boolean) => call<RemoveResult>("remove_project", { id, dryRun });

export const listLayers = () => call<LayerSummary[]>("list_layers");
export const listEntries = (layer: string, limit: number) => call<Entry[]>("list_entries", { layer, limit });
export const searchEntries = (query: string, layer: string | null, limit: number) =>
  call<Entry[]>("search_entries", { query, layer, limit });

export interface ToggleParams {
  surface: string;
  reading: string;
  layer: string;
  enabled: boolean;
}
export const setEntryEnabled = (p: ToggleParams) => call<ToggleResult>("set_entry_enabled", { ...p });

export interface AddParams {
  surface: string;
  reading: string;
  kind: string;
  layer: string | null;
}
export const addEntry = (p: AddParams) => call<Entry>("add_entry", { ...p });

export interface CorrectParams {
  surface: string;
  oldReading: string;
  newReading: string;
  layer: string;
}
export const correctReading = (p: CorrectParams) => call<CorrectResult>("correct_reading", { ...p });

export interface ExportParams {
  format: string;
  output: string;
  /** Empty: the active context's layers. */
  layers: string[];
}
export const exportDictionary = (p: ExportParams) => call<ExportOutcome>("export_dictionary", { ...p });
export const validateDictionary = (format: string, file: string) =>
  call<Validation>("validate_dictionary", { format, file });

export const resetLearning = (project: string | null) => call<LearningReset>("reset_learning", { project });
export const purgePreview = () => call<PurgeResult>("purge_preview");
export const purgeData = (confirm: boolean) => call<PurgeResult>("purge_data", { confirm });
