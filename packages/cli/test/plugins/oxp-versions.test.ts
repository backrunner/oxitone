import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, readdir, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { currentTargetId, packOxp } from "@oxitone/oxp";
import { oxpPluginSpecSchema } from "@oxitone/protocol";
import { runOxpCommand } from "../../src/oxp.js";
import { ProjectDocument } from "../../src/source/index.js";

const repo = fileURLToPath(new URL("../../../../", import.meta.url));
const id = "fixture.gain";
let root: string;
let releases: string;

/** A release that plays its input at `scale`, so each version has its own sound. */
async function release(version: string, scale: string) {
  const library = join(releases, `gain-${version}`);
  await promisify(execFile)("cc", [
    "-std=c11",
    "-shared",
    "-fPIC",
    "-O2",
    "-I",
    join(repo, "include"),
    `-DFIXTURE_VERSION="${version}"`,
    `-DFIXTURE_SCALE=${scale}`,
    join(repo, "crates/render/tests/fixtures/gain.c"),
    "-o",
    library,
  ]);
  const manifest = JSON.parse(await readFile(join(repo, "crates/render/tests/fixtures/gain.json"), "utf8"));
  return packOxp({
    outputPath: join(releases, version, "gain.oxp"),
    plugin: oxpPluginSpecSchema.parse({ ...manifest, pluginVersion: version, displayName: "Gain", vendor: "Oxitone" }),
    targets: [{ target: currentTargetId(), filePath: library }],
  });
}

beforeEach(async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-oxp-versions-"));
  root = join(dir, "song");
  releases = join(dir, "releases");
  await mkdir(join(root, "src"), { recursive: true });
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await mkdir(releases);
  await symlink(join(repo, "packages/core"), join(root, "node_modules/@oxitone/core"), "dir");
  vi.stubEnv("OXITONE_PLUGINS_DIR", join(dir, "global"));
  vi.spyOn(console, "log").mockImplementation(() => undefined);
  await writeFile(join(root, "package.json"), JSON.stringify({ name: "versions", type: "module" }));
  await writeFile(
    join(root, "oxitone.json"),
    JSON.stringify({ formatVersion: 1, entry: "src/song.ts", sourceRoots: ["src"], plugins: { policy: "any" } }),
  );
  await writeFile(
    join(root, "src/song.ts"),
    [
      "import { Pattern, Project, wavetable } from '@oxitone/core';",
      "export default function createProject() {",
      "  const project = new Project({ name: 'Versions', seed: 3 });",
      "  const notes = [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }];",
      "  const bass = project.addChannel({ name: 'Bass', instrument: wavetable({ level: 0.5 }) });",
      "  project.addTrack('Bass').use(bass).add(new Pattern({ lengthBeats: 4, notes })).at({ bar: 1 });",
      "  const lead = project.addChannel({ name: 'Lead', instrument: wavetable({ level: 0.5 }) });",
      "  project.addTrack('Lead').use(lead).add(new Pattern({ lengthBeats: 4, notes })).at({ bar: 1 });",
      "  return project;",
      "}",
      "",
    ].join("\n"),
  );
});
afterEach(async () => {
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
  await rm(join(root, ".."), { recursive: true, force: true });
});

const text = (doc: ProjectDocument, file: string) => doc.view.files.find((f) => f.path === join(root, file))!.text;
const locks = (manifest: string) => JSON.parse(manifest).plugins.dependencies[id];
const effects = (doc: ProjectDocument) =>
  doc.frame!.snapshot.channels.map((channel) => channel.effectChain.map((effect) => effect.pluginVersion));

async function open() {
  const doc = await ProjectDocument.open({ entry: root });
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  return doc;
}

it("installs releases side by side and uses a different one on each channel", async () => {
  const first = await release("1.0.0", "1.0f");
  const second = await release("2.0.0", "0.5f");
  await runOxpCommand(["install", first.outputPath, "--project", root]);
  await runOxpCommand(["install", second.outputPath, "--project", root]);
  // Both releases are called gain.oxp. Neither file nor lock replaces the other.
  expect((await readdir(join(root, "plugins"))).sort()).toEqual([`${id}@2.0.0.oxp`, "gain.oxp"]);
  const firstLock = { version: "^1.0.0", scope: "project", sha256: first.oxpSha256 };
  const secondLock = { version: "^2.0.0", scope: "project", sha256: second.oxpSha256 };
  expect(locks(await readFile(join(root, "oxitone.json"), "utf8"))).toEqual([firstLock, secondLock]);
  await runOxpCommand(["typegen", "--project", root]);
  const types = await readFile(join(root, ".oxitone/plugins.d.ts"), "utf8");
  expect(types).toContain('"fixture.gain@1.0.0"');
  expect(types).toContain('"fixture.gain@2.0.0"');

  let doc = await open();
  try {
    const entry = (version: string) =>
      doc.view.plugins.find((plugin) => plugin.pluginId === id && plugin.pluginVersion === version)!;
    expect([entry("1.0.0").availability, entry("2.0.0").availability]).toEqual(["available", "available"]);
    const [bass, lead] = doc.frame!.snapshot.channels.map((channel) => channel.id);
    await doc.assignPlugin(doc.view.revision, {
      plugin: entry("1.0.0").handle,
      owner: bass!,
      target: "channelInsert",
    });
    await doc.assignPlugin(doc.view.revision, {
      plugin: entry("2.0.0").handle,
      owner: lead!,
      target: "channelInsert",
    });
    expect(effects(doc)).toEqual([["1.0.0"], ["2.0.0"]]);
    expect(doc.frame!.oxpPlugins).toHaveLength(2);
    await doc.save(doc.view.revision);
    doc.close();

    doc = await open();
    expect(effects(doc)).toEqual([["1.0.0"], ["2.0.0"]]);
    expect(locks(text(doc, "oxitone.json"))).toEqual([firstLock, secondLock]);

    // Moving the last part off 1.0.0 keeps its settings and drops the lock nothing uses.
    const owner = doc.frame!.snapshot.channels[0]!;
    await doc.configure(doc.view.revision, {
      kind: "pluginParameters",
      owner: "channel",
      index: 0,
      slot: 0,
      parameters: { gain: 0.4 },
    });
    await doc.assignPlugin(doc.view.revision, {
      plugin: entry("2.0.0").handle,
      owner: owner.id,
      target: "channelInsert",
      instance: owner.effectChain[0]!.instanceId!,
    });
    expect(effects(doc)).toEqual([["2.0.0"], ["2.0.0"]]);
    expect(doc.frame!.snapshot.channels[0]!.effectChain[0]!.parameters).toEqual({ gain: 0.4 });
    expect(locks(text(doc, "oxitone.json"))).toEqual(secondLock);
    await doc.undo(doc.view.revision);
    expect(effects(doc)).toEqual([["1.0.0"], ["2.0.0"]]);
    expect(locks(text(doc, "oxitone.json"))).toEqual([firstLock, secondLock]);
  } finally {
    doc.close();
  }
}, 60_000);

it("adds a version next to an existing lock from the DAW", async () => {
  const first = await release("1.0.0", "1.0f");
  const second = await release("1.1.0", "0.5f");
  await runOxpCommand(["install", first.outputPath, "--project", root]);
  await runOxpCommand(["install", second.outputPath, "--project", root, "--no-manifest"]);
  const doc = await open();
  try {
    const entry = (version: string) =>
      doc.view.plugins.find((plugin) => plugin.pluginId === id && plugin.pluginVersion === version)!;
    const [bass, lead] = doc.frame!.snapshot.channels.map((channel) => channel.id);
    for (const [version, owner] of [
      ["1.0.0", bass!],
      ["1.1.0", lead!],
    ] as const)
      await doc.assignPlugin(doc.view.revision, { plugin: entry(version).handle, owner, target: "channelInsert" });
    expect(effects(doc)).toEqual([["1.0.0"], ["1.1.0"]]);
    expect(locks(text(doc, "oxitone.json")).map((lock: { sha256: string }) => lock.sha256)).toEqual([
      first.oxpSha256,
      second.oxpSha256,
    ]);
  } finally {
    doc.close();
  }
}, 60_000);
