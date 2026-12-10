import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, expect, it } from "vitest";
import { ProjectDocument } from "../../src/source/index.js";

const cleanup: (() => Promise<void>)[] = [];
afterEach(async () => {
  for (const close of cleanup.splice(0).reverse()) await close();
});

async function createProgrammaticProject() {
  const root = await mkdtemp(join(tmpdir(), "oxitone-fallback-roundtrip-"));
  cleanup.push(() => rm(root, { force: true, recursive: true }));
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(
    fileURLToPath(new URL("../../../core", import.meta.url)),
    join(root, "node_modules/@oxitone/core"),
    "dir",
  );
  await mkdir(join(root, "src"), { recursive: true });
  await writeFile(
    join(root, "oxitone.json"),
    JSON.stringify({ formatVersion: 1, entry: "src/song.ts", sourceRoots: ["src"] }),
  );
  // Deliberately make helper.ts much longer than song.ts so offset-based selection would have picked helper.ts.
  await writeFile(
    join(root, "src/helper.ts"),
    [
      "import type { Project } from '@oxitone/core';",
      ...Array.from({ length: 40 }, (_, i) => `// padding line ${i} to exceed entry file character offsets`),
      "export function wrapProject(project: Project): Project {",
      "  return project;",
      "}",
      "",
    ].join("\n"),
  );
  await writeFile(
    join(root, "src/master.ts"),
    [
      "import { effect, type Project } from '@oxitone/core';",
      "export function setupMaster(p: Project): void {",
      "  p.master.inserts = [",
      "    effect('eq', { 'band2.freqHz': 280, 'band2.gainDb': -1.5 }),",
      "    effect('maximizer', { thresholdDb: -2, ceilingDb: -0.5 }),",
      "  ];",
      "}",
      "",
    ].join("\n"),
  );
  await writeFile(
    join(root, "src/song.ts"),
    [
      "import { createAutomationNamespace, effect, Pattern, Project, wavetable, type Track } from '@oxitone/core';",
      "import { wrapProject } from './helper.js';",
      "import { setupMaster } from './master.js';",
      "",
      "function addPhrase(track: Track, bar: number, pitch: number): void {",
      "  const pattern = new Pattern({ name: `Phrase ${bar}`, lengthBeats: 4, notes: [{ pitch, start: 0, duration: 1, velocity: 0.8 }] });",
      "  track.add(pattern).at({ bar });",
      "}",
      "",
      "export default function createProject(): Project {",
      "  const p = new Project({ name: 'Programmatic', seed: 42 });",
      "  p.setTempo(140);",
      "  setupMaster(p);",
      "  const buses = [0, 1].map((i) =>",
      "    p.addMixerChannel({ name: `LoopBus ${i}`, inserts: [effect('filter', { mode: 0, cutoffHz: 4000 })] }),",
      "  );",
      "  const ch = p.addChannel({ name: 'Lead', instrument: wavetable({ level: 0.7 }), mixerChannelId: buses[0]!.id });",
      "  const track = p.addTrack('Melody').use(ch);",
      "  for (let bar = 1; bar <= 3; bar++) addPhrase(track, bar, 60 + bar);",
      "  const sharedLoopPat = new Pattern({ name: 'LoopShared', lengthBeats: 4, notes: [{ pitch: 72, start: 0, duration: 1, velocity: 0.7 }] });",
      "  for (const bar of [5, 6]) track.add(sharedLoopPat).at({ bar });",
      "  const auto = createAutomationNamespace();",
      "  for (const bus of buses) bus.automate('level', auto.line(0.3, 0.8, 8));",
      "  return wrapProject(p);",
      "}",
      "",
    ].join("\n"),
  );
  return root;
}

it("routes entry edits to song.ts, edits Master directly, and round-trips loop patterns/effects/automation", async () => {
  const root = await createProgrammaticProject();
  const helperPath = join(root, "src/helper.ts");
  const masterPath = join(root, "src/master.ts");
  const songPath = join(root, "src/song.ts");
  const helperBefore = await readFile(helperPath, "utf8");

  const doc = await ProjectDocument.open({ entry: root });
  cleanup.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");

  // 1. Entry selection: tempo configure writes to song.ts, NEVER helper.ts.
  await doc.configure(doc.view.revision, { kind: "tempo", bpm: 152 });
  expect(doc.view.files.find((f) => f.path === helperPath)!.text).toBe(helperBefore);
  expect(doc.view.files.find((f) => f.path === songPath)!.text).toContain('.configure({ kind: "tempo", bpm: 152 })');

  // 2. Master bus: all inserts directly editable in master.ts + reorderable + rack materializable.
  const master = doc.frame!.snapshot.mixerChannels.find((b) => b.name === "Master")!;
  const masterEqHandle = master.inserts[0]!.instanceId!;
  const masterEqSite = doc.view.configurationSites.find(
    (site) => site.usages.length === 1 && site.usages[0]!.handle === masterEqHandle,
  )!;
  expect(masterEqSite.fileName).toBe(masterPath);
  await doc.editConfiguration(
    doc.view.revision,
    masterEqSite.handle,
    { kind: "parameters", values: { "band2.gainDb": 1.25 } },
    masterEqHandle,
  );
  expect(
    doc.frame!.snapshot.mixerChannels.find((b) => b.name === "Master")!.inserts[0]!.parameters["band2.gainDb"],
  ).toBe(1.25);
  const masterOwnerSite = doc.view.effectOwnerSites!.find((site) => site.owner === master.id)!;
  const masterIds = doc
    .frame!.snapshot.mixerChannels.find((b) => b.name === "Master")!
    .inserts.map((fx) => fx.instanceId!);
  await doc.editEffectOrder(doc.view.revision, masterOwnerSite.handle, master.id, [masterIds[1]!, masterIds[0]!]);
  expect(doc.frame!.snapshot.mixerChannels.find((b) => b.name === "Master")!.inserts[0]!.pluginId).toBe(
    "oxitone.maximizer",
  );

  // 3. Loop-generated pattern: Piano Roll edit, consecutive set coalescing, insert + drag, and detach materialize.
  const loopPattern = doc.frame!.snapshot.patterns.find((p) => p.name === "Phrase 2")!;
  const loopSite = () =>
    doc.view.sites.find((site) => site.patternId === loopPattern.id && site.scope === "definition")!;
  expect(loopSite()).toBeDefined();
  const initialSelect = loopSite().outputs[0]!.select;
  await doc.edit(doc.view.revision, loopSite().handle, [{ select: initialSelect, set: { pitch: 65 } }]);
  await doc.edit(doc.view.revision, loopSite().handle, [{ select: loopSite().outputs[0]!.select, set: { pitch: 67 } }]);
  expect(doc.frame!.snapshot.patterns.find((p) => p.id === loopPattern.id)!.notes[0]!.pitch).toBe(67);
  expect(doc.view.files.find((f) => f.path === songPath)!.text.match(/"patternNotes"/g)).toHaveLength(1);

  await doc.edit(doc.view.revision, loopSite().handle, [
    { insert: { pitch: 70, start: 2, duration: 1, velocity: 0.75 } },
  ]);
  const insertedSelect = loopSite().outputs.find((output) => output.note.pitch === 70)!.select;
  await doc.edit(doc.view.revision, loopSite().handle, [{ select: insertedSelect, set: { pitch: 71 } }]);
  expect(doc.frame!.snapshot.patterns.find((p) => p.id === loopPattern.id)!.notes.map((n) => n.pitch)).toEqual([
    67, 71,
  ]);

  // 4. Multi-placement pattern placed in a loop: isolate single placement ("This clip").
  const sharedPat = doc.frame!.snapshot.patterns.find((p) => p.name === "LoopShared")!;
  const sharedClips = doc.frame!.snapshot.patternClips.filter((clip) => clip.patternId === sharedPat.id);
  expect(sharedClips).toHaveLength(2);
  const clipSite = doc.view.sites.find(
    (site) =>
      site.patternId === sharedPat.id && site.scope === "reference" && site.placements[0] === sharedClips[0]!.id,
  )!;
  await doc.edit(
    doc.view.revision,
    clipSite.handle,
    [{ select: clipSite.outputs[0]!.select, set: { pitch: 75 } }],
    sharedClips[0]!.id,
  );
  const afterSharedClips = doc.frame!.snapshot.patternClips.filter((clip) =>
    [sharedClips[0]!.id, sharedClips[1]!.id].includes(clip.id),
  );
  const patA = doc.frame!.snapshot.patterns.find((p) => p.id === afterSharedClips[0]!.patternId)!;
  const patB = doc.frame!.snapshot.patterns.find((p) => p.id === afterSharedClips[1]!.patternId)!;
  expect(patA.id).not.toBe(patB.id);
  expect([patA.notes[0]!.pitch, patB.notes[0]!.pitch].sort()).toEqual([72, 75]);

  // 5. Materialize fallback pattern & subsequent edit coalesces into literal.
  await doc.planMaterialize(doc.view.revision, loopSite().handle, []);
  expect(doc.view.materialization).toBeDefined();
  await doc.confirmMaterialize(doc.view.revision, doc.view.materialization!.planId);
  await doc.edit(doc.view.revision, loopSite().handle, [{ select: loopSite().outputs[0]!.select, set: { pitch: 69 } }]);
  expect(doc.frame!.snapshot.patterns.find((p) => p.id === loopPattern.id)!.notes.map((n) => n.pitch)).toEqual([
    69, 71,
  ]);

  // 6. Loop-generated bus effect: edit parameters & host mix via fallback, coalesced in song.ts.
  const loopBus = doc.frame!.snapshot.mixerChannels.find((b) => b.name === "LoopBus 1")!;
  const loopFxId = loopBus.inserts[0]!.instanceId!;
  const loopFxSite = () =>
    doc.view.configurationSites.find((site) => site.usages.length === 1 && site.usages[0]!.handle === loopFxId)!;
  await doc.editConfiguration(
    doc.view.revision,
    loopFxSite().handle,
    { kind: "parameters", values: { cutoffHz: 2200 } },
    loopFxId,
  );
  await doc.editConfiguration(doc.view.revision, loopFxSite().handle, { kind: "host", values: { mix: 0.6 } }, loopFxId);
  expect(doc.frame!.snapshot.mixerChannels.find((b) => b.name === "LoopBus 1")!.inserts[0]).toMatchObject({
    instanceId: loopFxId,
    parameters: { cutoffHz: 2200 },
    mix: 0.6,
  });

  // 7. Loop-generated automation lane: edit range via fallback, coalesced on same range.
  const loopLane = doc.frame!.snapshot.automation.find((lane) => lane.target.entityId === loopBus.id)!;
  const loopAutoSite = () =>
    doc.view.automationSites.find((site) => site.lanes.length === 1 && site.lanes[0] === loopLane.id)!;
  await doc.editAutomationRange(
    doc.view.revision,
    loopAutoSite().handle,
    {
      start: 0,
      end: 4,
      points: [
        { beat: 0, value: 0.1 },
        { beat: 4, value: 0.9 },
      ],
    },
    loopLane.id,
  );
  await doc.editAutomationRange(
    doc.view.revision,
    loopAutoSite().handle,
    {
      start: 0,
      end: 4,
      points: [
        { beat: 0, value: 0.2 },
        { beat: 4, value: 0.8 },
      ],
    },
    loopLane.id,
  );
  expect(doc.view.files.find((f) => f.path === songPath)!.text.match(/"automationRange"/g)).toHaveLength(1);

  // 8. Save, confirm helper.ts untouched, no entity IDs leaked, and reopen with identical snapshot.
  const expectedSnapshot = { ...doc.frame!.snapshot, revision: "0" };
  await doc.save(doc.view.revision);
  const savedSong = await readFile(songPath, "utf8");
  expect(await readFile(helperPath, "utf8")).toBe(helperBefore);
  expect(savedSong).not.toMatch(/pat_|ins_|chn_|mix_|auto_|pcl_|__oxitone/);

  const reopened = await ProjectDocument.open({ entry: root });
  cleanup.push(async () => reopened.close());
  expect(reopened.view.status, reopened.view.diagnostic?.message).toBe("ready");
  expect({ ...reopened.frame!.snapshot, revision: "0" }).toEqual(expectedSnapshot);
}, 90_000);
