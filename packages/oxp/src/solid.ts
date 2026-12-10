import { createHash } from "node:crypto";
import { open, type FileHandle } from "node:fs/promises";
import { inflateRawSync } from "node:zlib";
import { ErrorCode, type OxpManifest } from "@oxitone/protocol";
import {
  Compression,
  FOOTER_SIZE,
  HEADER_SIZE,
  MAX_MANIFEST_BYTES,
  OXP1_FOOTER_MAGIC,
  crc32,
  oxpError,
  parseOxpManifestBytes,
  sha256Hex,
  type OxpTocEntry,
} from "./format.js";
import { parseHeader, parseToc, readExact, verifyManifestDigests } from "./solid-parse.js";

export { writeSolidOxp } from "./solid-writer.js";
export { verifyManifestDigests } from "./solid-parse.js";

export interface SolidOxpHandle {
  readonly path: string;
  readonly format: "solid";
  readonly manifest: OxpManifest;
  readonly oxpSha256: string;
  readonly entries: readonly OxpTocEntry[];
  readEntry(relPath: string): Promise<Buffer>;
  verify(): Promise<void>;
}

const STREAM_CHUNK_BYTES = 64 * 1024;

function decompressEntry(stored: Buffer, entry: OxpTocEntry): Buffer {
  if (entry.compression === Compression.Store) return stored;
  try {
    return inflateRawSync(stored, { maxOutputLength: entry.uncompressedSize });
  } catch (err) {
    throw oxpError(
      `OXP1 deflate error for ${JSON.stringify(entry.path)}: ${err instanceof Error ? err.message : String(err)}`,
    );
  }
}

async function readEntryFromHandle(targetFh: FileHandle, entry: OxpTocEntry): Promise<Buffer> {
  const stored = Buffer.alloc(entry.storedSize);
  await readExact(targetFh, stored, entry.storedSize, entry.dataOffset);
  const raw = decompressEntry(stored, entry);
  if (raw.length !== entry.uncompressedSize) {
    throw oxpError(`OXP1 uncompressed size mismatch for ${JSON.stringify(entry.path)}`);
  }
  if (sha256Hex(raw) !== entry.rawSha256) {
    throw oxpError(`OXP1 SHA-256 mismatch for ${JSON.stringify(entry.path)}`);
  }
  return raw;
}

async function hashFileRange(fh: FileHandle, totalBytes: number): Promise<string> {
  const hash = createHash("sha256");
  const chunk = Buffer.alloc(Math.min(STREAM_CHUNK_BYTES, Math.max(1, totalBytes)));
  let pos = 0;
  while (pos < totalBytes) {
    const toRead = Math.min(chunk.length, totalBytes - pos);
    await readExact(fh, chunk, toRead, pos);
    hash.update(chunk.subarray(0, toRead));
    pos += toRead;
  }
  return hash.digest("hex");
}

/** O(1) manifest read from a solid `OXP1` archive without scanning binary payloads. */
export async function readSolidManifestFast(filePath: string): Promise<OxpManifest> {
  const fh = await open(filePath, "r");
  try {
    const st = await fh.stat();
    if (!st.isFile()) throw oxpError("OXP1 archive path is not a regular file");
    const hbuf = Buffer.alloc(HEADER_SIZE);
    await readExact(fh, hbuf, HEADER_SIZE, 0);
    const header = parseHeader(hbuf, st.size);
    const mbuf = Buffer.alloc(header.manifestLen);
    await readExact(fh, mbuf, header.manifestLen, header.manifestOffset);
    return parseOxpManifestBytes(mbuf);
  } finally {
    await fh.close();
  }
}

export async function openSolidOxp(filePath: string): Promise<SolidOxpHandle> {
  const fh = await open(filePath, "r");
  try {
    const st = await fh.stat();
    if (!st.isFile()) throw oxpError("OXP1 archive path is not a regular file");
    const hbuf = Buffer.alloc(HEADER_SIZE);
    await readExact(fh, hbuf, HEADER_SIZE, 0);
    const header = parseHeader(hbuf, st.size);
    const fbuf = Buffer.alloc(FOOTER_SIZE);
    await readExact(fh, fbuf, FOOTER_SIZE, header.footerOffset);
    if (!fbuf.subarray(36, 44).equals(OXP1_FOOTER_MAGIC)) {
      throw oxpError("OXP1 footer magic mismatch (truncated or corrupt)");
    }
    const archiveSha256 = fbuf.subarray(0, 32).toString("hex");
    const tocCrc32 = fbuf.readUInt32LE(32);
    const tocLen = header.footerOffset - header.tocOffset;
    if (tocLen > MAX_MANIFEST_BYTES) throw oxpError("OXP1 TOC exceeds maximum size");
    const tocBuf = Buffer.alloc(tocLen);
    await readExact(fh, tocBuf, tocLen, header.tocOffset);
    if (crc32(tocBuf) !== tocCrc32) throw oxpError("OXP1 TOC CRC32 mismatch");
    const entries = parseToc(tocBuf, header);
    const entry0 = entries[0]!;
    if (entry0.dataOffset !== header.manifestOffset || entry0.storedSize !== header.manifestLen) {
      throw oxpError("OXP1 header manifest bounds disagree with entry 0");
    }
    const mbuf = Buffer.alloc(entry0.storedSize);
    await readExact(fh, mbuf, entry0.storedSize, entry0.dataOffset);
    if (sha256Hex(mbuf) !== entry0.rawSha256) throw oxpError("OXP1 oxp.json SHA-256 mismatch");
    const manifest = parseOxpManifestBytes(mbuf);

    return {
      path: filePath,
      format: "solid",
      manifest,
      oxpSha256: archiveSha256,
      entries,
      async readEntry(relPath: string): Promise<Buffer> {
        const entry = entries.find((e) => e.path === relPath);
        if (!entry) throw oxpError(`missing OXP entry ${JSON.stringify(relPath)}`, ErrorCode.AssetUnavailable);
        const handle = await open(filePath, "r");
        try {
          return await readEntryFromHandle(handle, entry);
        } finally {
          await handle.close();
        }
      },
      async verify(): Promise<void> {
        const handle = await open(filePath, "r");
        try {
          const live = await handle.stat();
          if (!live.isFile() || live.size !== header.totalFileSize) {
            throw oxpError("OXP1 archive changed size on disk");
          }
          const actualSha = await hashFileRange(handle, header.footerOffset);
          if (actualSha !== archiveSha256) {
            throw oxpError("OXP1 archive SHA-256 mismatch (corrupted or tampered)");
          }
          for (const entry of entries) await readEntryFromHandle(handle, entry);
          const map = new Map(entries.map((e) => [e.path, e.rawSha256]));
          verifyManifestDigests(manifest, (p) => map.get(p));
        } finally {
          await handle.close();
        }
      },
    };
  } finally {
    await fh.close();
  }
}
