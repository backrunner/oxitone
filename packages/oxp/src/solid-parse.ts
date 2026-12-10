import type { FileHandle } from "node:fs/promises";
import { ErrorCode, type OxpManifest } from "@oxitone/protocol";
import {
  Compression,
  FOOTER_SIZE,
  HEADER_FLAG_ALIGNED_4K,
  HEADER_SIZE,
  MAX_ENTRIES,
  MAX_ENTRY_BYTES,
  MAX_MANIFEST_BYTES,
  MAX_PATH_BYTES,
  OXP1_MAGIC,
  OXP_FORMAT_MAJOR,
  PAGE_ALIGNMENT,
  SectionKind,
  TOC_ENTRY_FIXED_SIZE,
  compareUtf8,
  crc32,
  decodeUtf8Strict,
  oxpError,
  validateEntryPath,
  type CompressionValue,
  type OxpTocEntry,
  type SectionKindValue,
} from "./format.js";

export interface ParsedOxpHeader {
  formatMajor: number;
  formatMinor: number;
  headerFlags: number;
  manifestOffset: number;
  manifestLen: number;
  tocOffset: number;
  tocEntryCount: number;
  totalFileSize: number;
  footerOffset: number;
}

/** Read exactly `length` bytes from `fh` starting at `position`, looping over short reads. */
export async function readExact(fh: FileHandle, buf: Buffer, length: number, position: number): Promise<void> {
  let offset = 0;
  while (offset < length) {
    const { bytesRead } = await fh.read(buf, offset, length - offset, position + offset);
    if (bytesRead === 0) {
      throw oxpError("OXP1 unexpected EOF while reading archive");
    }
    offset += bytesRead;
  }
}

function readU64Safe(buf: Buffer, offset: number): number {
  const value = buf.readBigUInt64LE(offset);
  if (value > BigInt(Number.MAX_SAFE_INTEGER)) {
    throw oxpError("OXP1 64-bit integer exceeds safe JS range");
  }
  return Number(value);
}

export function parseHeader(buf: Buffer, actualSize: number): ParsedOxpHeader {
  if (buf.length < HEADER_SIZE || !buf.subarray(0, 8).equals(OXP1_MAGIC)) {
    throw oxpError("file is not an OXP1 archive (bad magic)");
  }
  const formatMajor = buf.readUInt16LE(8);
  const formatMinor = buf.readUInt16LE(10);
  if (formatMajor !== OXP_FORMAT_MAJOR) {
    throw oxpError(`unsupported OXP1 container version ${formatMajor}.${formatMinor}`, ErrorCode.PluginAbiMismatch);
  }
  const headerFlags = buf.readUInt32LE(12);
  const manifestOffset = readU64Safe(buf, 16);
  const manifestLen = readU64Safe(buf, 24);
  const tocOffset = readU64Safe(buf, 32);
  const tocEntryCount = buf.readUInt32LE(40);
  const reserved1 = buf.readUInt32LE(44);
  const totalFileSize = readU64Safe(buf, 48);
  const headerCrc32 = buf.readUInt32LE(56);
  const reserved2 = buf.readUInt32LE(60);
  if (reserved1 !== 0 || reserved2 !== 0) {
    throw oxpError("OXP1 header reserved bytes must be zero");
  }
  if (crc32(buf.subarray(0, 56)) !== headerCrc32) {
    throw oxpError("OXP1 header CRC32 mismatch");
  }
  if (totalFileSize !== actualSize || actualSize < HEADER_SIZE + FOOTER_SIZE) {
    throw oxpError("OXP1 total_file_size does not match file length");
  }
  if (tocEntryCount === 0 || tocEntryCount > MAX_ENTRIES) {
    throw oxpError("OXP1 TOC entry count out of bounds");
  }
  const footerOffset = totalFileSize - FOOTER_SIZE;
  if (
    manifestOffset < HEADER_SIZE ||
    manifestLen === 0 ||
    manifestLen > MAX_MANIFEST_BYTES ||
    manifestOffset + manifestLen > tocOffset ||
    tocOffset > footerOffset
  ) {
    throw oxpError("OXP1 manifest or TOC bounds are invalid");
  }
  return {
    formatMajor,
    formatMinor,
    headerFlags,
    manifestOffset,
    manifestLen,
    tocOffset,
    tocEntryCount,
    totalFileSize,
    footerOffset,
  };
}

export function parseToc(tocBuf: Buffer, header: ParsedOxpHeader): OxpTocEntry[] {
  const entries: OxpTocEntry[] = [];
  let pos = 0;
  let prevEnd = HEADER_SIZE;
  const aligned4k = (header.headerFlags & HEADER_FLAG_ALIGNED_4K) !== 0;

  for (let i = 0; i < header.tocEntryCount; i++) {
    if (pos + TOC_ENTRY_FIXED_SIZE > tocBuf.length) throw oxpError("OXP1 TOC truncated");
    const pathLen = tocBuf.readUInt16LE(pos);
    if (pathLen === 0 || pathLen > MAX_PATH_BYTES) throw oxpError("OXP1 TOC path length invalid");
    const kind = tocBuf[pos + 2]!;
    const compression = tocBuf[pos + 3]!;
    if (kind > SectionKind.Other) throw oxpError(`unknown OXP1 section kind: ${kind}`);
    if (compression !== Compression.Store && compression !== Compression.DeflateRaw) {
      throw oxpError(`unsupported OXP1 compression codec: ${compression}`);
    }
    const flags = tocBuf.readUInt32LE(pos + 4);
    const dataOffset = readU64Safe(tocBuf, pos + 8);
    const storedSize = readU64Safe(tocBuf, pos + 16);
    const uncompressedSize = readU64Safe(tocBuf, pos + 24);
    const rawSha256 = tocBuf.subarray(pos + 32, pos + 64).toString("hex");
    pos += TOC_ENTRY_FIXED_SIZE;
    if (pos + pathLen > tocBuf.length) throw oxpError("OXP1 TOC path truncated");
    const entryPath = decodeUtf8Strict(tocBuf.subarray(pos, pos + pathLen), "OXP1 TOC path");
    pos += pathLen;
    validateEntryPath(entryPath);
    if (uncompressedSize > MAX_ENTRY_BYTES || storedSize > MAX_ENTRY_BYTES) {
      throw oxpError("OXP1 entry exceeds size budget");
    }
    if (compression === Compression.Store && storedSize !== uncompressedSize) {
      throw oxpError("OXP1 Store entry size mismatch");
    }
    if (dataOffset < prevEnd || dataOffset + storedSize > header.tocOffset) {
      throw oxpError("OXP1 entry payload overlaps or escapes TOC");
    }
    prevEnd = dataOffset + storedSize;
    if (i === 0) {
      if (entryPath !== "oxp.json" || kind !== SectionKind.Manifest || compression !== Compression.Store) {
        throw oxpError("OXP1 entry 0 must be uncompressed Manifest oxp.json");
      }
    } else {
      if (entryPath === "oxp.json") {
        throw oxpError("duplicate oxp.json entry in OXP1 TOC");
      }
      if (aligned4k && compression === Compression.Store && dataOffset % PAGE_ALIGNMENT !== 0) {
        throw oxpError("OXP1 aligned Store entry is not 4 KiB page-aligned");
      }
      if (i > 1 && compareUtf8(entries[i - 1]!.path, entryPath) >= 0) {
        throw oxpError("OXP1 TOC entries must be unique and sorted");
      }
    }
    entries.push({
      path: entryPath,
      kind: kind as SectionKindValue,
      compression: compression as CompressionValue,
      flags,
      dataOffset,
      storedSize,
      uncompressedSize,
      rawSha256,
    });
  }
  if (pos !== tocBuf.length) throw oxpError("OXP1 TOC contains trailing bytes");
  return entries;
}

export function verifyManifestDigests(
  manifest: OxpManifest,
  lookupSha: (entryPath: string) => string | undefined,
): void {
  const check = (entryPath: string, expected: string) => {
    const actual = lookupSha(entryPath);
    if (!actual) throw oxpError(`OXP manifest references missing entry ${JSON.stringify(entryPath)}`);
    if (actual.toLowerCase() !== expected.toLowerCase()) {
      throw oxpError(`OXP manifest SHA-256 mismatch for ${JSON.stringify(entryPath)}`);
    }
  };
  for (const art of Object.values(manifest.targets)) check(art.entry, art.sha256);
  if (manifest.ui?.declarative) check(manifest.ui.declarative.entry, manifest.ui.declarative.sha256);
  if (manifest.ui?.native) {
    for (const art of Object.values(manifest.ui.native)) check(art.entry, art.sha256);
  }
  if (manifest.types) check(manifest.types.entry, manifest.types.sha256);
  if (manifest.presets) {
    for (const preset of manifest.presets) check(preset.entry, preset.sha256);
  }
}
