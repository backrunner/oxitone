import { mkdir, mkdtemp, readdir, readFile, realpath, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { renderAudio } from "@oxitone/native";
import { afterEach, expect, it } from "vitest";
import { withProjectEngine } from "../../src/source/document/project-validate.js";
import { ProjectDocument } from "../../src/source/index.js";

const cleanup: (() => Promise<unknown>)[] = [];
afterEach(async () => {
  for (const run of cleanup.splice(0).reverse()) await run();
});

const SOURCE = `import { Project, chord } from '@oxitone/core';
const project = new Project({ seed: 4 });
const band = project.addMixerChannel({ name: 'Band' });
const keys = project.addChannel({ name: 'Keys', mixerChannelId: band.id, level: 0.5 });
const pad = project.addChannel({ name: 'Pad', mixerChannelId: band.id });
project.addTrack('Keys').use(keys).pattern(chord(60, 'major')).at({ bar: 1 });
project.addTrack('Pad').use(pad).pattern(chord(48, 'minor')).at({ bar: 1 });
project.addTrack('Rest').use(pad);
export default project;
`;

async function open() {
  const root = await realpath(await mkdtemp(join(tmpdir(), "oxitone-bounce-doc-")));
  cleanup.push(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  const core = fileURLToPath(new URL("../../../core", import.meta.url));
  await symlink(core, join(root, "node_modules/@oxitone/core"), "dir");
  const entry = join(root, "song.ts");
  await writeFile(entry, SOURCE);
  const doc = await ProjectDocument.open({ entry });
  cleanup.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  return { root, entry, doc };
}

async function pcm(doc: ProjectDocument, root: string, name: string): Promise<Float32Array> {
  const path = join(root, `${name}.wav`);
  const frame = doc.frame!;
  withProjectEngine(frame, (engine) =>
    renderAudio(engine, frame.snapshot, { path, assetBaseDir: frame.assetBaseDir ?? root }),
  );
  const bytes = await readFile(path);
  const data = bytes.subarray(bytes.indexOf("data") + 8);
  return Float32Array.from({ length: Math.floor(data.length / 4) }, (_, i) => data.readFloatLE(i * 4));
}

const staged = async () => (await readdir(tmpdir())).filter((name) => /^oxitone-bounce-(?!doc-)/.test(name));

it("bounces a track in one undoable, saved and reopenable edit", async () => {
  const { root, entry, doc } = await open();
  const leftovers = await staged();
  const before = await pcm(doc, root, "before");
  await doc.bounceTrack(0, 0);

  const snapshot = doc.frame!.snapshot;
  const track = (name: string) => snapshot.tracks.find((candidate) => candidate.name === name)!;
  expect(track("Keys").enabled).toBe(false);
  const audio = track("Keys (bounced)");
  const channel = snapshot.channels.find((candidate) => candidate.id === audio.channelIds[0])!;
  expect(channel.mixerChannelId).toBe(snapshot.mixerChannels.find((bus) => bus.name === "Band")!.id);
  expect(snapshot.samples[0]!.assetUri).toMatch(/^assets\/samples\/[a-f0-9]{64}\.wav$/);
  const after = await pcm(doc, root, "after");
  expect(after).toHaveLength(before.length);
  expect(after.reduce((max, value, i) => Math.max(max, Math.abs(value - before[i]!)), 0)).toBeLessThan(1e-4);
  expect(await staged()).toEqual(leftovers);

  await doc.save(1);
  const source = await readFile(entry, "utf8");
  expect(source).toContain(".bounceTrack(");
  expect(source).not.toMatch(/oxitone-bounce-(?!doc-)|trk_|smp_/);
  const reopened = await ProjectDocument.open({ entry });
  cleanup.push(async () => reopened.close());
  expect(reopened.view.status, reopened.view.diagnostic?.message).toBe("ready");
  expect(reopened.frame!.snapshot.tracks).toEqual(snapshot.tracks);

  await doc.undo(1);
  expect(doc.frame!.snapshot.tracks).toHaveLength(3);
  expect(doc.frame!.snapshot.tracks.every((candidate) => candidate.enabled !== false)).toBe(true);
}, 60_000);

it("refuses silent and missing tracks without touching the draft", async () => {
  const { root, doc } = await open();
  const files = doc.view.files;
  await expect(doc.bounceTrack(0, 2)).rejects.toThrow(/silent/);
  await expect(doc.bounceTrack(0, 7)).rejects.toMatchObject({ code: "EditTargetMissing" });
  expect(doc.view).toMatchObject({ status: "ready", revision: 0, files });
  expect(await readdir(root)).not.toContain("assets");
}, 60_000);
