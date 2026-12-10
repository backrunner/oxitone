import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import prettier from "prettier";
import { afterEach, expect, it } from "vitest";
import { createEngine, dispose, renderWav } from "@oxitone/native";
import { effectPluginIds, type EffectKind } from "@oxitone/protocol";
import { ProjectDocument } from "../../src/source/index.js";

const cleanups: (() => Promise<unknown>)[] = [];
afterEach(async () => {
  while (cleanups.length > 0) await cleanups.pop()!();
});

async function createWorkspace(prefix: string) {
  const root = await mkdtemp(join(tmpdir(), prefix));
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
    renderWav(engine, snapshot, { path: wavPath, assetBaseDir: root });
  } finally {
    dispose(engine);
  }
}

async function verifySaveAndReopen(doc: ProjectDocument, entry: string, root: string) {
  await doc.save(doc.view.revision);
  const saved = await readFile(entry, "utf8");
  const config = await prettier.resolveConfig(entry);
  expect(await prettier.check(saved, { ...(config ?? {}), filepath: entry })).toBe(true);
  const expected = doc.frame!.snapshot;
  const wavBefore = join(root, "before.wav");
  offlineRender(expected, root, wavBefore);
  doc.close();
  const reopened = await ProjectDocument.open({ entry, projectRoot: root });
  cleanups.push(async () => reopened.close());
  expect(reopened.view.status, reopened.view.diagnostic?.message).toBe("ready");
  expect({ ...reopened.frame!.snapshot, revision: "0" }).toEqual({ ...expected, revision: "0" });
  const wavAfter = join(root, "after.wav");
  offlineRender(reopened.frame!.snapshot, root, wavAfter);
  expect(await readFile(wavAfter)).toEqual(await readFile(wavBefore));
  return { saved, wav: await readFile(wavAfter) };
}

it("round-trips DAW parameter edits across ALL 40 built-in effects (continuous, binary, enum, dotted) with WAV parity", async () => {
  const root = await createWorkspace("oxitone-all40-rt-");
  const kinds = Object.keys(effectPluginIds) as EffectKind[];
  expect(kinds).toHaveLength(40);
  const entry = join(root, "song.ts");
  const expr = (k: EffectKind) => `effect("${k}", {})`;
  await writeFile(
    entry,
    await prettier.format(
      `import { Project, chord, effect } from "@oxitone/core";
const project = new Project({ seed: 29 });
const ch0 = project.addChannel({ name: "Lead", effectChain: [${kinds.slice(0, 20).map(expr).join(", ")}] });
const bus0 = project.addMixerChannel({ name: "Bus", inserts: [${kinds.slice(20).map(expr).join(", ")}] });
project.addTrack("Main").use(ch0).pattern(chord(60, "major")).at({ bar: 1 });
export { bus0 };
export default project;
`,
      { filepath: entry },
    ),
  );

  const doc = await ProjectDocument.open({ entry, projectRoot: root });
  cleanups.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");

  // Edit at least one continuous and/or discrete/dotted parameter on EVERY ONE of the 40 effects.
  const edits: Record<string, Record<string, number>> = {
    "oxitone.eq": { "band1.gainDb": 2.5, "band3.freqHz": 3200 },
    "oxitone.clipper": { mode: 0, driveDb: 8 },
    "oxitone.filter": { mode: 1, slope: 1, cutoffHz: 420 },
    "oxitone.phaser": { stages: 1, centerHz: 1100, feedback: 0.4 },
    "oxitone.reverb": { decaySeconds: 1.2, damping: 0.55 },
    "oxitone.compressor": { detector: 1, thresholdDb: -20, lfoShape: 2 },
    "oxitone.delay": { pingPong: 1, stereoOffset: 0.125, saturation: 0.3, modDepth: 0.2 },
    "oxitone.gate": { flip: 1, sidechainHpHz: 200, rangeDb: -18 },
    "oxitone.chorus": { voices: 1, highpassHz: 150, lowpassHz: 11000 },
    "oxitone.saturator": { curve: 1, oversample: 0, driveDb: 9 },
    "oxitone.utility": { gainDb: -1.5, mono: 0, polarity: 1 },
    "oxitone.distortion": { mode: 2, driveDb: 7, bias: -0.2 },
    "oxitone.multiband": { depth: 0.35, lowGainDb: 1.5 },
    "oxitone.nonlinear-filter": { mode: 2, cutoffHz: 1400, driveDb: 5 },
    "oxitone.compactor": { thresholdDb: -22, transient: 0.35 },
    "oxitone.multiband-dynamics": { depth: 0.4, time: 1.5 },
    "oxitone.resonator": { frequencyHz: 261.6, brightness: 0.65 },
    "oxitone.frequency-shifter": { shiftHz: 45, stereoHz: 8 },
    "oxitone.pitch-shifter": { mode: 1, sourceHz: 440, targetHz: 432, shiftHz: -30 },
    "oxitone.flanger": { rateHz: 0.4, feedback: -0.3 },
    "oxitone.convolver": { predelayMs: 12, highpassHz: 140 },
    "oxitone.bitcrush": { mode: 1, driveDb: 6, bits: 12, lowpassHz: 8500 },
    "oxitone.tape": { speed: 0, headBumpDb: 2.5, hfComp: 0.35, crosstalk: 0.05 },
    "oxitone.spreader": { width: 1.25, bassMonoHz: 160 },
    "oxitone.limiter": { ceilingDb: -1.2, lfoShape: 3, lfoDepth: 0.2 },
    "oxitone.transient-shaper": { attackDb: 3.5, sustainDb: -2, clip: 1 },
    "oxitone.maximizer": { thresholdDb: -6, character: 0.4 },
    "oxitone.balance": { channelMode: 1, invertLeft: 1, phaseAmount: 0.3 },
    "oxitone.de-esser": { mode: 1, frequencyHz: 6800, maxReductionDb: 8 },
    "oxitone.auto-pan": { shape: 2, depth: 0.5, bassBypassHz: 180 },
    "oxitone.exciter": { lowDriveDb: 5, highAmount: 0.4, color: -0.25 },
    "oxitone.stereo-imager": { lowWidth: 0.4, highWidth: 1.35, stereoize: 0.25 },
    "oxitone.dynamic-eq": { "band1.dynDb": -4, "band2.thresholdDb": -18, "band4.gainDb": 1.5 },
    "oxitone.multiband-transient": { lowAttackDb: 3, highSustainDb: -2.5, clip: 1 },
    "oxitone.spectral-balancer": { profile: 2, mode: 1, amount: 0.5, delta: 0 },
    "oxitone.bus-compressor": { ratio: 3, autoRelease: 1, parallelMix: 0.75 },
    "oxitone.warmth": { character: 2, driveDb: 6, bodyDb: 2, silk: 0.25 },
    "oxitone.bass-enhancer": { frequencyHz: 100, harmonics: 0.45, subAmount: 0.25 },
    "oxitone.bass-contour": { crossoverHz: 150, punch: 0.35, boostDb: 2.5, listenLow: 0 },
    "oxitone.isolator": { lowHz: 200, highHz: 3000, lowGainDb: 1.5, highKill: 0, highpassHz: 35, lowpassHz: 17000 },
  };
  expect(Object.keys(edits).sort()).toEqual(Object.values(effectPluginIds).sort());

  for (const [pluginId, values] of Object.entries(edits)) {
    const site = doc.view.configurationSites.find((s) => s.scope === "reference" && s.config.pluginId === pluginId)!;
    expect(site, `missing config site for ${pluginId}`).toBeDefined();
    await doc.editConfiguration(doc.view.revision, site.handle, { kind: "parameters", values });
  }

  const { saved } = await verifySaveAndReopen(doc, entry, root);
  expect(saved).not.toMatch(/instanceId|ins_[a-f0-9]|__oxitone/);
}, 120_000);

it("round-trips universal continuous, binary, and multi-discrete automation clips (Code <-> DAW) with WAV parity", async () => {
  const root = await createWorkspace("oxitone-auto-rt-");
  const entry = join(root, "song.ts");
  await writeFile(
    entry,
    await prettier.format(
      `import { Project, chord, effect } from "@oxitone/core";
const project = new Project({ seed: 41 });
const bus0 = project.addMixerChannel({
  name: "Glue",
  inserts: [effect("busCompressor", { thresholdDb: -18, ratio: 4 })],
});
const ch0 = project.addChannel({
  name: "Synth",
  mixerChannel: bus0,
  effectChain: [
    effect("pitchShifter", { semitones: 12, sourceHz: 440, targetHz: 220, shiftHz: 250 }),
    effect("isolator", { lowHz: 350 }),
  ],
});
project.addTrack("Main").use(ch0).pattern(chord(48, "major")).at({ bar: 1 });
export default project;
`,
      { filepath: entry },
    ),
  );

  const doc = await ProjectDocument.open({ entry, projectRoot: root });
  cleanups.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  const baselineWav = join(root, "baseline.wav");
  offlineRender(doc.frame!.snapshot, root, baselineWav);
  const baselineBytes = await readFile(baselineWav);

  const busIndex = doc.view.arrangementOrder!.mixerChannels.indexOf(
    doc.frame!.snapshot.mixerChannels.find((b) => b.name === "Glue")!.id,
  );

  // 1. Multi-discrete 3-state enum: pitch-shifter `mode` (Pitch / Tune Hz / Shift Hz)
  await doc.automateParameter(doc.view.revision, {
    target: { kind: "channelInsert", index: 0, slot: 0, pluginId: "oxitone.pitch-shifter", pluginVersion: "1.0.0" },
    scope: "plugin",
    parameter: "mode",
    value: 0,
    interpolation: "step",
    startBeat: 0,
    durationBeats: 4,
    trackName: "Pitch Mode",
  });
  // 2. Binary toggle: isolator `lowKill` (Off / On)
  await doc.automateParameter(doc.view.revision, {
    target: { kind: "channelInsert", index: 0, slot: 1, pluginId: "oxitone.isolator", pluginVersion: "1.0.0" },
    scope: "plugin",
    parameter: "lowKill",
    value: 0,
    interpolation: "step",
    startBeat: 0,
    durationBeats: 4,
    trackName: "Low Kill",
  });
  // 3. Binary host bypass on isolator
  await doc.automateParameter(doc.view.revision, {
    target: { kind: "channelInsert", index: 0, slot: 1, pluginId: "oxitone.isolator", pluginVersion: "1.0.0" },
    scope: "effectHost",
    parameter: "bypass",
    value: 0,
    interpolation: "step",
    startBeat: 0,
    durationBeats: 4,
    trackName: "Isolator Bypass",
  });
  // 4. Continuous plugin parameter on bus insert
  await doc.automateParameter(doc.view.revision, {
    target: { kind: "busInsert", index: busIndex, slot: 0, pluginId: "oxitone.bus-compressor", pluginVersion: "1.0.0" },
    scope: "plugin",
    parameter: "ratio",
    value: 0.4,
    startBeat: 0,
    durationBeats: 4,
    trackName: "Glue Ratio",
  });
  // 5. Discrete enum parameter on instrument
  await doc.automateParameter(doc.view.revision, {
    target: { kind: "instrument", index: 0, pluginId: "oxitone.wavetable", pluginVersion: "1.0.0" },
    scope: "plugin",
    parameter: "oscA.wavetable",
    value: 0,
    interpolation: "step",
    startBeat: 0,
    durationBeats: 4,
    trackName: "Osc A Wave",
  });

  // Edit the stepped multi-discrete mode lane (0 -> 0.5 -> 1.0) and binary lowKill lane (0 -> 1 -> 0).
  const laneFor = (param: string) => doc.frame!.snapshot.automation.find((l) => l.target.parameterId === param)!;
  const siteForLane = (laneId: string) =>
    doc.view.automationSites.find((s) => s.scope === "reference" && s.lanes.includes(laneId))!;

  const modeLane = laneFor("mode");
  await doc.editAutomationRange(
    doc.view.revision,
    siteForLane(modeLane.id).handle,
    {
      start: 0,
      end: 4,
      points: [
        { beat: 0, value: 0, curve: { kind: "step" } },
        { beat: 1, value: 0.5, curve: { kind: "step" } },
        { beat: 2.5, value: 1, curve: { kind: "step" } },
      ],
    },
    modeLane.id,
  );
  const killLane = laneFor("lowKill");
  await doc.editAutomationRange(
    doc.view.revision,
    siteForLane(killLane.id).handle,
    {
      start: 0,
      end: 4,
      points: [
        { beat: 0, value: 0, curve: { kind: "step" } },
        { beat: 1.5, value: 1, curve: { kind: "step" } },
        { beat: 3, value: 0, curve: { kind: "step" } },
      ],
    },
    killLane.id,
  );

  const { saved, wav } = await verifySaveAndReopen(doc, entry, root);
  expect(saved).not.toMatch(/instanceId|ins_[a-f0-9]|__oxitone/);
  expect(wav.equals(baselineBytes)).toBe(false);
}, 60_000);
