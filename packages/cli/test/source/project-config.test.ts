import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, expect, it } from "vitest";
import { ProjectDocument, resolveSourceProject } from "../../src/source/index.js";

const cleanup: (() => Promise<void>)[] = [];
afterEach(async () => {
  for (const close of cleanup.splice(0).reverse()) await close();
});

async function createManifestProject() {
  const root = await mkdtemp(join(tmpdir(), "oxitone-manifest-project-"));
  cleanup.push(() => rm(root, { force: true, recursive: true }));
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(
    fileURLToPath(new URL("../../../core", import.meta.url)),
    join(root, "node_modules/@oxitone/core"),
    "dir",
  );
  await mkdir(join(root, "src/export"), { recursive: true });
  await writeFile(join(root, "package.json"), JSON.stringify({ name: "demo-song", version: "1.0.0", type: "module" }));
  await writeFile(
    join(root, "oxitone.json"),
    JSON.stringify({
      formatVersion: 1,
      entry: "src/song.ts",
      sourceRoots: ["src"],
      exclude: ["src/export"],
    }),
  );
  await writeFile(
    join(root, "src/song.ts"),
    "import { Project } from '@oxitone/core';\nexport default function createProject() {\n  const p = new Project({ name: 'Manifest Song' });\n  p.setTempo(128);\n  return p;\n}\n",
  );
  await writeFile(join(root, "src/export/render.ts"), "export const offlineOnly = true;\n");
  return root;
}

it("resolves oxitone.json from directory, manifest path, or nested entry while excluding export scripts", async () => {
  const root = await createManifestProject();
  const byDir = await resolveSourceProject(root);
  const byManifest = await resolveSourceProject(join(root, "oxitone.json"));
  const byEntry = await resolveSourceProject(join(root, "src/song.ts"));
  for (const resolved of [byDir, byManifest, byEntry]) {
    expect(resolved.projectRoot).toBe(root);
    expect(resolved.entry).toBe(join(root, "src/song.ts"));
    expect(resolved.sourceRoots).toEqual([join(root, "src")]);
    expect(resolved.exclude).toEqual([join(root, "src/export")]);
  }

  const doc = await ProjectDocument.open({ entry: root });
  cleanup.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  expect(doc.view.projectRoot).toBe(root);
  expect(doc.view.entry).toBe(join(root, "src/song.ts"));
  expect(doc.view.files.map((file) => file.path)).toEqual([join(root, "src/song.ts"), join(root, "oxitone.json")]);

  await expect(
    doc.createFile(doc.view.revision, "src/export/forbidden.ts", "export const x = 1;\n"),
  ).rejects.toMatchObject({
    code: "EditNotRepresentable",
  });
  await doc.createFile(doc.view.revision, "src/part.ts", "export const part = 1;\n");
  await doc.save(doc.view.revision);
  expect(await readFile(join(root, "src/part.ts"), "utf8")).toBe("export const part = 1;\n");
});

it("does not save a manifest that reopens against another entry or a different ownership boundary", async () => {
  const root = await createManifestProject();
  const path = join(root, "oxitone.json");
  const text = await readFile(path, "utf8");
  const document = await ProjectDocument.open({ entry: root });
  cleanup.push(async () => document.close());
  for (const change of [{ entry: "src/elsewhere.ts" }, { exclude: [] }, { sourceRoots: ["other"] }]) {
    const original = document.frame;
    const draft = JSON.stringify({ ...JSON.parse(text), ...change });
    const view = await document.changeCode(document.view.revision, path, draft);
    expect(view.status).toBe("invalid");
    expect(view.diagnostic?.code).toBe("EditScopeConflict");
    expect(document.frame).toEqual(original);
    await expect(document.save(view.revision)).rejects.toMatchObject({ code: "DraftInvalid" });
    expect(await readFile(path, "utf8")).toBe(text);
    expect((await document.undo(view.revision)).status).toBe("ready");
  }
});

it("rejects unsupported oxitone.json formatVersion and escaping paths without modifying disk", async () => {
  const root = await mkdtemp(join(tmpdir(), "oxitone-bad-manifest-"));
  cleanup.push(() => rm(root, { force: true, recursive: true }));
  const badVersion = JSON.stringify({ formatVersion: 99, entry: "src/song.ts" });
  const manifest = join(root, "oxitone.json");
  await writeFile(manifest, badVersion);
  await expect(resolveSourceProject(root)).rejects.toMatchObject({ code: "ProtocolVersionUnsupported" });
  expect(await readFile(manifest, "utf8")).toBe(badVersion);

  await writeFile(manifest, JSON.stringify({ formatVersion: 1, entry: "../outside.ts" }));
  await expect(resolveSourceProject(root)).rejects.toMatchObject({ code: "InvalidProject" });
});
