import { stat } from "node:fs/promises";
import { ErrorCode, type OxpManifest, type OxpPackageFormat, type OxpPresetEntry } from "@oxitone/protocol";
import { openBundleOxp, readBundleManifestFast, type BundleOxpHandle } from "./bundle.js";
import { compareUtf8, decodeUtf8Strict, oxpError, sha256Hex, validateEntryPath } from "./format.js";
import { openSolidOxp, readSolidManifestFast, type SolidOxpHandle } from "./solid.js";

export type OxpPackageHandle = SolidOxpHandle | BundleOxpHandle;

export interface OxpInspection {
  path: string;
  format: OxpPackageFormat;
  oxpSha256: string;
  manifest: OxpManifest;
  targets: string[];
  hasDeclarativeUi: boolean;
  hasTypes: boolean;
  presetCount: number;
  entryCount: number;
}

async function statOxpPath(oxpPath: string) {
  let st;
  try {
    st = await stat(oxpPath);
  } catch (err) {
    const code = (err as NodeJS.ErrnoException)?.code;
    if (code === "ENOENT" || code === "ENOTDIR") {
      throw oxpError(`OXP package not found: ${oxpPath}`, ErrorCode.AssetUnavailable);
    }
    throw err;
  }
  if (!st.isDirectory() && !st.isFile()) {
    throw oxpError(`OXP package path is neither a regular file nor directory: ${oxpPath}`);
  }
  return st;
}

export async function readOxpManifestFast(
  oxpPath: string,
): Promise<{ format: OxpPackageFormat; manifest: OxpManifest }> {
  const st = await statOxpPath(oxpPath);
  if (st.isDirectory()) {
    return { format: "bundle", manifest: await readBundleManifestFast(oxpPath) };
  }
  return { format: "solid", manifest: await readSolidManifestFast(oxpPath) };
}

export async function openOxp(oxpPath: string): Promise<OxpPackageHandle> {
  const st = await statOxpPath(oxpPath);
  return st.isDirectory() ? openBundleOxp(oxpPath) : openSolidOxp(oxpPath);
}

export async function readOxpDeclarativeUi(pkg: OxpPackageHandle): Promise<Record<string, unknown> | undefined> {
  const decl = pkg.manifest.ui?.declarative;
  if (!decl) return undefined;
  const bytes = await pkg.readEntry(decl.entry);
  if (sha256Hex(bytes) !== decl.sha256.toLowerCase()) {
    throw oxpError("OXP declarative UI SHA-256 mismatch");
  }
  const text = decodeUtf8Strict(bytes, "OXP declarative UI");
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch (err) {
    throw oxpError(`invalid OXP declarative UI JSON: ${err instanceof Error ? err.message : String(err)}`);
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw oxpError("OXP declarative UI JSON must be an object");
  }
  return parsed as Record<string, unknown>;
}

export async function readOxpTypes(pkg: OxpPackageHandle): Promise<string | undefined> {
  const types = pkg.manifest.types;
  if (!types) return undefined;
  const bytes = await pkg.readEntry(types.entry);
  if (sha256Hex(bytes) !== types.sha256.toLowerCase()) {
    throw oxpError("OXP types declaration SHA-256 mismatch");
  }
  return decodeUtf8Strict(bytes, "OXP types declaration");
}

/** Return sorted relative entry paths stored in a solid or bundle `.oxp` package. */
export function listOxpEntries(pkg: OxpPackageHandle): string[] {
  const names = pkg.format === "solid" ? pkg.entries.map((entry) => entry.path) : [...pkg.entryHashes.keys()];
  return names.sort(compareUtf8);
}

/** List presets declared in the package's `oxp.json` manifest. */
export function listOxpPresets(pkg: OxpPackageHandle): OxpPresetEntry[] {
  return structuredClone(pkg.manifest.presets ?? []);
}

/** Read and SHA-256 verify one bundled preset JSON object by its declared preset ID. */
export async function readOxpPreset(pkg: OxpPackageHandle, id: string): Promise<Record<string, unknown> | undefined> {
  const preset = pkg.manifest.presets?.find((entry) => entry.id === id);
  if (!preset) return undefined;
  const bytes = await pkg.readEntry(preset.entry);
  if (sha256Hex(bytes) !== preset.sha256.toLowerCase()) {
    throw oxpError(`OXP preset ${JSON.stringify(id)} SHA-256 mismatch`);
  }
  const text = decodeUtf8Strict(bytes, `OXP preset ${JSON.stringify(id)}`);
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch (err) {
    throw oxpError(
      `invalid OXP preset JSON for ${JSON.stringify(id)}: ${err instanceof Error ? err.message : String(err)}`,
    );
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw oxpError(`OXP preset ${JSON.stringify(id)} JSON must be an object`);
  }
  return parsed as Record<string, unknown>;
}

/** Read raw verified bytes for a bundled resource or entry path (e.g. `resources/table.bin`). */
export async function readOxpResource(pkg: OxpPackageHandle, entry: string): Promise<Uint8Array> {
  validateEntryPath(entry);
  return pkg.readEntry(entry);
}

export async function inspectOxp(oxpPath: string): Promise<OxpInspection> {
  const pkg = await openOxp(oxpPath);
  await pkg.verify();
  const m = pkg.manifest;
  const entryCount = pkg.format === "solid" ? pkg.entries.length : pkg.entryHashes.size;
  return {
    path: pkg.path,
    format: pkg.format,
    oxpSha256: pkg.oxpSha256,
    manifest: m,
    targets: Object.keys(m.targets).sort(),
    hasDeclarativeUi: m.ui?.declarative !== undefined,
    hasTypes: m.types !== undefined,
    presetCount: m.presets?.length ?? 0,
    entryCount,
  };
}

export async function verifyOxp(oxpPath: string): Promise<OxpInspection> {
  return inspectOxp(oxpPath);
}
