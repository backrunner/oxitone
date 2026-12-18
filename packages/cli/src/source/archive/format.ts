import { posix } from "node:path";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";

/** OXI1 is a source directory, distinct from OXP plugin containers and render snapshots. */
export const OXI_VERSION = 1;
export const HEADER_BYTES = 24;
export const DIGEST_BYTES = 32;
export const MAX_DATA = 8 * 1024 ** 3;
export const MAX_ARCHIVE = MAX_DATA + 32 * 1024 ** 2;
const MAX_INDEX = 8 * 1024 ** 2;
const MAX_ENTRIES = 65_536;
const ZLIB = 1;

export interface ArchiveEntry {
  readonly path: string;
  readonly kind: "file" | "directory" | "executable";
  readonly bytes: number;
}

export function invalid(message: string): never {
  throw new OxitoneError(ErrorCode.InvalidProject, "Invalid .oxi project: " + message);
}

export function limit(message: string): never {
  throw new OxitoneError(ErrorCode.BudgetExceeded, "Oxi project exceeds " + message);
}

const omitted = new Set([
  ".git",
  ".svn",
  ".hg",
  ".ds_store",
  ".cache",
  ".ssh",
  ".npmrc",
  ".yarnrc",
  ".yarnrc.yml",
  "node_modules",
  ".pnpm",
  ".pnpm-store",
  ".yarn",
  "native-generated",
]);

export function isOxi(path: string): boolean {
  return /\.oxi$/i.test(path);
}

export function buildOutput(name: string): boolean {
  return /^(?:dist|build|target)$/i.test(name);
}

export function reservedName(name: string): boolean {
  return omitted.has(name.toLowerCase()) || /^(?:\.env(?:\.|$)|\.oxitone-(?:save|archive)-)/i.test(name) || isOxi(name);
}

export function omitName(name: string): boolean {
  return buildOutput(name) || reservedName(name);
}

export function pathParts(path: string): string[] {
  const parts = path.split("/");
  if (Buffer.byteLength(path) > 4096 || parts.length > 64) limit("path budget");
  return parts;
}

export function checkPath(path: string, allowBuildFolders = false): void {
  const parts = pathParts(path);
  const excluded = allowBuildFolders ? reservedName : omitName;
  if (
    /[\\:\p{Cc}]/u.test(path) ||
    parts.some(
      (part) =>
        !part ||
        part === "." ||
        part === ".." ||
        excluded(part) ||
        part.toLowerCase() === ".oxitone-source-save" ||
        Buffer.byteLength(part) > 255,
    )
  )
    invalid("unsafe or reserved path " + JSON.stringify(path));
}

export function checkCount(count: number, length: number, bytes: number): void {
  if (count > MAX_ENTRIES) limit("65,536 entries");
  if (length > MAX_INDEX) limit("8 MiB index");
  if (bytes > MAX_DATA) limit("8 GiB uncompressed");
}

function validate(entries: readonly ArchiveEntry[]): void {
  const seen = new Set<string>();
  const directories = new Set(["."]);
  for (const entry of entries) {
    // Whether an output folder contains declared plugins depends on the manifest.
    // Its paths are checked again in the private tree before publication.
    checkPath(entry.path, true);
    const key = entry.path.normalize("NFC").toLowerCase();
    if (seen.has(key)) invalid("duplicate or ambiguous path " + entry.path);
    seen.add(key);
    if (!directories.has(posix.dirname(entry.path))) invalid("missing parent directory for " + entry.path);
    if (entry.kind === "directory") {
      if (entry.bytes) invalid("directory with file contents");
      directories.add(entry.path);
    }
  }
  if (!entries.some((entry) => entry.path === "oxitone.json" && entry.kind !== "directory"))
    invalid("missing oxitone.json");
}

const kinds = ["file", "directory", "executable"] as const;

export function encodeIndex(entries: readonly ArchiveEntry[]): Buffer {
  validate(entries);
  const length = entries.reduce((sum, entry) => sum + 12 + Buffer.byteLength(entry.path), 0);
  const bytes = entries.reduce((sum, entry) => sum + entry.bytes, 0);
  checkCount(entries.length, length, bytes);
  const output = Buffer.alloc(HEADER_BYTES + length);
  output.write("OXI" + OXI_VERSION);
  output.writeUInt32LE(ZLIB, 4);
  output.writeUInt32LE(entries.length, 8);
  output.writeUInt32LE(length, 12);
  output.writeBigUInt64LE(BigInt(bytes), 16);
  let cursor = HEADER_BYTES;
  for (const entry of entries) {
    const name = Buffer.from(entry.path);
    output.writeUInt16LE(name.length, cursor);
    output[cursor + 2] = kinds.indexOf(entry.kind);
    output.writeBigUInt64LE(BigInt(entry.bytes), cursor + 4);
    name.copy(output, cursor + 12);
    cursor += 12 + name.length;
  }
  return output;
}

export function decodeHeader(header: Buffer) {
  if (header.length !== HEADER_BYTES || !header.subarray(0, 3).equals(Buffer.from("OXI"))) invalid("bad header");
  if (header[3] !== 48 + OXI_VERSION || header.readUInt32LE(4) !== ZLIB)
    throw new OxitoneError(ErrorCode.ProtocolVersionUnsupported, "Unsupported .oxi version or compression");
  const count = header.readUInt32LE(8);
  const length = header.readUInt32LE(12);
  const bytes = Number(header.readBigUInt64LE(16));
  checkCount(count, length, bytes);
  return { count, length, bytes };
}

export function decodeIndex(header: ReturnType<typeof decodeHeader>, index: Buffer): ArchiveEntry[] {
  let cursor = 0;
  let total = 0;
  const entries: ArchiveEntry[] = [];
  for (let i = 0; i < header.count; i++) {
    if (cursor + 12 > index.length) invalid("truncated entry");
    const length = index.readUInt16LE(cursor);
    const kind = kinds[index[cursor + 2]!];
    if (!kind || index[cursor + 3] !== 0) invalid("unsupported entry type");
    const bytes = Number(index.readBigUInt64LE(cursor + 4));
    const name = index.subarray(cursor + 12, cursor + 12 + length);
    const path = name.toString("utf8");
    if (name.length !== length || !Buffer.from(path).equals(name)) invalid("invalid UTF-8 path");
    entries.push({ path, kind, bytes });
    cursor += 12 + length;
    total += bytes;
    if (total > header.bytes) invalid("entry exceeds declared payload");
  }
  if (cursor !== index.length || total !== header.bytes) invalid("index length mismatch");
  validate(entries);
  return entries;
}
