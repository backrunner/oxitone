import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import type { DocumentRequest } from "@oxitone/protocol";
import { createProject } from "../../src/project-cmd/init.js";
import { ProjectDocument } from "../../src/source/index.js";
import { DocumentDispatcher } from "../../src/source/document/document-dispatch.js";

const cleanup: (() => void | Promise<void>)[] = [];
afterEach(async () => {
  for (const close of cleanup.splice(0).reverse()) await close();
});

async function open(entry: string) {
  const doc = await ProjectDocument.open({ entry });
  cleanup.push(() => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  return doc;
}

async function starter(suffix = "") {
  const root = await mkdtemp(join(tmpdir(), "oxitone-authoring-"));
  cleanup.push(() => rm(root, { recursive: true, force: true }));
  const title = "Kai's $& 夜曲";
  const project = join(root, title + suffix);
  await createProject(project);
  const doc = await open(project);
  const dispatcher = new DocumentDispatcher(doc);
  cleanup.push(() => dispatcher.close());
  let sequence = 0;
  const send = async (operation: DocumentRequest["operation"]) => {
    const reply = await dispatcher.submit({
      documentProtocolVersion: "2.0",
      sessionId: doc.sessionId,
      requestId: "stream/starter/" + ++sequence,
      baseRevision: doc.view.revision,
      operation,
    });
    expect(reply.accepted, reply.error?.message).toBe(true);
    return doc.view;
  };
  const entry = doc.view.entry!;
  const text = () => doc.view.files.find((f) => f.path === entry)!.text;
  const code = (text: string) => send({ kind: "code", fileName: entry, text });
  const move = async (pitch: number, start?: number, index = 0) => {
    const site = doc.view.sites.find((s) => s.scope === "reference" && s.placements.length === 1)!;
    const { select, note } = site.outputs[index]!;
    await send({
      kind: "notes",
      site: site.handle,
      placement: site.placements[0]!,
      edits: [{ select, expect: note, set: { ...note, pitch, start: start ?? note.start } }],
    });
  };
  expect(doc.frame?.snapshot.name).toBe(title);
  return { doc, project, entry, send, text, code, move };
}

it.each(["folder", "archive"])(
  "round trips the %s starter from code to DAW and back through Save",
  async (kind) => {
    const { doc, project, entry, send, text, code, move } = await starter(kind === "archive" ? ".OXI" : "");
    const original = text();
    const typed = original.replace("pitch: 60", "pitch: 61").replace("setTempo(120)", "setTempo(124)");
    await code(typed);
    expect(doc.frame?.snapshot.patterns[0]?.notes[0]?.pitch).toBe(61);
    expect(doc.frame?.snapshot.tempoMap[0]?.bpm).toBe(124);
    await move(62);
    await send({ kind: "project", edit: { kind: "tempo", bpm: 132 } });
    await send({ kind: "project", edit: { kind: "channel", index: 0, values: { level: 0.4, pan: -0.25 } } });
    await send({ kind: "project", edit: { kind: "channel", index: 0, values: { mute: true } } });
    expect(text()).toContain("mute: true");
    await send({ kind: "project", edit: { kind: "channel", index: 0, values: { mute: false, solo: true } } });
    const edited = typed
      .replace("pitch: 61", "pitch: 62")
      .replace("124", "132")
      .replace("level: 0.5", "level: 0.4")
      .replace("pan: 0", "pan: -0.25")
      .replace("solo: false", "solo: true");
    expect(text()).toBe(edited);
    const accepted = doc.view.revision;
    expect(await code(edited + "export default !!!")).toMatchObject({ status: "invalid", acceptedRevision: accepted });
    expect(doc.frame?.snapshot.patterns[0]?.notes[0]?.pitch).toBe(62);
    await expect(doc.save(doc.view.revision)).rejects.toMatchObject({ code: "DraftInvalid" });
    expect(await readFile(entry, "utf8")).toBe(original);
    const fixed = edited
      .replace("pitch: 62", "pitch: 63")
      .replace("132", "141")
      .replace("level: 0.4", "level: 0.6")
      .replace("solo: true", "solo: false");
    expect((await code(fixed)).status).toBe("ready");
    expect(doc.frame?.snapshot.channels[0]).toMatchObject({ level: 0.6, pan: -0.25, solo: false, mute: false });
    await move(65);
    await send({ kind: "undo" });
    expect(text()).toBe(fixed);
    await send({ kind: "redo" });
    expect(text()).toBe(fixed.replace("pitch: 63", "pitch: 65"));
    const saved = await send({ kind: "save" });
    expect(saved.modified).toBe(false);
    expect(saved.savedRevision).toBe(saved.revision);
    const final = text();
    doc.close();
    const reopened = await open(project);
    expect(reopened.view.files.find((file) => file.path === reopened.view.entry)?.text).toBe(final);
    expect(reopened.frame?.snapshot.tempoMap[0]?.bpm).toBe(141);
    expect(reopened.frame?.snapshot.channels[0]).toMatchObject({ level: 0.6, pan: -0.25 });
    expect(reopened.frame?.snapshot.patterns[0]?.notes.map((n) => n.pitch)).toEqual([65, 67, 69, 64]);
  },
  60_000,
);

it("keeps shared, exported and indirectly used patterns local to the requested clip", async () => {
  const { doc, text, code, move } = await starter();
  const initial = text();
  for (const statement of [
    "export { melody };",
    "const extra = { melody };",
    'project.addTrack("Other").use(keys).add(melody).at({ bar: 2 });',
  ]) {
    await code(initial + statement);
    await move(66);
    expect(text()).toContain("pitch: 60,");
    expect(text()).toContain("melody.edit(");
    if (doc.frame!.snapshot.patternClips.length === 2) {
      expect(doc.frame!.snapshot.patterns.map((p) => p.notes[0]!.pitch).sort()).toEqual([60, 66]);
    }
  }
});

it("respects note comments and edits a bus's explicit balance and gain without rewriting its neighbors", async () => {
  const { doc, text, code, move, send } = await starter();
  const input = text()
    .replace("pitch: 60", "pitch: /* root */ 60")
    .replace(
      "const melody",
      'const bus = project.addMixerChannel({ name: "Room", balance: 0, level: 0.7, mute: false });\nconst melody',
    )
    .replaceAll("\n", "\r\n");
  await code(input);
  await send({ kind: "project", edit: { kind: "bus", index: 1, values: { level: 0.35, pan: -0.4, mute: true } } });
  const mixed = input.replace("balance: 0, level: 0.7, mute: false", "balance: -0.4, level: 0.35, mute: true");
  expect(text()).toBe(mixed);
  await move(67);
  expect(text()).toBe(mixed.replace("/* root */ 60", "/* root */ 67"));
  await code(text().replace("/* root */ 67", "/* root */ 68"));
  expect(doc.frame!.snapshot.patterns[0]!.notes[0]!.pitch).toBe(68);
  expect(doc.frame!.snapshot.mixerChannels.find((bus) => bus.name === "Room")).toMatchObject({
    balance: -0.4,
    level: 0.35,
    mute: true,
  });
});

it("keeps each comment with its original note across drags, tied occurrences and unsorted source", async () => {
  const { doc, text, code, move } = await starter();
  const input = text()
    .replace("pitch: 60, start: 0,", "/* lead 🎵 */ 'pitch' : 60, start: 0, tags: ['soft'],")
    .replace("pitch: 67, start: 1,", "pitch: /* echo */ 60, start: 0,");
  await code(input);
  await move(101, 3, 1);
  const crossing = input.replace("/* echo */ 60, start: 0,", "/* echo */ 101, start: 3,");
  expect(text()).toBe(crossing);
  await move(59, 1.25);
  const next = crossing.replace("'pitch' : 60, start: 0,", "'pitch' : 59, start: 1.25,");
  expect(text()).toBe(next);
  await move(100, 4.5, 3);
  expect(text()).toBe(next.replace("lengthBeats: 4", "lengthBeats: 5").replace("101, start: 3,", "100, start: 4.5,"));
  expect(doc.frame!.snapshot.patterns[0]!.notes.map((note) => note.pitch)).toEqual([59, 69, 64, 100]);
});

it("keeps commented notes directly editable after inserts, drags and removals", async () => {
  const { doc, text, code, move, send, project } = await starter();
  const input = text().replace("pitch: 60", "pitch: /* keep the downbeat */ 60");
  await code(input);
  const site = doc.view.sites.find((item) => item.scope === "reference" && item.placements.length === 1)!;
  await send({
    kind: "notes",
    site: site.handle,
    placement: site.placements[0]!,
    edits: [{ insert: { pitch: 72, start: 0.5, duration: 0.5, velocity: 0.8 } }],
  });
  expect(text()).toContain("pitch: /* keep the downbeat */ 60");
  expect(text()).not.toContain(".edit(");
  expect(doc.frame!.snapshot.patterns[0]!.notes).toHaveLength(5);
  await send({ kind: "undo" });
  expect(text()).toBe(input);
  await send({ kind: "redo" });
  await move(59);
  expect(text()).toContain("/* keep the downbeat */ 59");
  const changed = text().replace("/* keep the downbeat */ 59", "/* keep the downbeat */ 74");
  expect((await code(changed)).status).toBe("ready");
  const current = doc.view.sites.find((item) => item.scope === "reference" && item.placements.length === 1)!;
  const { select, note } = current.outputs[1]!;
  expect(note.pitch).toBe(72);
  await send({
    kind: "notes",
    site: current.handle,
    placement: current.placements[0]!,
    edits: [{ select, expect: note, remove: true }],
  });
  expect(text()).toBe(input.replace("downbeat */ 60", "downbeat */ 74"));
  await send({ kind: "save" });
  doc.close();
  expect((await open(project)).frame!.snapshot.patterns[0]!.notes.map((note) => note.pitch)).toEqual([74, 67, 69, 64]);
});

it("allows a handwritten pitch after dragging across another note then back onto its beat", async () => {
  const { doc, text, code, move, send, project } = await starter(".oxi");
  await code(text().replace("pitch: 60", "pitch: /* lead 🎵 */ 60").replaceAll("\n", "\r\n"));
  await move(60, 2.5);
  await move(60, 2, 3);
  expect(text()).not.toContain(".edit(");
  expect(text()).toContain("/* lead 🎵 */ 60, start: 2,");
  const fixed = text().replace("/* lead 🎵 */ 60", "/* lead 🎵 */ 62");
  expect((await code(fixed)).status).toBe("ready");
  await send({ kind: "undo" });
  expect(text()).toContain("/* lead 🎵 */ 60, start: 2,");
  await send({ kind: "redo" });
  expect(text()).toBe(fixed);
  await send({ kind: "save" });
  doc.close();
  const reopened = await open(project);
  expect(reopened.frame!.snapshot.patterns[0]!.notes.map((note) => note.pitch)).toEqual([67, 69, 64, 62]);
  expect(reopened.view.files.find((file) => file.path === reopened.view.entry)!.text).toBe(fixed);
});

it("preserves derived music when a user-defined use() reads the channel level", async () => {
  const { doc, text, code, send } = await starter();
  const input = text()
    .replace(
      "const melody",
      "const meter = { use: (channel: { level: number }) => channel.level * 120 };\nconst melody",
    )
    .replace("pitch: 60", "pitch: meter.use(keys)");
  await code(input);
  await send({ kind: "project", edit: { kind: "channel", index: 0, values: { level: 0.3 } } });
  expect(text()).toContain("level: 0.5");
  expect(doc.frame!.snapshot.channels[0]!.level).toBe(0.3);
  expect(doc.frame!.snapshot.patterns[0]!.notes[0]!.pitch).toBe(60);
});

it("edits the effective override even if it equals the original literal and no other code reads it", async () => {
  const { doc, text, code, send } = await starter();
  await code(
    text().replace("export default project;", 'export default project.configure({ kind: "tempo", bpm: 120 });'),
  );
  await send({ kind: "project", edit: { kind: "tempo", bpm: 142 } });
  expect(text()).toContain("setTempo(120)");
  expect(text().match(/\.configure\(/g)).toHaveLength(1);
  expect(doc.frame!.snapshot.tempoMap[0]!.bpm).toBe(142);
});

it("retains computed values, downstream readers and explicit overrides, even when their values match", async () => {
  const { doc, text, code, send } = await starter();
  const input = text()
    .replace("level: 0.5", "level: 1 / 2")
    .replace(
      "export default project;",
      `
const original = project.tempoMap[0].bpm;
export default project.configure({ kind: "tempo", bpm: 120 });`,
    );
  await code(input);
  await send({ kind: "project", edit: { kind: "tempo", bpm: 150 } });
  await send({ kind: "project", edit: { kind: "channel", index: 0, values: { level: 0.3 } } });
  expect(text()).toContain("setTempo(120)");
  expect(text()).toContain("level: 1 / 2");
  expect(doc.frame!.snapshot.tempoMap[0]!.bpm).toBe(150);
  expect(doc.frame!.snapshot.channels[0]!.level).toBe(0.3);
});
