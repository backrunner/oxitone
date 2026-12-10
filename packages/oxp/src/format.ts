import { createHash, randomBytes } from "node:crypto";
import {
  ErrorCode,
  OxitoneError,
  OXP_MANIFEST_VERSION,
  oxpManifestSchema,
  oxpTargetIdSchema,
  type OxpManifest,
  type OxpTargetArtifact,
  type OxpTargetId,
} from "@oxitone/protocol";

export type OxitoneErrorCode = (typeof ErrorCode)[keyof typeof ErrorCode];

export const OXP1_MAGIC = Buffer.from([0x4f, 0x58, 0x50, 0x31, 0x00, 0x0d, 0x0a, 0x1a]);
export const OXP1_FOOTER_MAGIC = Buffer.from([0x31, 0x50, 0x58, 0x4f, 0x00, 0x0d, 0x0a, 0x1a]);
export const OXP_FORMAT_MAJOR = 1;
export const OXP_FORMAT_MINOR = 0;

export const HEADER_SIZE = 64;
export const FOOTER_SIZE = 44;
export const TOC_ENTRY_FIXED_SIZE = 64;

export const HEADER_FLAG_ALIGNED_4K = 1 << 0;
export const ENTRY_FLAG_EXECUTABLE = 1 << 0;

export const MAX_ENTRIES = 4096;
export const MAX_PATH_BYTES = 512;
export const MAX_MANIFEST_BYTES = 16 * 1024 * 1024;
export const MAX_ENTRY_BYTES = 512 * 1024 * 1024;
export const PAGE_ALIGNMENT = 4096;

export const SectionKind = {
  Manifest: 0,
  Binary: 1,
  Ui: 2,
  Preset: 3,
  Resource: 4,
  Types: 5,
  Signature: 6,
  Other: 7,
} as const;
export type SectionKindValue = (typeof SectionKind)[keyof typeof SectionKind];

export const Compression = {
  Store: 0,
  DeflateRaw: 1,
} as const;
export type CompressionValue = (typeof Compression)[keyof typeof Compression];

export interface OxpTocEntry {
  path: string;
  kind: SectionKindValue;
  compression: CompressionValue;
  flags: number;
  dataOffset: number;
  storedSize: number;
  uncompressedSize: number;
  rawSha256: string;
}

export interface OxpPackageEntry {
  path: string;
  kind: SectionKindValue;
  executable: boolean;
  data: Uint8Array;
}

export interface SolidWriteOptions {
  compression?: "deflate" | "store";
  align4k?: boolean;
}

const CRC32_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let i = 0; i < 256; i++) {
    let c = i;
    for (let k = 0; k < 8; k++) {
      c = (c & 1) !== 0 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
    table[i] = c >>> 0;
  }
  return table;
})();

/** Standard IEEE 802.3 CRC32 (matches Rust `crc32fast::hash`). */
export function crc32(bytes: Uint8Array): number {
  let c = 0xffffffff;
  for (let i = 0; i < bytes.length; i++) {
    c = CRC32_TABLE[(c ^ bytes[i]!) & 0xff]! ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

export function sha256Bytes(bytes: Uint8Array): Buffer {
  return createHash("sha256").update(bytes).digest();
}

export function sha256Hex(bytes: Uint8Array): string {
  return createHash("sha256").update(bytes).digest("hex");
}

export function oxpError(message: string, code: OxitoneErrorCode = ErrorCode.PluginManifestMismatch): OxitoneError {
  return new OxitoneError(code, message);
}

export function validateEntryPath(entryPath: string): void {
  const byteLen = Buffer.byteLength(entryPath, "utf8");
  if (byteLen === 0 || byteLen > MAX_PATH_BYTES) {
    throw oxpError("OXP entry path length out of bounds");
  }
  if (
    entryPath.startsWith("/") ||
    entryPath.endsWith("/") ||
    entryPath.includes("\\") ||
    entryPath.includes("\0") ||
    entryPath.includes(":")
  ) {
    throw oxpError(`invalid OXP entry path: ${JSON.stringify(entryPath)}`);
  }
  for (let i = 0; i < entryPath.length; i++) {
    const code = entryPath.charCodeAt(i);
    if (code < 0x20 || code === 0x7f) {
      throw oxpError(`control byte in OXP entry path: ${JSON.stringify(entryPath)}`);
    }
  }
  for (const segment of entryPath.split("/")) {
    if (segment.length === 0 || segment === "." || segment === "..") {
      throw oxpError(`unsafe segment in OXP path: ${JSON.stringify(entryPath)}`);
    }
  }
}

/** Lexicographic UTF-8 byte comparison matching Rust `str::cmp`. */
export function compareUtf8(a: string, b: string): number {
  return Buffer.compare(Buffer.from(a, "utf8"), Buffer.from(b, "utf8"));
}

/** Reject case-insensitive duplicates and file/directory prefix collisions across OXP entries. */
export function checkPathCollisions(paths: Iterable<string>): void {
  const lowerSeen = new Set<string>();
  const all: string[] = [];
  for (const p of paths) {
    const lower = p.toLowerCase();
    if (lowerSeen.has(lower)) {
      throw oxpError(`duplicate or case-colliding OXP entry ${JSON.stringify(p)}`);
    }
    lowerSeen.add(lower);
    all.push(p);
  }
  all.sort(compareUtf8);
  for (let i = 1; i < all.length; i++) {
    const prev = all[i - 1]!;
    const curr = all[i]!;
    if (curr.startsWith(`${prev}/`)) {
      throw oxpError(`OXP entry path collision between ${JSON.stringify(prev)} and ${JSON.stringify(curr)}`);
    }
  }
}

const strictUtf8Decoder = new TextDecoder("utf-8", { fatal: true });

export function decodeUtf8Strict(bytes: Uint8Array, context: string): string {
  try {
    return strictUtf8Decoder.decode(bytes);
  } catch {
    throw oxpError(`${context} is not valid UTF-8`);
  }
}

export function parseOxpManifestBytes(bytes: Uint8Array): OxpManifest {
  const text = decodeUtf8Strict(bytes, "OXP oxp.json");
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (err) {
    throw oxpError(`invalid OXP oxp.json: ${err instanceof Error ? err.message : String(err)}`);
  }
  if (raw && typeof raw === "object") {
    const obj = raw as Record<string, unknown>;
    if (typeof obj.oxpVersion === "number" && obj.oxpVersion !== OXP_MANIFEST_VERSION) {
      throw oxpError(`unsupported oxpVersion ${obj.oxpVersion}`, ErrorCode.PluginAbiMismatch);
    }
    const plugin = obj.plugin;
    if (plugin && typeof plugin === "object") {
      const abiMajor = (plugin as Record<string, unknown>).abiMajor;
      if (typeof abiMajor === "number" && abiMajor !== 3) {
        throw oxpError(`unsupported plugin abiMajor ${abiMajor}`, ErrorCode.PluginAbiMismatch);
      }
    }
  }
  const parsed = oxpManifestSchema.safeParse(raw);
  if (!parsed.success) {
    throw oxpError(`invalid OXP manifest: ${parsed.error.issues[0]?.message ?? parsed.error.message}`);
  }
  return parsed.data;
}

export function uniqueTempSuffix(): string {
  return `${process.pid}.${randomBytes(8).toString("hex")}`;
}

export function isValidTargetId(target: string): target is OxpTargetId {
  return oxpTargetIdSchema.safeParse(target).success;
}

export function currentHostTargets(): readonly OxpTargetId[] {
  if (process.platform === "darwin") {
    return process.arch === "arm64" ? ["darwin-arm64", "darwin-universal"] : ["darwin-x86_64", "darwin-universal"];
  }
  if (process.platform === "win32") {
    return process.arch === "arm64" ? ["windows-arm64"] : ["windows-x86_64"];
  }
  if (process.platform === "linux") {
    return process.arch === "arm64"
      ? ["linux-arm64-gnu", "linux-arm64-musl"]
      : ["linux-x86_64-gnu", "linux-x86_64-musl"];
  }
  return ["wasm32-oxp"];
}

export function currentTargetId(): OxpTargetId {
  return currentHostTargets()[0]!;
}

export function defaultBinaryFormat(target: OxpTargetId): "cdylib" | "wasm" {
  return target === "wasm32-oxp" ? "wasm" : "cdylib";
}

export function defaultBinaryFilename(pluginId: string, target: OxpTargetId): string {
  const stem = pluginId.replace(/[^A-Za-z0-9_]/g, "_");
  const ext = target.startsWith("darwin-")
    ? ".dylib"
    : target.startsWith("windows-")
      ? ".dll"
      : target === "wasm32-oxp"
        ? ".wasm"
        : ".so";
  return target.startsWith("windows-") || target === "wasm32-oxp" ? `${stem}${ext}` : `lib${stem}${ext}`;
}

export function selectOxpTarget(
  manifest: OxpManifest,
  requested?: string,
): { target: OxpTargetId; artifact: OxpTargetArtifact } {
  if (requested !== undefined) {
    if (!isValidTargetId(requested)) {
      throw oxpError(
        `OXP package ${manifest.plugin.pluginId} does not contain target ${JSON.stringify(requested)}`,
        ErrorCode.AssetUnavailable,
      );
    }
    const art = manifest.targets[requested];
    if (!art) {
      throw oxpError(
        `OXP package ${manifest.plugin.pluginId} does not contain target ${JSON.stringify(requested)}`,
        ErrorCode.AssetUnavailable,
      );
    }
    return { target: requested, artifact: art };
  }
  for (const candidate of currentHostTargets()) {
    const art = manifest.targets[candidate];
    if (art) return { target: candidate, artifact: art };
  }
  throw oxpError(
    `OXP package ${manifest.plugin.pluginId} has no binary for host (${currentHostTargets().join(", ")})`,
    ErrorCode.AssetUnavailable,
  );
}
