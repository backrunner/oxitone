import { resolve } from "node:path";
import type { OxpPackageFormat } from "@oxitone/protocol";
import { writeBundleOxp } from "./bundle.js";
import { SectionKind, oxpError, type OxpPackageEntry, type SectionKindValue } from "./format.js";
import type { PackOxpResult } from "./pack.js";
import { listOxpEntries, openOxp, type OxpPackageHandle } from "./package.js";
import { writeSolidOxp } from "./solid.js";

export interface ConvertOxpOptions {
  format: OxpPackageFormat;
  compression?: "deflate" | "store";
  align4k?: boolean;
}

function classifyEntry(pkg: OxpPackageHandle, relPath: string): { kind: SectionKindValue; executable: boolean } {
  if (relPath === "oxp.json") {
    return { kind: SectionKind.Manifest, executable: false };
  }
  const manifest = pkg.manifest;
  for (const [targetId, artifact] of Object.entries(manifest.targets)) {
    if (artifact.entry === relPath) {
      return { kind: SectionKind.Binary, executable: targetId !== "wasm32-oxp" };
    }
  }
  if (manifest.ui?.declarative?.entry === relPath || relPath.startsWith("ui/")) {
    return { kind: SectionKind.Ui, executable: false };
  }
  if (manifest.types?.entry === relPath || relPath.startsWith("types/")) {
    return { kind: SectionKind.Types, executable: false };
  }
  if (manifest.presets?.some((p) => p.entry === relPath) || relPath.startsWith("presets/")) {
    return { kind: SectionKind.Preset, executable: false };
  }
  return { kind: SectionKind.Resource, executable: false };
}

/**
 * Losslessly convert a verified `.oxp` package between solid `OXP1` binary and
 * unpacked `.oxp/` directory bundle formats without altering entry payloads.
 */
export async function convertOxp(
  inputPath: string,
  outputPath: string,
  options: ConvertOxpOptions,
): Promise<PackOxpResult> {
  const absIn = resolve(inputPath);
  const absOut = resolve(outputPath);
  if (absIn === absOut) {
    throw oxpError("convertOxp inputPath and outputPath must be distinct");
  }
  const pkg = await openOxp(absIn);
  await pkg.verify();
  const entryPaths = listOxpEntries(pkg);
  const entries: OxpPackageEntry[] = [];
  for (const relPath of entryPaths) {
    const data = await pkg.readEntry(relPath);
    const { kind, executable } = classifyEntry(pkg, relPath);
    entries.push({ path: relPath, kind, executable, data });
  }
  const solidOpts = {
    ...(options.compression !== undefined ? { compression: options.compression } : {}),
    ...(options.align4k !== undefined ? { align4k: options.align4k } : {}),
  };
  const oxpSha256 =
    options.format === "bundle"
      ? await writeBundleOxp(absOut, entries)
      : await writeSolidOxp(absOut, entries, solidOpts);
  return {
    outputPath: absOut,
    format: options.format,
    oxpSha256,
    manifest: pkg.manifest,
    entryCount: entries.length,
  };
}
