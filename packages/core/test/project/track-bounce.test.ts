import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, expect, it } from "vitest";
import { inspectSample } from "@oxitone/native";
import { ErrorCode, type TrackBounce } from "@oxitone/protocol";
import { createAutomationNamespace, Pattern, Project, type Track } from "../../src/index.js";

let directory: string;
beforeEach(() => {
  directory = mkdtempSync(join(tmpdir(), "oxitone-bounce-"));
});
afterEach(() => rmSync(directory, { recursive: true, force: true }));

const automation = createAutomationNamespace();
const silent: TrackBounce["sample"] = {
  assetUri: "assets/a.wav",
  sha256: "a".repeat(64),
  format: "wav",
  sampleRate: 48_000,
  channels: 2,
  frames: "4800",
};

function song() {
  const project = new Project({ seed: 9 });
  const bus = project.addMixerChannel({
    name: "band",
    inserts: [{ pluginId: "oxitone.saturator", pluginVersion: "1.0.0", parameters: {} }],
  });
  const part = (name: string, pitch: number) => {
    const channel = project.addChannel({
      name,
      mixerChannelId: bus.id,
      level: 0.6,
      effectChain: [{ pluginId: "oxitone.delay", pluginVersion: "1.0.0", parameters: {}, mix: 0.3 }],
    });
    const notes = [0, 1, 2].map((start) => ({ pitch: pitch + start, start, duration: 0.5, velocity: 0.8 }));
    const track = project.addTrack(name).use(channel);
    track.add(new Pattern({ lengthBeats: 4, notes })).at({ bar: 1 });
    return { channel, track };
  };
  return { project, bus, bass: part("bass", 40), lead: part("lead", 72) };
}

function samples(path: string): Float32Array {
  const bytes = readFileSync(path);
  for (let offset = 12; offset + 8 <= bytes.length;) {
    const length = bytes.readUInt32LE(offset + 4);
    if (bytes.toString("ascii", offset, offset + 4) === "data")
      return Float32Array.from({ length: length / 4 }, (_, i) => bytes.readFloatLE(offset + 8 + i * 4));
    offset += 8 + length + (length % 2);
  }
  throw new Error("WAV missing data chunk");
}

async function mix(project: Project, name: string): Promise<Float32Array> {
  const report = await project.renderAudio({ path: join(directory, `${name}.wav`), dither: "none" });
  return samples(report.files[0]!.path);
}

async function bounce(project: Project, track: Track): Promise<void> {
  const { files } = await project.mixdownTrack(track, { path: join(directory, `${track.id}.wav`) });
  const assetUri = files[0]!.path;
  const { sha256, format, sampleRate, channels, frames } = inspectSample(assetUri);
  const sample = { assetUri, sha256, format, sampleRate, channels, frames } as TrackBounce["sample"];
  project.bounceTrack({ track: project.tracks.indexOf(track), sample });
}

function difference(a: Float32Array, b: Float32Array): number {
  expect(a).toHaveLength(b.length);
  return a.reduce((max, value, i) => Math.max(max, Math.abs(value - b[i]!)), 0);
}

it("bounces several tracks of one project", async () => {
  const { project, bass, lead } = song();
  const before = await mix(project, "before");
  await bounce(project, bass.track);
  await bounce(project, lead.track);
  expect(new Set(project.samples.map((sample) => sample.id)).size).toBe(2);
  expect(project.tracks.map((track) => track.enabled)).toEqual([false, false, true, true]);
  expect(difference(await mix(project, "after"), before)).toBeLessThan(1e-4);
});

it("swaps a track for its audio without changing the mix", async () => {
  const { project, bus, bass, lead } = song();
  // One lane is printed into the file. The others control the bus and the other track.
  for (const [entityId, from, to] of [
    [bass.channel.id, 0.2, 0.9],
    [bus.id, 1, 0.3],
    [lead.channel.id, 0.9, 0.1],
  ] as const) {
    const ramp = automation.curve([
      { beat: 0, value: from },
      { beat: 4, value: to },
    ]);
    const lane = project.addAutomationLane({ entityId, parameterId: "level" }, ramp, { playback: "playlist" });
    project.createAutomationClip(lane, bass.track, 0, 4);
  }
  const before = await mix(project, "before");
  await bounce(project, bass.track);

  const audio = project.tracks[2]!;
  const channel = project.channels[2]!;
  expect(audio.name).toBe("bass (bounced)");
  expect(audio.channelIds).toEqual([channel.id]);
  expect(channel).toMatchObject({ mixerChannelId: bus.id, level: 1, pan: 0, effectChain: [] });
  expect(bass.track.enabled).toBe(false);
  expect(project.automationClips.map((clip) => clip.trackId)).toEqual([bass.track.id, audio.id, audio.id]);
  expect(difference(before, await mix(project, "after"))).toBeLessThan(1e-4);
});

it("keeps automation for a channel another track still plays", () => {
  const { project, bass, lead } = song();
  lead.track.use(bass.channel);
  const lane = project.addAutomationLane(
    { entityId: bass.channel.id, parameterId: "level" },
    automation.constant(0.5),
    { playback: "playlist" },
  );
  project.createAutomationClip(lane, bass.track, 0, 4);
  project.bounceTrack({ track: 0, sample: silent });
  expect(project.automationClips[0]!.trackId).toBe(project.tracks[2]!.id);
});

it("carries mute and solo over to the audio", () => {
  const { project, bass, lead } = song();
  bass.track.solo = true;
  lead.track.mute = true;
  lead.channel.solo = true;
  project.bounceTrack({ track: 0, sample: silent });
  project.bounceTrack({ track: 1, sample: silent });
  expect(project.tracks.slice(2).map(({ mute, solo }) => [mute, solo])).toEqual([
    [false, true],
    [true, false],
  ]);
  expect(project.channels.slice(2).map((channel) => channel.solo)).toEqual([false, true]);
});

it("refuses a track one file cannot replace, and changes nothing", () => {
  const { project, bass, lead } = song();
  const other = project.addMixerChannel({ name: "other" });
  lead.channel.mixerChannelId = other.id;
  lead.track.use(bass.channel);
  bass.track.enabled = false;
  project.addTrack("empty");
  const before = project.snapshot();
  const attempt = (track: number) => () => project.bounceTrack({ track, sample: silent });
  const unsupported = expect.objectContaining({ code: ErrorCode.EditNotRepresentable });
  expect(attempt(0)).toThrow(unsupported);
  expect(attempt(1)).toThrow(/several mixer buses/);
  expect(attempt(2)).toThrow(/no channel/);
  expect(attempt(9)).toThrow(expect.objectContaining({ code: ErrorCode.EditTargetMissing }));
  expect(project.snapshot()).toEqual(before);
});
