import { mkdir, rename, rm, writeFile } from "node:fs/promises";
import { dirname } from "node:path";
import { deflateRawSync } from "node:zlib";
import {
  Compression,
  ENTRY_FLAG_EXECUTABLE,
  FOOTER_SIZE,
  HEADER_FLAG_ALIGNED_4K,
  HEADER_SIZE,
  MAX_ENTRIES,
  MAX_ENTRY_BYTES,
  MAX_MANIFEST_BYTES,
  OXP1_FOOTER_MAGIC,
  OXP1_MAGIC,
  OXP_FORMAT_MAJOR,
  OXP_FORMAT_MINOR,
  PAGE_ALIGNMENT,
  SectionKind,
  TOC_ENTRY_FIXED_SIZE,
  checkPathCollisions,
  compareUtf8,
  crc32,
  oxpError,
  sha256Bytes,
  uniqueTempSuffix,
  validateEntryPath,
  type CompressionValue,
  type OxpPackageEntry,
  type SolidWriteOptions,
} from "./format.js";

/** Write a verified, atomic solid `OXP1` archive. Entry `"oxp.json"` must be included. */
export async function writeSolidOxp(
  outputPath: string,
  entries: OxpPackageEntry[],
  options: SolidWriteOptions = {},
): Promise<string> {
  if (entries.length === 0 || entries.length > MAX_ENTRIES) {
    throw oxpError("OXP1 entry count out of bounds");
  }
  for (const e of entries) {
    validateEntryPath(e.path);
    if (e.data.length > MAX_ENTRY_BYTES) {
      throw oxpError(`OXP1 entry ${JSON.stringify(e.path)} exceeds size budget`);
    }
  }
  checkPathCollisions(entries.map((e) => e.path));
  const manifestIdx = entries.findIndex((e) => e.path === "oxp.json");
  if (manifestIdx < 0) throw oxpError("OXP1 archive requires oxp.json entry");
  const manifestEntry = entries[manifestIdx]!;
  if (manifestEntry.data.length === 0 || manifestEntry.data.length > MAX_MANIFEST_BYTES) {
    throw oxpError("OXP1 oxp.json size out of bounds");
  }
  if (manifestEntry.kind !== SectionKind.Manifest) {
    throw oxpError("OXP1 oxp.json entry must have SectionKind.Manifest");
  }
  const rest = entries.filter((_, i) => i !== manifestIdx).sort((a, b) => compareUtf8(a.path, b.path));
  const ordered = [manifestEntry, ...rest];
  const codec = options.compression === "store" ? Compression.Store : Compression.DeflateRaw;
  const align4k = options.align4k ?? codec === Compression.Store;
  const headerFlags = align4k && codec === Compression.Store ? HEADER_FLAG_ALIGNED_4K : 0;

  const chunks: Buffer[] = [Buffer.alloc(HEADER_SIZE)];
  let cursor = HEADER_SIZE;
  const toc: {
    entry: OxpPackageEntry;
    compression: CompressionValue;
    dataOffset: number;
    storedSize: number;
    rawSha256: Buffer;
  }[] = [];

  for (let i = 0; i < ordered.length; i++) {
    const entry = ordered[i]!;
    const compression: CompressionValue = i === 0 ? Compression.Store : codec;
    if (i > 0 && compression === Compression.Store && align4k) {
      const rem = cursor % PAGE_ALIGNMENT;
      if (rem !== 0) {
        const pad = PAGE_ALIGNMENT - rem;
        chunks.push(Buffer.alloc(pad));
        cursor += pad;
      }
    }
    const rawBuf = Buffer.from(entry.data);
    const rawSha256 = sha256Bytes(rawBuf);
    const stored = compression === Compression.Store ? rawBuf : deflateRawSync(rawBuf);
    if (stored.length > MAX_ENTRY_BYTES) {
      throw oxpError(`OXP1 compressed entry ${JSON.stringify(entry.path)} exceeds size budget`);
    }
    const dataOffset = cursor;
    chunks.push(stored);
    cursor += stored.length;
    toc.push({ entry, compression, dataOffset, storedSize: stored.length, rawSha256 });
  }

  const tocOffset = cursor;
  const tocParts: Buffer[] = [];
  for (const t of toc) {
    const pathBuf = Buffer.from(t.entry.path, "utf8");
    const fixed = Buffer.alloc(TOC_ENTRY_FIXED_SIZE);
    fixed.writeUInt16LE(pathBuf.length, 0);
    fixed[2] = t.entry.kind;
    fixed[3] = t.compression;
    fixed.writeUInt32LE(t.entry.executable ? ENTRY_FLAG_EXECUTABLE : 0, 4);
    fixed.writeBigUInt64LE(BigInt(t.dataOffset), 8);
    fixed.writeBigUInt64LE(BigInt(t.storedSize), 16);
    fixed.writeBigUInt64LE(BigInt(t.entry.data.length), 24);
    t.rawSha256.copy(fixed, 32);
    tocParts.push(fixed, pathBuf);
  }
  const tocBuf = Buffer.concat(tocParts);
  if (tocBuf.length > MAX_MANIFEST_BYTES) {
    throw oxpError("OXP1 TOC exceeds maximum size");
  }
  const tocCrc32 = crc32(tocBuf);
  chunks.push(tocBuf);

  const payloadWithoutFooter = Buffer.concat(chunks);
  const totalFileSize = payloadWithoutFooter.length + FOOTER_SIZE;
  const header = Buffer.alloc(HEADER_SIZE);
  OXP1_MAGIC.copy(header, 0);
  header.writeUInt16LE(OXP_FORMAT_MAJOR, 8);
  header.writeUInt16LE(OXP_FORMAT_MINOR, 10);
  header.writeUInt32LE(headerFlags, 12);
  header.writeBigUInt64LE(BigInt(toc[0]!.dataOffset), 16);
  header.writeBigUInt64LE(BigInt(toc[0]!.storedSize), 24);
  header.writeBigUInt64LE(BigInt(tocOffset), 32);
  header.writeUInt32LE(toc.length, 40);
  header.writeBigUInt64LE(BigInt(totalFileSize), 48);
  header.writeUInt32LE(crc32(header.subarray(0, 56)), 56);
  header.copy(payloadWithoutFooter, 0);

  const archiveSha256 = sha256Bytes(payloadWithoutFooter);
  const footer = Buffer.alloc(FOOTER_SIZE);
  archiveSha256.copy(footer, 0);
  footer.writeUInt32LE(tocCrc32, 32);
  OXP1_FOOTER_MAGIC.copy(footer, 36);

  await mkdir(dirname(outputPath), { recursive: true });
  const tmpPath = `${outputPath}.tmp.${uniqueTempSuffix()}`;
  try {
    await writeFile(tmpPath, Buffer.concat([payloadWithoutFooter, footer]), { flag: "wx" });
    await rename(tmpPath, outputPath);
  } catch (err) {
    await rm(tmpPath, { force: true }).catch(() => {});
    throw err;
  }
  return archiveSha256.toString("hex");
}
