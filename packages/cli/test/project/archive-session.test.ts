import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, symlinkSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, expect, it } from "vitest";
import { ProjectDocument, unpackProject } from "../../src/source/index.js";
import { DocumentDispatcher } from "../../src/source/document/document-dispatch.js";

const cli = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
let cwd: string;
let entry: string;
const documents: ProjectDocument[] = [];

function run(...args: string[]) {
  return execFileSync(process.execPath, [cli, ...args], { cwd, encoding: "utf8" });
}
const open = async (path = entry) => {
  const document = await ProjectDocument.open({ entry: path });
  documents.push(document);
  expect(document.view.status, document.view.diagnostic?.message).toBe("ready");
  return document;
};

beforeEach(() => {
  cwd = mkdtempSync(join(tmpdir(), "oxi-document-"));
  entry = join(cwd, "Kai's 歌.oxi");
  run("init", entry);
});
afterEach(() => {
  for (const document of documents.splice(0)) document.close();
  rmSync(cwd, { recursive: true, force: true });
});

it("creates and renders a standalone .oxi, and unpacks and repacks it from either CLI argument style", () => {
  expect(JSON.parse(run("project", "check", entry, "--json"))).toMatchObject({
    ok: true,
    kind: "archive",
    path: entry,
  });
  expect(JSON.parse(run("render", entry, "song.wav")).files[0].peakDbfs).toBeGreaterThan(-50);
  expect(JSON.parse(run("export-midi", entry, "song.mid")).diagnostics.noteTrackCount).toBe(1);
  run("unpack", entry, "-o", "src tree");
  run("pack", "src tree", "copy.oxi");
  expect(readFileSync(join(cwd, "copy.oxi")).equals(readFileSync(entry))).toBe(true);
  expect(() => run("init", entry)).toThrow();
  expect(() => run("render", entry, entry)).toThrow();
  expect(() => run("export-midi", entry, "copy.oxi")).toThrow();
  symlinkSync(entry, join(cwd, "alias.wav"));
  expect(() => run("render", entry, "alias.wav")).toThrow();
  expect(readFileSync(join(cwd, "copy.oxi")).equals(readFileSync(entry))).toBe(true);
}, 90_000);

it("persists accepted edits, Undo/Redo, new modules and asset bytes and discards unsaved edits", async () => {
  const document = await open();
  const working = document.view.projectRoot;
  expect(document.view.archivePath).toBe(entry);
  await document.configure(0, { kind: "tempo", bpm: 136 });
  await document.undo(1);
  await document.redo(2);
  await document.createFile(3, "src/part.ts", "export const part = 8;\n");
  writeFileSync(join(working, "sample.wav"), Buffer.from([10, 0, 255]));
  const alias = join(cwd, "aliased");
  symlinkSync(working, alias);
  for (const root of [alias, working]) {
    await expect(document.save(4, join(root, "sub", "lost.oxi"))).rejects.toMatchObject({ code: "InvalidProject" });
    expect(existsSync(join(root, "sub"))).toBe(false);
  }
  const saved = await document.save(4);
  expect(saved).toMatchObject({ modified: false, savedRevision: 4 });
  await document.configure(4, { kind: "tempo", bpm: 173 });
  document.close();
  expect(existsSync(working)).toBe(false);
  const reopened = await open();
  expect(reopened.view.files.find((file) => file.path.endsWith("part.ts"))?.text).toContain("part = 8");
  expect(reopened.view.files.find((file) => file.path.endsWith("song.ts"))?.text).toContain("136");
  expect(readFileSync(join(reopened.view.projectRoot, "sample.wav"))).toEqual(Buffer.from([10, 0, 255]));
}, 90_000);

it("protects external saves and can rescue the current draft to a new file without changing its baseline", async () => {
  const first = await open();
  const second = await open();
  await first.configure(0, { kind: "tempo", bpm: 150 });
  await second.configure(0, { kind: "tempo", bpm: 160 });
  await first.save(1);
  const published = readFileSync(entry);
  await expect(second.save(1)).rejects.toMatchObject({ code: "SourceChanged" });
  expect(second.view).toMatchObject({ savedRevision: 0, modified: true, saving: false });
  expect(readFileSync(entry)).toEqual(published);
  const copy = join(cwd, "take 2.oxi");
  const dispatcher = new DocumentDispatcher(second);
  const response = await dispatcher.submit({
    documentProtocolVersion: "2.0",
    sessionId: second.sessionId,
    requestId: "stream/test/1",
    baseRevision: 1,
    operation: { kind: "saveCopy", path: copy },
  });
  expect(response.accepted, response.error?.message).toBe(true);
  expect(second.view.modified).toBe(true);
  const recovered = await unpackProject(copy);
  expect(readFileSync(join(recovered, "src/song.ts"), "utf8")).toContain("160");
  expect(readFileSync(entry)).toEqual(published);
  await expect(second.save(1)).rejects.toMatchObject({ code: "SourceChanged" });
}, 90_000);

it("copies unsaved source buffers and rejects invalid drafts without saving the directory", async () => {
  const directory = await unpackProject(entry);
  const doc = await open(directory);
  const file = doc.view.entry!;
  const original = readFileSync(file, "utf8");
  const copy = join(cwd, "alt.oxi");
  await doc.changeCode(0, file, original.replace("120", "144"));
  await doc.createFile(1, "src/alt.ts", "export const alt = true;\n");
  await doc.save(2, copy);
  expect(doc.view.modified).toBe(true);
  expect(readFileSync(file, "utf8")).toBe(original);
  expect(existsSync(join(directory, "src/alt.ts"))).toBe(false);
  const unpacked = await unpackProject(copy);
  expect(readFileSync(join(unpacked, "src/song.ts"), "utf8")).toContain("144");
  expect(existsSync(join(unpacked, "src/alt.ts"))).toBe(true);
  await doc.changeCode(2, file, "export default !!!");
  await expect(doc.save(3, join(cwd, "broken.oxi"))).rejects.toMatchObject({ code: "DraftInvalid" });
}, 90_000);

it("copies only the local imports, drafts and used samples of a loose song", async () => {
  const folder = join(cwd, "Loose songs");
  mkdirSync(folder);
  const loose = join(folder, "sketch.ts");
  const source = readFileSync(join(await unpackProject(entry), "src/song.ts"), "utf8");
  writeFileSync(loose, 'import { tempo } from "./settings";\n' + source.replace("setTempo(120)", "setTempo(tempo)"));
  writeFileSync(join(folder, "settings.ts"), "export const tempo = 126;\n");
  writeFileSync(join(folder, "other.ts"), "export const unrelated = true;\n");
  writeFileSync(join(folder, "private.txt"), "unrelated");
  const doc = await open(loose);
  const path = join(cwd, "raw.wav");
  run("render", entry, path);
  await doc.sampleDrop(0, {
    source: { kind: "file", path },
    destination: { kind: "arrangement", track: 0, startBeat: 4 },
  });
  const sample = doc.frame!.snapshot.samples[0]!.assetUri;
  await doc.createFile(1, "extras.ts", "export const extra = 42;\n");
  const copy = join(cwd, "sketch.oxi");
  await doc.save(2, copy);
  expect(doc.view.modified).toBe(true);
  expect(existsSync(join(folder, "oxitone.json"))).toBe(false);
  const opened = await open(copy);
  const root = opened.view.projectRoot;
  expect(opened.view.entry).toBe(join(root, "sketch.ts"));
  expect(opened.frame!.snapshot.sampleClips).toHaveLength(1);
  for (const name of ["settings.ts", "sketch.ts", "extras.ts", "oxitone.json", sample])
    expect(existsSync(join(root, name)), name).toBe(true);
  for (const name of ["other.ts", "private.txt"]) expect(existsSync(join(root, name)), name).toBe(false);
  // The recipient has neither the source directory nor the WAV that was dropped there.
  doc.close();
  rmSync(folder, { recursive: true });
  rmSync(path);
  const bundled = JSON.parse(run("render", copy, "received.wav"));
  expect(bundled.files[0].durationSeconds).toBeGreaterThan(3);
  run("render", join(root, "sketch.ts"), "unpacked.wav");
  expect(readFileSync(join(cwd, "received.wav")).equals(readFileSync(join(cwd, "unpacked.wav")))).toBe(true);
}, 120_000);

it("keeps the active secondary entry when copying a multi-song source project", async () => {
  const root = await unpackProject(entry);
  const alternate = join(root, "src/second.ts");
  writeFileSync(alternate, readFileSync(join(root, "src/song.ts"), "utf8").replace("120", "134"));
  const doc = await open(alternate);
  const copy = join(cwd, "second.oxi");
  await doc.save(0, copy);
  const opened = await open(copy);
  expect(opened.view.entry).toBe(join(opened.view.projectRoot, "src/second.ts"));
  expect(JSON.parse(readFileSync(join(root, "oxitone.json"), "utf8")).entry).toBe("src/song.ts");
}, 90_000);
