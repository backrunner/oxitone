import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { createProject } from "../../src/project-cmd/init.js";
import { ProjectDocument } from "../../src/source/index.js";

const cleanup: (() => void | Promise<void>)[] = [];
afterEach(async () => {
  for (const dispose of cleanup.splice(0).reverse()) await dispose();
});

const bass = { pitch: 48, start: 0, duration: 1, velocity: 0.8 };

async function fixture(suffix = "", template: "starter" | "empty" = "starter") {
  const root = await mkdtemp(join(tmpdir(), "oxitone-new-phrase-"));
  cleanup.push(() => rm(root, { recursive: true, force: true }));
  const entry = join(root, "Late Night" + suffix);
  await createProject(entry, { template, bpm: 120 });
  const open = async () => {
    const current = await ProjectDocument.open({ entry });
    cleanup.push(() => current.close());
    expect(current.view.status, current.view.diagnostic?.message).toBe("ready");
    return current;
  };
  const doc = await open();
  const text = (current = doc) => current.view.files.find((f) => f.path === current.view.entry)!.text;
  const code = async (source: string) => {
    const view = await doc.changeCode(doc.view.revision, doc.view.entry!, source);
    expect(view.status, view.diagnostic?.message).toBe("ready");
  };
  const site = (index: number, current = doc) =>
    current.view.sites.find(
      (s) => s.scope === "definition" && s.patternId === current.view.arrangementOrder!.patterns[index],
    )!;
  const drag = async (pitch: number, index = 1) => {
    const { handle, outputs } = site(index);
    const { note, select } = outputs[0]!;
    await doc.edit(doc.view.revision, handle, [{ select, expect: note, set: { ...note, pitch } }]);
    expect(site(index).outputs[0]!.note.pitch).toBe(pitch);
  };
  const place = (resource: number, track: number, startBeat: number) =>
    doc.arrange(doc.view.revision, { kind: "pattern", action: "place", resource, track, startBeat, durationBeats: 4 });
  return { doc, open, text, code, site, drag, place };
}

it.each(["", ".oxi"])(
  "starts an empty project in one undoable edit and keeps its notes writable %s",
  async (suffix) => {
    const { doc, open, text, site, drag, code } = await fixture(suffix, "empty");
    const source = text();
    const initial = doc.view.revision;
    await doc.configure(initial, { kind: "createPattern", lengthBeats: 4, placeOnNewTrack: "Keys" });
    expect(doc.view.revision).toBe(initial + 1);
    expect(site(0).references).toBe(1);
    expect(text()).toContain("notes: []");
    await doc.undo(doc.view.revision);
    expect(text()).toEqual(source);
    expect(doc.frame!.snapshot.tracks).toHaveLength(0);
    expect(doc.frame!.snapshot.channels).toHaveLength(0);
    await doc.redo(doc.view.revision);
    await doc.edit(doc.view.revision, site(0).handle, [{ insert: bass }]);
    await drag(51, 0);
    expect(text()).toContain("pitch: 51");
    expect(text()).not.toContain("patternNotes");
    await code(text().replace("pitch: 51", "pitch: 52"));
    await doc.save(doc.view.revision);
    doc.close();
    const reopened = await open();
    expect(site(0, reopened).outputs[0]!.note.pitch).toBe(52);
    expect(reopened.frame!.snapshot.patternClips).toHaveLength(1);
    expect(reopened.frame!.snapshot.channels).toHaveLength(1);
  },
);

it.each(["", ".oxi"])("edits a second Pattern by hand after repeated drags, then reopens %s", async (suffix) => {
  const { doc, open, text, code, site, drag, place } = await fixture(suffix);
  await doc.configure(doc.view.revision, { kind: "createTrack", name: "Sub", channels: [0] });
  await doc.configure(doc.view.revision, { kind: "createPattern", name: "Bass", lengthBeats: 4 });
  await place(1, 1, 4);
  expect(text()).toContain("notes: []");
  await doc.edit(doc.view.revision, site(1).handle, [{ insert: bass }]);
  const annotated = text().replace("pitch: 48", "pitch: /* 低音 */ 48").replaceAll("\n", "\r\n");
  await code(annotated);
  await drag(49);
  await drag(52);
  expect(text()).toBe(annotated.replace("低音 */ 48", "低音 */ 52"));
  await doc.configure(doc.view.revision, { kind: "tempo", bpm: 138 });
  await doc.configure(doc.view.revision, { kind: "channel", index: 0, values: { pan: -0.2 } });
  await drag(50);
  expect(text()).not.toContain("patternNotes");
  const updated = text().replace("低音 */ 50", "低音 */ 41").replace("pitch: 60", "pitch: 61");
  await code(updated);
  expect(site(1).outputs[0]!.note.pitch).toBe(41);
  await doc.undo(doc.view.revision);
  expect(site(1).outputs[0]!.note.pitch).toBe(50);
  await doc.redo(doc.view.revision);
  await doc.save(doc.view.revision);
  doc.close();
  const reopened = await open();
  expect(text(reopened)).toBe(updated);
  expect(reopened.frame!.snapshot.tempoMap[0]!.bpm).toBe(138);
  expect(reopened.frame!.snapshot.tracks).toHaveLength(2);
  expect(site(0, reopened).outputs[0]!.note.pitch).toBe(61);
  expect(site(1, reopened).outputs[0]!.note.pitch).toBe(41);
});

it("uses the creation order of identical patterns and leaves a shared source intact in clip scope", async () => {
  const { doc, text, site, drag, place } = await fixture();
  for (const index of [1, 2]) {
    await doc.configure(doc.view.revision, { kind: "createPattern", lengthBeats: 4, notes: [bass] });
    await place(index, 0, index * 4);
  }
  await drag(47, 1);
  expect(site(2).outputs[0]!.note.pitch).toBe(48);
  expect(text().indexOf("pitch: 47")).toBeLessThan(text().indexOf("pitch: 48"));
  expect(text()).not.toContain("patternNotes");
  await place(1, 0, 12);
  const shared = site(1);
  const local = doc.view.sites.find((s) => s.scope === "reference" && s.patternId === shared.patternId)!;
  const { select, note } = local.outputs[0]!;
  await doc.edit(doc.view.revision, local.handle, [{ select, expect: note, set: { pitch: 45 } }], local.placements[0]);
  expect(text()).toContain("patternNotes");
  expect(site(1).outputs[0]!.note.pitch).toBe(47);
  expect(site(2).outputs[0]!.note.pitch).toBe(48);
  expect(doc.frame!.snapshot.patterns.some((p) => p.notes[0]?.pitch === 45)).toBe(true);
});

it("retains an author's computed notes and probabilistic origins", async () => {
  const { doc, text, site, code, drag, place } = await fixture();
  await doc.configure(doc.view.revision, { kind: "createPattern", lengthBeats: 4, notes: [bass] });
  await place(1, 0, 4);
  const literal = text();
  await code(literal.replace("pitch: 48", "pitch: 12 * 4"));
  await drag(50);
  expect(text()).toContain("12 * 4");
  expect(text()).toContain("patternNotes");
  await code(literal.replace("pitch: 48", "chance: 0.5, pitch: 48"));
  const select = site(1).outputs[0]!.select;
  await drag(43);
  expect(text()).toContain("patternNotes");
  expect(site(1).outputs[0]!.select).toEqual(select);
});
