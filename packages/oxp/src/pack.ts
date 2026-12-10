import { readFile } from "node:fs/promises";
import { basename } from "node:path";
import {
  oxpManifestSchema,
  type OxpAssetRef,
  type OxpManifest,
  type OxpPackageFormat,
  type OxpPluginSpec,
  type OxpPresetEntry,
  type OxpTargetArtifact,
  type OxpTargetId,
  type OxpUiSpec,
} from "@oxitone/protocol";
import { writeBundleOxp } from "./bundle.js";
import {
  SectionKind,
  defaultBinaryFilename,
  defaultBinaryFormat,
  isValidTargetId,
  oxpError,
  sha256Hex,
  validateEntryPath,
  type OxpPackageEntry,
} from "./format.js";
import { writeSolidOxp } from "./solid.js";
import { generatePluginDts } from "./typegen.js";

export interface PackTargetInput {
  target: OxpTargetId;
  filePath?: string;
  bytes?: Uint8Array;
  filename?: string;
  format?: "cdylib" | "wasm";
  symbol?: string;
}

export interface PackPresetInput {
  id: string;
  name: string;
  filePath?: string;
  data?: Record<string, unknown>;
}

export interface PackResourceInput {
  entry: string;
  filePath?: string;
  bytes?: Uint8Array;
}

export interface PackOxpOptions {
  outputPath: string;
  format?: OxpPackageFormat;
  compression?: "deflate" | "store";
  align4k?: boolean;
  plugin: OxpPluginSpec;
  targets: PackTargetInput[];
  ui?: {
    declarativePath?: string;
    declarative?: Record<string, unknown>;
  };
  types?: string | false;
  presets?: PackPresetInput[];
  resources?: PackResourceInput[];
  deterministic?: "bitwise" | "bounded" | "non-deterministic";
}

export interface PackOxpResult {
  outputPath: string;
  format: OxpPackageFormat;
  oxpSha256: string;
  manifest: OxpManifest;
  entryCount: number;
}

/** Dedicated TypeScript Packaging SDK for emitting single-plugin `.oxp` archives or bundles. */
export async function packOxp(options: PackOxpOptions): Promise<PackOxpResult> {
  if (options.targets.length === 0) {
    throw oxpError("packOxp requires at least one target binary");
  }
  const entries: OxpPackageEntry[] = [];
  const targets: Record<string, OxpTargetArtifact> = {};

  for (const t of options.targets) {
    if (!isValidTargetId(t.target)) {
      throw oxpError(`unsupported OXP target: ${String(t.target)}`);
    }
    if (targets[t.target]) {
      throw oxpError(`duplicate OXP target: ${t.target}`);
    }
    const bytes = t.bytes ?? (t.filePath ? await readFile(t.filePath) : undefined);
    if (!bytes) {
      throw oxpError(`target ${t.target} requires bytes or filePath`);
    }
    const filename =
      t.filename ?? (t.filePath ? basename(t.filePath) : defaultBinaryFilename(options.plugin.pluginId, t.target));
    const entryPath = `binaries/${t.target}/${filename}`;
    validateEntryPath(entryPath);
    targets[t.target] = {
      entry: entryPath,
      sha256: sha256Hex(bytes),
      format: t.format ?? defaultBinaryFormat(t.target),
      symbol: t.symbol ?? "oxitone_plugin_entry_v1",
    };
    entries.push({
      path: entryPath,
      kind: SectionKind.Binary,
      executable: t.target !== "wasm32-oxp",
      data: bytes,
    });
  }

  let ui: OxpUiSpec | undefined;
  if (options.ui?.declarative || options.ui?.declarativePath) {
    const uiBytes = options.ui.declarativePath
      ? await readFile(options.ui.declarativePath)
      : Buffer.from(`${JSON.stringify(options.ui.declarative, null, 2)}\n`, "utf8");
    JSON.parse(uiBytes.toString("utf8"));
    entries.push({
      path: "ui/panel.json",
      kind: SectionKind.Ui,
      executable: false,
      data: uiBytes,
    });
    ui = {
      declarative: {
        entry: "ui/panel.json",
        sha256: sha256Hex(uiBytes),
      },
    };
  }

  let types: OxpAssetRef | undefined;
  if (options.types !== false) {
    const dtsSource =
      typeof options.types === "string" ? options.types : generatePluginDts(options.plugin, options.plugin.displayName);
    const dtsBytes = Buffer.from(dtsSource, "utf8");
    entries.push({
      path: "types/index.d.ts",
      kind: SectionKind.Types,
      executable: false,
      data: dtsBytes,
    });
    types = {
      entry: "types/index.d.ts",
      sha256: sha256Hex(dtsBytes),
    };
  }

  let presets: OxpPresetEntry[] | undefined;
  if (options.presets && options.presets.length > 0) {
    presets = [];
    for (const p of options.presets) {
      const pBytes = p.filePath
        ? await readFile(p.filePath)
        : Buffer.from(`${JSON.stringify(p.data ?? {}, null, 2)}\n`, "utf8");
      JSON.parse(pBytes.toString("utf8"));
      const entryPath = `presets/${p.id}.json`;
      validateEntryPath(entryPath);
      entries.push({
        path: entryPath,
        kind: SectionKind.Preset,
        executable: false,
        data: pBytes,
      });
      presets.push({
        id: p.id,
        name: p.name,
        entry: entryPath,
        sha256: sha256Hex(pBytes),
      });
    }
  }

  if (options.resources) {
    for (const r of options.resources) {
      validateEntryPath(r.entry);
      const rBytes = r.bytes ?? (r.filePath ? await readFile(r.filePath) : undefined);
      if (!rBytes) throw oxpError(`resource ${r.entry} requires bytes or filePath`);
      entries.push({
        path: r.entry,
        kind: SectionKind.Resource,
        executable: false,
        data: rBytes,
      });
    }
  }

  const parsedManifest = oxpManifestSchema.safeParse({
    oxpVersion: 1,
    plugin: options.plugin,
    targets,
    ...(ui ? { ui } : {}),
    ...(types ? { types } : {}),
    ...(presets ? { presets } : {}),
    deterministic: options.deterministic ?? "bitwise",
  });
  if (!parsedManifest.success) {
    throw oxpError(`invalid OXP manifest: ${parsedManifest.error.issues[0]?.message ?? parsedManifest.error.message}`);
  }
  const manifest: OxpManifest = parsedManifest.data;

  const manifestBytes = Buffer.from(`${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  entries.push({
    path: "oxp.json",
    kind: SectionKind.Manifest,
    executable: false,
    data: manifestBytes,
  });

  const format: OxpPackageFormat = options.format ?? "solid";
  const solidOpts = {
    ...(options.compression !== undefined ? { compression: options.compression } : {}),
    ...(options.align4k !== undefined ? { align4k: options.align4k } : {}),
  };
  const oxpSha256 =
    format === "bundle"
      ? await writeBundleOxp(options.outputPath, entries)
      : await writeSolidOxp(options.outputPath, entries, solidOpts);

  return {
    outputPath: options.outputPath,
    format,
    oxpSha256,
    manifest,
    entryCount: entries.length,
  };
}
