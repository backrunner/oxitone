import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, expect, it } from "vitest";
import { beatFromWire } from "@oxitone/protocol";
import { Project } from "@oxitone/core";
import { expectProject } from "../../src/source/editing/project-edit-writer.js";
import { assertArrangement } from "../../src/source/editing/arrangement-writer.js";
import { ProjectDocument } from "../../src/source/index.js";

const cleanup: (() => Promise<unknown>)[] = [];
afterEach(async () => {
  for (const action of cleanup.splice(0).reverse()) await action();
});

it("translates new identities without rewriting user strings or ignoring builder order", () => {
  const project = new Project();
  project.addTrack("First");
  project.addTrack("Second");
  const before = project.snapshot();
  const track = project.addTrack("Third");
  const expected = expectProject(project);
  const added = expected.snapshot.tracks.find((item) => item.id === track.id)!;
  added.name = track.id;
  const actual = structuredClone(expected);
  const next = actual.snapshot.tracks.find((item) => item.id === track.id)!;
  next.id = "trk_other";
  actual.order.tracks[2] = next.id;
  actual.snapshot.tracks.sort((a, b) => (a.id < b.id ? -1 : 1));
  const compare = () =>
    assertArrangement(before, expected, {
      frame: { snapshot: actual.snapshot } as import("@oxitone/protocol").PreviewSnapshotFrame,
      arrangementOrder: actual.order,
    });
  expect(compare).not.toThrow();
  next.name = next.id;
  expect(compare).toThrow(/outside/);
  next.name = track.id;
  actual.order.tracks.reverse();
  expect(compare).toThrow(/outside/);
});

async function open(source: string): Promise<{ entry: string; document: ProjectDocument }> {
  const root = await mkdtemp(join(tmpdir(), "oxitone-arrangement-writer-"));
  cleanup.push(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(
    fileURLToPath(new URL("../../../core", import.meta.url)),
    join(root, "node_modules/@oxitone/core"),
    "dir",
  );
  const entry = join(root, "song.ts");
  await writeFile(entry, source);
  const document = await ProjectDocument.open({ entry });
  cleanup.push(async () => document.close());
  expect(document.view.status, document.view.diagnostic?.message).toBe("ready");
  return { entry, document };
}

it("isolates a clip when its source definition also feeds another lane", async () => {
  const { document } = await open(`
    import { Project, createAutomationNamespace } from '@oxitone/core';
    const p = new Project();
    const track = p.addTrack("Motion");
    const channel = p.addChannel();
    const shared = createAutomationNamespace().line(0.1, 0.9, 8);
    const level = p.addAutomationLane({ entityId: channel.id, parameterId: "level" }, shared);
    p.addAutomationLane({ entityId: channel.id, parameterId: "pan" }, shared);
    p.createAutomationClip(level, track, 4, 4);
    export default p;
  `);
  const site = document.view.automationSites.find((s) => s.label === "shared")!;
  expect(site.lanes).toHaveLength(2);
  const original = document.frame!.snapshot.automation.find((item) => item.target.parameterId === "pan");
  await document.editAutomationRange(
    0,
    site.handle,
    { start: 5, end: 6, points: [{ beat: 0, value: 0.25 }] },
    undefined,
    site.clips[0],
  );
  const lanes = document.frame!.snapshot.automation;
  expect(lanes.find((item) => item.target.parameterId === "pan")).toEqual(original);
  expect(lanes.find((item) => item.target.parameterId === "level")!.source).toMatchObject({
    kind: "replaceRange",
    startBeat: { numerator: 1 },
  });
});

it.each([{ loop: { lengthBeats: 3 } }, { lastBeat: 3 }])(
  "rejects ambiguous clip writes past the source window (%j)",
  async (options) => {
    const { document } = await open(`
    import { Project, createAutomationNamespace } from '@oxitone/core';
    const p = new Project();
    const channel = p.addChannel();
    const source = createAutomationNamespace().line(0.1, 0.9, 4);
    const lane = p.addAutomationLane({ entityId: channel.id, parameterId: 'level' }, source, ${JSON.stringify(options)});
    p.createAutomationClip(lane, p.addTrack("Motion"), 8, 4).sourceOffsetBeats = 2;
    export default p;
  `);
    const site = document.view.automationSites.find((s) => s.label === "source")!;
    const points = [{ beat: 0, value: 0.25 }];
    for (const start of [7, 8.5, 10, 12]) {
      await expect(
        document.editAutomationRange(0, site.handle, { start, end: start + 1, points }, undefined, site.clips[0]),
      ).rejects.toMatchObject({ code: "EditScopeConflict" });
    }
    expect(document.view.modified).toBe(false);
    await document.editAutomationRange(0, site.handle, { start: 8, end: 9, points }, undefined, site.clips[0]);
    expect(document.frame!.snapshot.automation[0]!.source).toMatchObject({
      kind: "replaceRange",
      startBeat: { numerator: 2 },
      endBeat: { numerator: 3 },
    });
  },
);

it.each([false, true])(
  "round-trips trimmed automation through duplicate, disabled siblings and isolated edits (fallback %s)",
  async (fallback) => {
    const { entry, document } = await open(`
    import { Project, createAutomationNamespace } from '@oxitone/core';
    const p = new Project();
    const track = p.addTrack("Automation");
    const channel = p.addChannel();
    for (const parameterId of ${fallback ? '["level", "pan"]' : '["level"]'}) {
      const lane = p.addAutomationLane({ entityId: channel.id, parameterId }, createAutomationNamespace().line(0.1, 0.9, 8));
      p.createAutomationClip(lane, track, 8, 4).sourceOffsetBeats = 2;
    }
    export default p;
  `);
    const original = document.frame!.snapshot.automation[0]!;
    await document.arrange(0, {
      kind: "automation",
      action: "duplicate",
      clip: 0,
      resource: 0,
      track: 0,
      startBeat: 12,
    });
    const first = document.view.arrangementOrder!.automationClips[0]!;
    const copy = document.view.arrangementOrder!.automationClips.at(-1)!;
    const clip = (id: string) => document.frame!.snapshot.automationClips!.find((c) => c.id === id)!;
    expect(clip(copy).sourceOffsetBeats).toEqual(clip(first).sourceOffsetBeats);
    await document.arrange(1, { kind: "automation", action: "enable", clip: 0, resource: 0, enabled: false });
    const site = document.view.automationSites.find((s) => s.clips.includes(copy))!;
    expect(site.handle.includes("project:automation:")).toBe(fallback);
    await document.editAutomationRange(
      2,
      site.handle,
      { start: 13, end: 14, points: [{ beat: 0, value: 0.5 }] },
      undefined,
      copy,
    );
    expect(clip(copy).laneId).not.toBe(clip(first).laneId);
    expect(document.frame!.snapshot.automation.find((l) => l.id === clip(first).laneId)).toEqual(original);
    const edited = document.frame!.snapshot.automation.find((l) => l.id === clip(copy).laneId)!;
    expect(edited.source).toMatchObject({
      kind: "replaceRange",
      startBeat: { numerator: 3 },
      endBeat: { numerator: 4 },
    });
    await document.undo(3);
    expect(clip(copy).laneId).toBe(clip(first).laneId);
    await document.redo(4);
    await document.save(5);
    const reopened = await ProjectDocument.open({ entry });
    cleanup.push(async () => reopened.close());
    expect(reopened.frame!.snapshot.automation).toEqual(document.frame!.snapshot.automation);
    expect(reopened.frame!.snapshot.automationClips).toEqual(document.frame!.snapshot.automationClips);
  },
);

it("matches new placements by builder order when generated IDs do not sort in creation order", async () => {
  const { entry, document } = await open(
    "import { Project, chord } from '@oxitone/core'; const p = new Project(); const ch = p.addChannel(); p.addTrack('Lane').use(ch).pattern(chord(60, 'major')).at({bar:1}); export default p;\n",
  );
  // A long brush stroke: the restored builder's base36 serials cross from one to two digits.
  const starts = Array.from({ length: 40 }, (_, i) => 4 + i * 4);
  await document.arrange(0, {
    action: "batch",
    edits: starts.map((startBeat) => ({
      action: "duplicate" as const,
      kind: "pattern" as const,
      resource: 0,
      clip: 0,
      track: 0,
      startBeat,
    })),
  });
  const snapshot = document.frame!.snapshot;
  expect(snapshot.patternClips.map((clip) => beatFromWire(clip.startBeat)).sort((a, b) => a - b)).toEqual([
    0,
    ...starts,
  ]);
  // Track membership keeps the authored placement order.
  const order = document.view.arrangementOrder!.patternClips;
  expect(order.map((id) => beatFromWire(snapshot.patternClips.find((clip) => clip.id === id)!.startBeat))).toEqual([
    0,
    ...starts,
  ]);
  expect(document.view.files.find((file) => file.path === entry)!.text.match(/\.arrange\(/g)).toHaveLength(1);
  await document.undo(document.view.revision);
  expect(document.frame!.snapshot.patternClips).toHaveLength(1);
});
