import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import prettier from "prettier";
import { afterEach, expect, it } from "vitest";
import { cacheSample, createEngine, dispose, renderWav } from "@oxitone/native";
import { effectPluginIds, type EffectKind } from "@oxitone/protocol";
import { ProjectDocument } from "../../src/source/index.js";

const cleanups: (() => Promise<unknown>)[] = [];
afterEach(async () => {
  while (cleanups.length > 0) await cleanups.pop()!();
});

function wavBytes(seconds: number, freqHz = 220): Buffer {
  const frames = Math.round(48_000 * seconds);
  const data = Buffer.alloc(frames * 2);
  for (let i = 0; i < frames; i++)
    data.writeInt16LE(Math.round(Math.sin((2 * Math.PI * freqHz * i) / 48_000) * 8000), i * 2);
  const h = Buffer.alloc(44);
  h.write("RIFF", 0);
  h.writeUInt32LE(36 + data.length, 4);
  h.write("WAVEfmt ", 8);
  h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20);
  h.writeUInt16LE(1, 22);
  h.writeUInt32LE(48_000, 24);
  h.writeUInt32LE(96_000, 28);
  h.writeUInt16LE(2, 32);
  h.writeUInt16LE(16, 34);
  h.write("data", 36);
  h.writeUInt32LE(data.length, 40);
  return Buffer.concat([h, data]);
}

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

async function openReady(entry: string, root: string) {
  const doc = await ProjectDocument.open({ entry, projectRoot: root });
  cleanups.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  return doc;
}

function offlineRender(snapshot: NonNullable<ProjectDocument["frame"]>["snapshot"], root: string, wavPath: string) {
  const engine = createEngine({ audioBackend: "simulated" });
  try {
    renderWav(engine, snapshot, { path: wavPath, assetBaseDir: root });
  } finally {
    dispose(engine);
  }
}

async function verifySaveAndReopen(doc: ProjectDocument, entry: string, root: string, checkWav = false) {
  await doc.save(doc.view.revision);
  const saved = await readFile(entry, "utf8");
  const config = await prettier.resolveConfig(entry);
  expect(await prettier.check(saved, { ...(config ?? {}), filepath: entry })).toBe(true);
  const expected = doc.frame!.snapshot;
  const wavBefore = join(root, "before.wav");
  if (checkWav) offlineRender(expected, root, wavBefore);
  doc.close();
  const reopened = await openReady(entry, root);
  expect({ ...reopened.frame!.snapshot, revision: "0" }).toEqual({ ...expected, revision: "0" });
  if (checkWav) {
    const wavAfter = join(root, "after.wav");
    offlineRender(reopened.frame!.snapshot, root, wavAfter);
    expect(await readFile(wavAfter)).toEqual(await readFile(wavBefore));
  }
  return saved;
}

it("round-trips all 40 built-in effects Code -> DAW -> Code -> DAW with custom Prettier and WAV parity", async () => {
  const root = await createWorkspace("oxitone-effects-rt-");
  await writeFile(
    join(root, ".prettierrc"),
    JSON.stringify({ singleQuote: true, semi: false, trailingComma: "none", tabWidth: 4 }),
  );
  const irA = join(root, "ir-a.wav");
  const irB = join(root, "ir-b.wav");
  await writeFile(irA, wavBytes(0.05, 440));
  await writeFile(irB, wavBytes(0.05, 880));
  const cachedIr = cacheSample(irA, join(root, "assets/samples"));
  const irSpec = {
    id: "smp_ir",
    assetUri: `assets/samples/${cachedIr.sha256}.wav`,
    sha256: cachedIr.sha256,
    format: "wav",
    sampleRate: cachedIr.sampleRate,
    channels: cachedIr.channels,
    frames: cachedIr.frames,
  };

  const overrides: Partial<Record<EffectKind, string>> = {
    eq: `{ 'band1.freqHz': 90, 'band2.gainDb': 3 }`,
    filter: `{ mode: 4, slope: 1, cutoffHz: 1800, resonance: 2.5 }`,
    chorus: `{ feedback: -0.6, width: 1.5 }`,
    autoPan: `{ rateBeats: 0.5, shape: 1, stereoPhase: 0.5 }`,
    compressor: `{ thresholdDb: -14, rateBeats: 0.5, lfoDepth: 0.6, lfoShape: 0 }`,
    limiter: `{ ceilingDb: -1.5, sidechainGainDb: 3, rateBeats: 1, lfoDepth: 0.5, lfoShape: 2 }`,
    maximizer: `{ thresholdDb: -8, ceilingDb: -0.5, character: 0.4, stereoLink: 0.8 }`,
    transientShaper: `{ attackDb: 6, sustainDb: -4, clip: 1 }`,
    balance: `{ balance: -0.25, pan: 0.15, width: 1.3, channelMode: 2, phaseAmount: 0.5, phaseHz: 400 }`,
    deEsser: `{ frequencyHz: 6500, maxReductionDb: 9, mode: 1 }`,
    exciter: `{ highHz: 3200, highDriveDb: 6, color: -0.3, highAmount: 0.5 }`,
    tape: `{ speed: 0, driveDb: 4, headBumpDb: 2.5, wow: 0.02 }`,
    stereoImager: `{ lowWidth: 0.5, highWidth: 1.4, stereoize: 0.3 }`,
    dynamicEq: `{ 'band2.freqHz': 500, 'band2.dynDb': -6, 'band2.thresholdDb': -18 }`,
    multibandTransient: `{ lowAttackDb: 4, highSustainDb: -3, clip: 1 }`,
    spectralBalancer: `{ profile: 1, mode: 1, amount: 0.6 }`,
    busCompressor: `{ ratio: 2.5, autoRelease: 1, parallelMix: 0.7 }`,
    warmth: `{ character: 1, driveDb: 8, bodyDb: 2.5 }`,
    bassEnhancer: `{ frequencyHz: 110, harmonics: 0.5, subAmount: 0.3 }`,
    bassContour: `{ crossoverHz: 160, punch: 0.4, boostDb: 3 }`,
    isolator: `{ lowHz: 200, highHz: 3000, midGainDb: -3, highpassHz: 40 }`,
  };
  const kinds = Object.keys(effectPluginIds) as EffectKind[];
  const expr = (k: EffectKind) =>
    k === "convolver" ? `convolver(ir.id, { predelayMs: 10 })` : `effect('${k}', ${overrides[k] ?? "{}"})`;
  const entry = join(root, "song.ts");
  await writeFile(
    entry,
    await prettier.format(
      `import { Project, chord, convolver, effect } from '@oxitone/core'
const project = new Project({ seed: 7 })
const ir = project.importSampleRef(${JSON.stringify(irSpec)})
const ch0 = project.addChannel({ name: 'Lead', effectChain: [${kinds.slice(0, 19).map(expr).join(", ")}] })
const bus0 = project.addMixerChannel({ name: 'Bus', inserts: [${kinds.slice(19).map(expr).join(", ")}] })
project.addTrack('Main').use(ch0).pattern(chord(60, 'major')).at({ bar: 1 })
export { bus0 }
export default project
`,
      { filepath: entry, singleQuote: true, semi: false, trailingComma: "none", tabWidth: 4 },
    ),
  );

  const doc = await openReady(entry, root);
  expect(doc.view.plugins.filter((p) => p.source === "builtin" && p.kind === "effect")).toHaveLength(40);
  for (const id of Object.values(effectPluginIds))
    expect(doc.view.configurationSites.some((s) => s.config.pluginId === id)).toBe(true);
  const siteFor = (pluginId: string) =>
    doc.view.configurationSites.find((s) => s.scope === "reference" && s.config.pluginId === pluginId)!;

  for (const [id, values] of [
    ["oxitone.eq", { "band1.freqHz": 120, "band3.gainDb": -4 }],
    ["oxitone.maximizer", { thresholdDb: -12, ceilingDb: -0.3 }],
    ["oxitone.auto-pan", { rateBeats: 1, depth: 0.8 }],
  ] as const) {
    await doc.editConfiguration(doc.view.revision, siteFor(id).handle, { kind: "parameters", values });
  }
  await doc.editConfiguration(doc.view.revision, siteFor("oxitone.balance").handle, {
    kind: "host",
    values: { mix: 0.65, bypass: true },
  });

  const bus = doc.frame!.snapshot.mixerChannels.find((b) => b.name === "Bus")!;
  await doc.sampleDrop(doc.view.revision, {
    source: { kind: "file", path: irB },
    destination: {
      kind: "plugin",
      owner: "bus",
      index: doc.view.arrangementOrder!.mixerChannels.indexOf(bus.id),
      slot: bus.inserts.findIndex((fx) => fx.pluginId === "oxitone.convolver"),
      resource: "impulse",
    },
  });
  await doc.editConfiguration(doc.view.revision, siteFor("oxitone.convolver").handle, {
    kind: "parameters",
    values: { predelayMs: 25, lowpassHz: 12000 },
  });

  const chOwner = doc.frame!.snapshot.channels[0]!.id;
  const chOrder = doc.frame!.snapshot.channels[0]!.effectChain.map((e) => e.instanceId!);
  const ownerSite = doc.view.effectOwnerSites!.find((s) => s.owner === chOwner && s.scope === "definition")!;
  await doc.editEffectOrder(doc.view.revision, ownerSite.handle, chOwner, [
    chOrder[1]!,
    chOrder[0]!,
    ...chOrder.slice(2),
  ]);
  const firstFx = doc.frame!.snapshot.channels[0]!.effectChain[0]!;
  await doc.automateParameter(doc.view.revision, {
    target: {
      kind: "channelInsert",
      index: 0,
      slot: 0,
      pluginId: firstFx.pluginId,
      pluginVersion: firstFx.pluginVersion,
    },
    scope: "effectHost",
    parameter: "mix",
    value: 0.5,
    startBeat: 0,
    durationBeats: 4,
    trackName: "FX mix",
  });

  const saved = await verifySaveAndReopen(doc, entry, root, true);
  expect(saved).not.toMatch(/instanceId|ins_[a-f0-9]|__oxitone/);
  expect(saved).not.toContain(irB);
}, 90_000);

it("assigns built-in effects from DAW, drops convolver IR, edits params and keeps Prettier defaults", async () => {
  const root = await createWorkspace("oxitone-assign-builtin-");
  const irPath = join(root, "hall.wav");
  await writeFile(irPath, wavBytes(0.05, 660));
  const entry = join(root, "song.ts");
  await writeFile(
    entry,
    await prettier.format(
      `import { Project, chord } from "@oxitone/core";\nconst project = new Project({ seed: 11 });\nconst channel = project.addChannel({ name: "Synth" });\nproject.addTrack("Main").use(channel).pattern(chord(60, "major")).at({ bar: 1 });\nexport default project;\n`,
      { filepath: entry },
    ),
  );

  const doc = await openReady(entry, root);
  const chId = doc.frame!.snapshot.channels[0]!.id;
  const masterId = doc.frame!.snapshot.mixerChannels[0]!.id;
  const assign = (pluginId: string, owner: string, target: "channelInsert" | "busInsert") =>
    doc.assignPlugin(doc.view.revision, {
      plugin: doc.view.plugins.find((p) => p.pluginId === pluginId)!.handle,
      owner,
      target,
    });
  await assign("oxitone.maximizer", chId, "channelInsert");
  await assign("oxitone.convolver", chId, "channelInsert");
  await assign("oxitone.auto-pan", masterId, "busInsert");
  await doc.sampleDrop(doc.view.revision, {
    source: { kind: "file", path: irPath },
    destination: { kind: "plugin", owner: "channel", index: 0, slot: 1, resource: "impulse" },
  });
  await doc.editConfiguration(
    doc.view.revision,
    doc.view.configurationSites.find((s) => s.config.pluginId === "oxitone.maximizer")!.handle,
    { kind: "parameters", values: { thresholdDb: -9, ceilingDb: -0.3 } },
  );
  await doc.editConfiguration(
    doc.view.revision,
    doc.view.configurationSites.find((s) => s.config.pluginId === "oxitone.convolver")!.handle,
    { kind: "host", values: { mix: 0.4 } },
  );
  await doc.editConfiguration(
    doc.view.revision,
    doc.view.configurationSites.find((s) => s.config.pluginId === "oxitone.auto-pan")!.handle,
    { kind: "parameters", values: { rateSeconds: 0.25 } },
  );
  await verifySaveAndReopen(doc, entry, root);
}, 60_000);
