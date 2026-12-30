import { link, mkdir, mkdtemp, readFile, rename, rm, symlink, truncate, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { documentViewSchema } from "@oxitone/protocol";
import { afterEach, expect, it, vi } from "vitest";
import { createProject } from "../../src/project-cmd/init.js";
import { ProjectDocument } from "../../src/source/index.js";
import { watchProjectDocument } from "../../src/source/document/document-watch.js";

const cleanup: (() => void | Promise<void>)[] = [];
afterEach(async () => {
  for (const close of cleanup.splice(0).reverse()) await close();
});

async function fixture(watch = false) {
  const root = await mkdtemp(join(tmpdir(), "oxitone-source-discovery-"));
  cleanup.push(() => rm(root, { recursive: true, force: true }));
  await createProject(root);
  const manifest = join(root, "oxitone.json");
  const layout = JSON.parse(await readFile(manifest, "utf8"));
  await writeFile(manifest, JSON.stringify({ ...layout, exclude: ["src/ignored"] }));
  const doc = await ProjectDocument.open({ entry: root });
  cleanup.push(() => doc.close());
  const src = join(root, "src");
  const entry = join(src, "song.ts");
  const errors: unknown[] = [];
  if (watch) cleanup.push(watchProjectDocument(doc, entry, (error) => errors.push(error)));
  const pitch = () => doc.frame?.snapshot.patterns[0]?.notes[0]?.pitch;
  const file = (path: string) => doc.view.files.find((item) => item.path === path)?.text;
  expect(doc.view.status).toBe("ready");
  expect(pitch()).toBe(60);
  return { root, doc, src, entry, errors, file, pitch };
}

const poll = { interval: 30, timeout: 8000 };

it("locates an invalid draft in its actual module and recovers without losing the last good song", async () => {
  const { doc, src, entry, file, pitch } = await fixture();
  const path = join(src, "my beat 鼓.ts");
  const helper = "export const first = 66;\n";
  await doc.createFile(doc.view.revision, path, helper);
  const body = file(entry)!.replace("pitch: 60", "pitch: first");
  await doc.changeCode(doc.view.revision, entry, 'import { first } from "./my beat 鼓.js";\n' + body);
  expect(pitch()).toBe(66);
  const accepted = doc.view.acceptedRevision;
  const line = "export const first = /* 🎵 */ ;";
  const draft = "// 鼓点\r\n" + line + "\r\n";
  const invalid = documentViewSchema.parse(await doc.changeCode(doc.view.revision, path, draft));
  expect(invalid.status).toBe("invalid");
  expect(invalid.diagnostic).toEqual({
    code: "DraftInvalid",
    message: "Expression expected.",
    location: { file: path, line: 2, column: line.indexOf(";") + 1 },
  });
  expect(invalid.acceptedRevision).toBe(accepted);
  expect(pitch()).toBe(66);
  await expect(doc.save(invalid.revision)).rejects.toThrow();
  expect(file(path)).toBe(draft);
  const ready = await doc.changeCode(doc.view.revision, path, helper.replace("66", "67"));
  expect(ready.status).toBe("ready");
  expect(ready.diagnostic).toBeUndefined();
  expect(pitch()).toBe(67);
});

it("recovers a missing import when an editor atomically adds a source inside a new directory", async () => {
  const { doc, src, entry, errors, file, pitch } = await fixture(true);
  const parts = join(src, "parts");
  const helper = join(parts, "voice.mts");
  await mkdir(parts);
  await vi.waitFor(() => expect(doc.sourceDirectories.has(parts)).toBe(true), poll);
  expect(doc.view.revision).toBe(0);
  const body = file(entry)!.replace("pitch: 60", "pitch: first");
  await writeFile(entry, 'import { first } from "./parts/voice.mjs";\n' + body);
  await vi.waitFor(() => expect(doc.view.status).toBe("invalid"), poll);
  expect(pitch()).toBe(60);
  const source = "export const first = 72;\n";
  await writeFile(helper + ".tmp", source);
  await rename(helper + ".tmp", helper);
  await vi.waitFor(() => {
    expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
    expect(file(helper)).toBe(source);
    expect(pitch()).toBe(72);
  }, poll);
  expect(doc.view.modified).toBe(false);
  const edit = source.replace("72", "67");
  await doc.changeCode(doc.view.revision, helper, edit);
  expect(pitch()).toBe(67);
  expect(await readFile(helper, "utf8")).toBe(source);
  await doc.save(doc.view.revision);
  expect(await readFile(helper, "utf8")).toBe(edit);
  const saved = doc.view.revision;
  await doc.synchronizeDisk();
  expect(doc.view.revision).toBe(saved);
  expect(errors).toEqual([]);
});

it("external additions respect manifest exclusions, package boundaries, aliases and generated paths", async () => {
  const { doc, root, src, entry } = await fixture();
  for (const dir of ["ignored", "dist", "Build", "node_modules", "other"]) {
    await mkdir(join(src, dir));
    await writeFile(join(src, dir, "other.ts"), "export {};\n");
  }
  await writeFile(join(src, "other/package.json"), "{}");
  const outside = join(root, "elsewhere.ts");
  await writeFile(outside, "export {};\n");
  await symlink(outside, join(src, "outside.ts"));
  await symlink(entry, join(src, "alias.ts"));
  await link(outside, join(src, "hardlink.ts"));
  await writeFile(join(src, "decl.d.ts"), "export {};\n");
  const added = join(src, "good.ts");
  await writeFile(added, "export {};\n");
  const result = await doc.synchronizeDisk();
  expect(result.files.map((item) => item.path).sort()).toEqual([entry, join(root, "oxitone.json"), added].sort());
  expect([...doc.sourceDirectories.keys()]).toEqual([src]);
  expect(result.status).toBe("ready");
  expect(result.modified).toBe(false);
});

it("keeps both versions when another editor creates a draft module on disk", async () => {
  const { doc, src, file, errors } = await fixture(true);
  const helper = join(src, "beat.ts");
  const draft = "export const bpm = 110;\n";
  const external = draft.replace("110", "140");
  await doc.createFile(0, helper, draft);
  await writeFile(helper, external);
  await vi.waitFor(() => expect(doc.view.status).toBe("conflict"), poll);
  expect(doc.view.conflicts[0]).toMatchObject({ path: helper, baseline: "", disk: external });
  expect(file(helper)).toBe(draft);
  await expect(doc.save(doc.view.revision)).rejects.toThrow();
  expect(await readFile(helper, "utf8")).toBe(external);
  await doc.resolveDiskConflict(doc.view.revision, helper, doc.view.conflicts[0]!.diskHash, "keep-draft");
  await doc.save(doc.view.revision);
  expect(await readFile(helper, "utf8")).toBe(draft);
  expect(errors).toEqual([]);
});

it("adopts a batch of new modules together only after every file is within budget", async () => {
  const { doc, src, file, pitch } = await fixture();
  const dir = join(src, "new");
  const first = join(dir, "first.ts");
  const last = join(dir, "last.ts");
  await mkdir(dir);
  await writeFile(first, "export const a = 1;");
  await writeFile(last, "");
  await truncate(last, 8 * 1024 * 1024 + 1);
  await expect(doc.synchronizeDisk()).rejects.toMatchObject({ code: "BudgetExceeded" });
  expect(doc.view).toMatchObject({ status: "ready", revision: 0, modified: false });
  expect(doc.sourceDirectories.has(dir)).toBe(false);
  expect(file(first)).toBeUndefined();
  expect(pitch()).toBe(60);
  await writeFile(last, "export const b = 2;");
  await doc.synchronizeDisk();
  expect(doc.view).toMatchObject({ status: "ready", revision: 1, modified: false });
  expect(doc.sourceDirectories.has(dir)).toBe(true);
  expect(file(first)).toBe("export const a = 1;");
  expect(file(last)).toBe("export const b = 2;");
});
