import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import prettier from "prettier";
import { afterEach, expect, it } from "vitest";
import { chord, effect, Project } from "@oxitone/core";
import { createEngine, dispose, renderWav } from "@oxitone/native";
import { effectPluginIds, visualizerPluginIds } from "@oxitone/protocol";
import { ProjectDocument } from "../../src/source/index.js";

const cleanups: (() => Promise<unknown>)[] = [];
afterEach(async () => {
  while (cleanups.length > 0) await cleanups.pop()!();
});

async function createWorkspace() {
  const root = await mkdtemp(join(tmpdir(), "oxitone-visualizers-"));
  cleanups.push(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  for (const pkg of ["core", "protocol"]) {
    await symlink(
      fileURLToPath(new URL(`../../../${pkg}`, import.meta.url)),
      join(root, "node_modules/@oxitone", pkg),
      "dir",
    );
  }
  return root;
}

function offlineRender(snapshot: NonNullable<ProjectDocument["frame"]>["snapshot"], root: string, wavPath: string) {
  const engine = createEngine({ audioBackend: "simulated" });
  try {
    renderWav(engine, snapshot, { path: wavPath, assetBaseDir: root, tailSeconds: 0 });
  } finally {
    dispose(engine);
  }
}

it("keeps visualizers DAW-only in SDK while supporting DAW authoring, reordering, undo/redo, persistence, and passthrough WAV parity", async () => {
  expect(() => effect("spectrum" as never)).toThrow();
  expect(Object.keys(effectPluginIds)).toHaveLength(40);
  expect(Object.keys(visualizerPluginIds)).toHaveLength(5);

  const baselineProject = new Project({ seed: 37 });
  const baseCh = baselineProject.addChannel({ name: "Lead", effectChain: [effect("delay", { feedback: 0.25 })] });
  baselineProject.addMixerChannel({ name: "Bus" });
  baselineProject.addTrack("Main").use(baseCh).pattern(chord(60, "major")).at({ bar: 1 });
  const baseSnapshot = baselineProject.snapshot();

  const root = await createWorkspace();
  const entry = join(root, "song.ts");
  await writeFile(
    entry,
    await prettier.format(
      `import { Project, chord, effect } from "@oxitone/core";
const project = new Project({ seed: 37 });
const lead = project.addChannel({ name: "Lead", effectChain: [effect("delay", { feedback: 0.25 })] });
const bus = project.addMixerChannel({ name: "Bus" });
project.addTrack("Main").use(lead).pattern(chord(60, "major")).at({ bar: 1 });
export { bus };
export default project;
`,
      { filepath: entry },
    ),
  );

  let doc = await ProjectDocument.open({ entry, projectRoot: root });
  cleanups.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");

  const visualizers = doc.view.plugins.filter((p) => p.kind === "visualizer");
  expect(visualizers.map((p) => p.pluginId)).toEqual(Object.values(visualizerPluginIds));
  expect(doc.view.plugins.filter((p) => p.source === "builtin")).toHaveLength(52);

  const channelId = doc.frame!.snapshot.channels[0]!.id;
  const busId = doc.frame!.snapshot.mixerChannels[0]!.id;
  const spectrumEntry = visualizers.find((p) => p.pluginId === "oxitone.spectrum")!;
  await expect(
    doc.assignPlugin(doc.view.revision, { plugin: spectrumEntry.handle, owner: channelId, target: "instrument" }),
  ).rejects.toMatchObject({ code: "EditScopeConflict" });

  for (const id of ["oxitone.spectrum", "oxitone.oscilloscope", "oxitone.vectorscope"] as const) {
    const entryPlugin = visualizers.find((p) => p.pluginId === id)!;
    await doc.assignPlugin(doc.view.revision, {
      plugin: entryPlugin.handle,
      owner: channelId,
      target: "channelInsert",
    });
  }
  for (const id of ["oxitone.spectrogram", "oxitone.loudness"] as const) {
    const entryPlugin = visualizers.find((p) => p.pluginId === id)!;
    await doc.assignPlugin(doc.view.revision, { plugin: entryPlugin.handle, owner: busId, target: "busInsert" });
  }

  expect(doc.frame!.snapshot.channels[0]!.effectChain.map((e) => e.pluginId)).toEqual([
    "oxitone.delay",
    "oxitone.spectrum",
    "oxitone.oscilloscope",
    "oxitone.vectorscope",
  ]);
  expect(doc.frame!.snapshot.mixerChannels[0]!.inserts.map((e) => e.pluginId)).toEqual([
    "oxitone.spectrogram",
    "oxitone.loudness",
  ]);

  const spectrumInstance = doc.frame!.snapshot.channels[0]!.effectChain[1]!.instanceId!;
  const configSite = doc.view.configurationSites.find((s) => s.usages.some((u) => u.handle === spectrumInstance))!;
  await doc.editConfiguration(
    doc.view.revision,
    configSite.handle,
    { kind: "parameters", values: { floorDb: -72, peakHold: 0 } },
    spectrumInstance,
  );
  expect(doc.frame!.snapshot.channels[0]!.effectChain[1]!.parameters).toMatchObject({ floorDb: -72, peakHold: 0 });

  const orderSite = doc.view.effectOwnerSites!.find((s) => s.owner === channelId)!;
  const chainOrder = doc.frame!.snapshot.channels[0]!.effectChain.map((e) => e.instanceId!);
  await doc.editEffectOrder(doc.view.revision, orderSite.handle, channelId, [...chainOrder].reverse());
  expect(doc.frame!.snapshot.channels[0]!.effectChain.map((e) => e.pluginId)).toEqual([
    "oxitone.vectorscope",
    "oxitone.oscilloscope",
    "oxitone.spectrum",
    "oxitone.delay",
  ]);

  await doc.undo(doc.view.revision);
  expect(doc.frame!.snapshot.channels[0]!.effectChain.map((e) => e.pluginId)).toEqual([
    "oxitone.delay",
    "oxitone.spectrum",
    "oxitone.oscilloscope",
    "oxitone.vectorscope",
  ]);
  await doc.redo(doc.view.revision);
  expect(doc.frame!.snapshot.channels[0]!.effectChain.map((e) => e.pluginId)).toEqual([
    "oxitone.vectorscope",
    "oxitone.oscilloscope",
    "oxitone.spectrum",
    "oxitone.delay",
  ]);

  await doc.save(doc.view.revision);
  const saved = await readFile(entry, "utf8");
  const config = await prettier.resolveConfig(entry);
  expect(await prettier.check(saved, { ...(config ?? {}), filepath: entry })).toBe(true);
  expect(saved).not.toMatch(/instanceId|ins_[a-f0-9]|__oxitone/);

  const wavBase = join(root, "base.wav");
  const wavVis = join(root, "vis.wav");
  offlineRender(baseSnapshot, root, wavBase);
  doc.close();
  doc = await ProjectDocument.open({ entry, projectRoot: root });
  cleanups.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  expect(doc.frame!.snapshot.channels[0]!.effectChain[2]!.parameters).toMatchObject({ floorDb: -72, peakHold: 0 });
  offlineRender(doc.frame!.snapshot, root, wavVis);
  expect(await readFile(wavVis)).toEqual(await readFile(wavBase));
}, 60_000);
