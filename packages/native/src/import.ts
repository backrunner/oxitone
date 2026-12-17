import { call } from "./call.js";

/** Descriptor for a DAW project format supported by `oxitone-importers`. */
export interface ImportFormatDescriptor {
  readonly formatId: string;
  readonly displayName: string;
  readonly extensions: readonly string[];
}

export type ImportOutputFormat = "ts" | "snapshot" | "both";

export type ImportPluginMode = "auto" | "portableOxp";

export type ImportArrangementSelector = { index: number } | { name: string };

/** Options accepted by the native Rust `oxitone-importers` bridge. */
export interface ImportProjectOptions {
  format?: string;
  inputPath: string;
  outputDir: string;
  outputFormat?: ImportOutputFormat;
  pluginMode?: ImportPluginMode;
  sampleSearchDirs?: readonly string[];
  vst3SearchDirs?: readonly string[];
  arrangement?: ImportArrangementSelector;
  keepEmptyMixer?: boolean;
  verify?: boolean;
  reportPath?: string;
  force?: boolean;
}

export interface ImportDiagnostic {
  readonly code: string;
  readonly severity: "info" | "warning";
  readonly message: string;
  readonly sourcePath?: string;
}

export interface ImportSummary {
  readonly channels: number;
  readonly samples: number;
  readonly mixerBuses: number;
  readonly patterns: number;
  readonly tracks: number;
  readonly patternClips: number;
  readonly sampleClips: number;
  readonly automationLanes: number;
  readonly automationClips: number;
  readonly markers: number;
  readonly warnings: number;
  readonly infos: number;
}

export interface ImportReport {
  readonly formatVersion: number;
  readonly sourceFormat: string;
  readonly sourceVersion?: string;
  readonly outputDir: string;
  readonly verified: boolean;
  readonly summary: ImportSummary;
  readonly warningCounts: Readonly<Record<string, number>>;
  readonly diagnostics: readonly ImportDiagnostic[];
}

export interface ImportProjectResult {
  readonly outputDir: string;
  readonly tsEntry?: string;
  readonly snapshotPath?: string;
  readonly reportPath: string;
  readonly report: ImportReport;
}

/** List all source DAW formats registered in the native Rust `oxitone-importers` crate. */
export function listImportFormats(): ImportFormatDescriptor[] {
  const raw = call((binding) => binding.listImportFormats());
  const parsed = JSON.parse(raw) as { formats: ImportFormatDescriptor[] };
  return parsed.formats;
}

/** Import a source DAW project (`.flp`, `.zip`, etc.) through the native Rust importer. */
export function importProject(options: ImportProjectOptions): ImportProjectResult {
  const raw = call((binding) => binding.importProject(JSON.stringify(options)));
  return JSON.parse(raw) as ImportProjectResult;
}
