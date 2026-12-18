import { createHash, randomBytes } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { deflateSync } from "node:zlib";
import { afterEach, beforeEach, expect, it } from "vitest";
import { packProject, unpackProject } from "../../src/source/index.js";
import { ArchiveSession } from "../../src/source/archive/session.js";
import { encodeIndex, MAX_DATA } from "../../src/source/archive/format.js";

let root: string;
let source: string;
let archive: string;
let output: string;

async function unexpectedDocumentCheck(): Promise<never> {
  throw new Error("A blocked save reached the final document check");
}

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "oxi-format-"));
  source = join(root, "夜 色");
  archive = source + ".oxi";
  output = join(root, "Restored song");
  mkdirSync(join(source, "src"), { recursive: true });
  writeFileSync(join(source, "oxitone.json"), JSON.stringify({ formatVersion: 1, entry: "src/song.ts" }));
  writeFileSync(join(source, "src/song.ts"), "throw new Error('must not execute');\r\n");
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

it("streams one deterministic archive of source, empty directories, samples, locks and local OXP bytes", async () => {
  const audio = randomBytes(2 * 1024 * 1024 + 321);
  for (const path of ["assets", "plugins", "src/empty", ".oxitone-source-save", "node_modules", ".git", "target"])
    mkdirSync(join(source, path));
  for (const path of ["node_modules/cache", "target/bin", ".git/index", ".env.local", ".npmrc", ".DS_Store"])
    writeFileSync(join(source, path), "local");
  const included = new Map<string, Buffer>([
    ["assets/和音.wav", audio],
    ["assets/zero", Buffer.alloc(0)],
    ["plugins/voice.oxp", randomBytes(75_123)],
    ["pnpm-lock.yaml", Buffer.from("lockfileVersion: '9.0'\n")],
    [".gitignore", Buffer.from("node_modules\n")],
    ["src/song.ts", readFileSync(join(source, "src/song.ts"))],
  ]);
  for (const [path, data] of included) writeFileSync(join(source, path), data);
  expect(await packProject(source)).toBe(archive);
  const second = await packProject(source, join(source, "bundle.oxi"));
  expect(readFileSync(second).equals(readFileSync(archive))).toBe(true);
  expect(await unpackProject(archive, output)).toBe(output);
  for (const [path, data] of included) expect(readFileSync(join(output, path)).equals(data)).toBe(true);
  expect(readdirSync(output).sort()).toEqual([
    ".gitignore",
    "assets",
    "oxitone.json",
    "plugins",
    "pnpm-lock.yaml",
    "src",
  ]);
  expect(readdirSync(join(output, "src/empty"))).toEqual([]);
  const repacked = await packProject(output);
  expect(readFileSync(repacked).equals(readFileSync(archive))).toBe(true);
});

it("checks the destination again after validating the working tree", async () => {
  await packProject(source);
  const session = await ArchiveSession.open(archive);
  try {
    const replacement = Buffer.from("concurrent save");
    await expect(
      session.publish(async () => {
        writeFileSync(archive, replacement);
      }),
    ).rejects.toMatchObject({ code: "SourceChanged" });
    expect(session.dirty).toBe(true);
    expect(readFileSync(archive)).toEqual(replacement);
  } finally {
    session.close();
  }
});

it("excludes a second writer during the final check and keeps its working copy dirty", async () => {
  await packProject(source);
  const first = await ArchiveSession.open(archive);
  const second = await ArchiveSession.open(archive);
  try {
    writeFileSync(join(first.root, "src/song.ts"), "export const tempo = 171;");
    writeFileSync(join(second.root, "src/song.ts"), "export const tempo = 172;");
    const original = readFileSync(archive);
    // The document check runs while the first service holds the publication lock.
    // Both readers still have the current digest, so a hash check alone cannot protect it.
    await first.publish(async () => {
      await expect(second.publish(unexpectedDocumentCheck)).rejects.toMatchObject({ code: "SourceChanged" });
      expect(readFileSync(archive)).toEqual(original);
    });
    expect(first.dirty).toBe(false);
    expect(second.dirty).toBe(true);
    await expect(second.publish(unexpectedDocumentCheck)).rejects.toMatchObject({ code: "SourceChanged" });
    await unpackProject(archive, output);
    expect(readFileSync(join(output, "src/song.ts"), "utf8")).toContain("171");
    expect(readFileSync(join(second.root, "src/song.ts"), "utf8")).toContain("172");
    expect(readdirSync(root).some((name) => name.startsWith(".oxitone-archive-"))).toBe(false);
  } finally {
    first.close();
    second.close();
  }
});

it("preserves an unrecognized recovery journal when the temporary document closes", async () => {
  await packProject(source);
  const session = await ArchiveSession.open(archive);
  const original = readFileSync(archive);
  const recovery = join(session.root, ".oxitone-source-save");
  const journal = join(recovery, "journal.json");
  const unknown = Buffer.from('{"version":999,"transaction":"keep"}');
  try {
    mkdirSync(recovery);
    writeFileSync(journal, unknown);
    await expect(session.publish(unexpectedDocumentCheck)).rejects.toMatchObject({ code: "SourceChanged" });
    session.close();
    expect(readFileSync(journal)).toEqual(unknown);
    expect(readFileSync(archive)).toEqual(original);
  } finally {
    rmSync(session.root, { recursive: true, force: true });
  }
});

it("supports accented module names and executable bits", async () => {
  const path = "café";
  mkdirSync(join(source, path));
  writeFileSync(join(source, path, "run.sh"), "#!/bin/sh\n", { mode: 0o700 });
  await packProject(source);
  const restored = await unpackProject(archive, output);
  expect(statSync(join(restored, path, "run.sh")).mode & 0o100).toBe(0o100);
});

it("does not overwrite an existing destination, follow aliases, or pack a pending save", async () => {
  writeFileSync(archive, "a previous project");
  await expect(packProject(source)).rejects.toMatchObject({ code: "InvalidProject" });
  expect(readFileSync(archive, "utf8")).toBe("a previous project");
  symlinkSync(archive, join(source, "alias"));
  await expect(packProject(source, output + ".oxi")).rejects.toMatchObject({ code: "InvalidProject" });
  rmSync(join(source, "alias"));
  const journal = join(source, ".oxitone-source-save/journal.json");
  mkdirSync(join(source, ".oxitone-source-save"));
  writeFileSync(journal, '{"version":93}');
  await expect(packProject(source, output + ".oxi")).rejects.toMatchObject({ code: "SourceChanged" });
  expect(readFileSync(journal, "utf8")).toBe('{"version":93}');
  mkdirSync(output);
  await expect(unpackProject(archive, output)).rejects.toMatchObject({ code: "InvalidProject" });
  expect(readdirSync(output)).toEqual([]);
});

function forgedArchive(data: Buffer, mutate: (index: Buffer) => void = () => {}) {
  const index = encodeIndex([
    { path: "oxitone.json", kind: "file", bytes: 2 },
    { path: "song.ts", kind: "file", bytes: 3 },
    { path: "take.ts", kind: "file", bytes: 0 },
  ]);
  mutate(index);
  const bytes = Buffer.concat([index, deflateSync(data)]);
  return Buffer.concat([bytes, createHash("sha256").update(bytes).digest()]);
}

it("bounds declared and inflated sizes and rejects nonportable names even with a valid checksum", async () => {
  for (const bytes of [
    forgedArchive(Buffer.alloc(100_000)),
    forgedArchive(Buffer.alloc(2)),
    forgedArchive(Buffer.alloc(5), (index) => index.writeBigUInt64LE(BigInt(MAX_DATA + 1), 16)),
    forgedArchive(Buffer.alloc(5), (index) => index.writeUInt32LE(0xffffffff, 12)),
    ...["../boom", "/escape", "SONG.ts", "a\\b.txt", "c:/file", "a\0b.txt"].map((name) =>
      forgedArchive(Buffer.alloc(5), (index) => index.write(name, index.indexOf("take.ts"))),
    ),
  ]) {
    writeFileSync(archive, bytes);
    await expect(unpackProject(archive, output)).rejects.toMatchObject({
      code: expect.stringMatching(/InvalidProject|BudgetExceeded/),
    });
    expect(existsSync(output)).toBe(false);
    expect(existsSync(join(root, "boom"))).toBe(false);
    expect(readdirSync(root).some((item) => item.startsWith(".oxitone-archive-"))).toBe(false);
  }
});

it("keeps corrupt and future versions untouched without publishing a partial tree", async () => {
  await packProject(source);
  await expect(unpackProject(archive, output + ".OXI")).rejects.toMatchObject({ code: "InvalidProject" });
  const valid = readFileSync(archive);
  const future = Buffer.from(valid);
  future.write("OXI2");
  for (const [bytes, code] of [
    [future, "ProtocolVersionUnsupported"],
    [valid.subarray(0, -1), "InvalidProject"],
    [Buffer.concat([valid, Buffer.from("junk")]), "InvalidProject"],
  ] as const) {
    writeFileSync(archive, bytes);
    await expect(unpackProject(archive, output)).rejects.toMatchObject({ code });
    expect(readFileSync(archive).equals(bytes)).toBe(true);
    expect(existsSync(output)).toBe(false);
  }
  writeFileSync(join(source, "oxitone.json"), '{"formatVersion":2}');
  await expect(packProject(source, output + ".oxi")).rejects.toMatchObject({ code: "ProtocolVersionUnsupported" });
});
