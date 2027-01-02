import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, expect, it } from "vitest";
import { ErrorCode } from "@oxitone/protocol";
import { inspectSample } from "@oxitone/native";
import { Pattern, Project } from "../../src/index.js";

let directory: string;
beforeEach(() => {
  directory = mkdtempSync(join(tmpdir(), "oxitone-mixdown-"));
});
afterEach(() => rmSync(directory, { recursive: true, force: true }));

const exact = { bitDepth: "float32", dither: "none", tailSeconds: 0 } as const;

function samples(path: string): number[] {
  const bytes = readFileSync(path);
  for (let offset = 12; offset + 8 <= bytes.length;) {
    const length = bytes.readUInt32LE(offset + 4);
    if (bytes.toString("ascii", offset, offset + 4) === "data")
      return Array.from({ length: length / 4 }, (_, index) => bytes.readFloatLE(offset + 8 + index * 4));
    offset += 8 + length + (length % 2);
  }
  throw new Error("WAV missing data chunk");
}

function song() {
  const project = new Project({ seed: 9 });
  const bus = project.addMixerChannel({ name: "band" });
  const part = (name: string, pitch: number, start: number) => {
    const channel = project.addChannel({ name, mixerChannelId: bus.id });
    const notes = [{ pitch, start, duration: 1, velocity: 0.8 }];
    const track = project.addTrack(name).use(channel);
    track.add(new Pattern({ lengthBeats: 4, notes })).at({ bar: 1 });
    return track;
  };
  return { project, bus, bass: part("bass", 40, 0), lead: part("lead", 72, 2) };
}

const peak = (audio: number[]) => audio.reduce((max, value) => Math.max(max, Math.abs(value)), 0);

it("writes one file for one track, aligned with the whole project", async () => {
  const { project, bass, lead } = song();
  const full = await project.renderAudio({ path: join(directory, "full.wav"), ...exact });
  const report = await project.mixdownTrack(lead, { path: join(directory, "lead.wav"), ...exact });
  expect(report.files).toHaveLength(1);
  expect(report.files[0]).toMatchObject({ stem: lead.id, format: "wav" });
  const audio = samples(report.files[0]!.path);
  expect(audio).toHaveLength(samples(full.files[0]!.path).length);
  expect(peak(audio.slice(0, 48_000))).toBe(0);
  expect(peak(audio.slice(96_000))).toBeGreaterThan(0.01);

  // An ID and a compressed format work the same way.
  const flac = await project.mixdownTrack(bass.id, { path: join(directory, "bass.flac"), format: "flac" });
  expect(flac.files[0]).toMatchObject({ stem: bass.id, format: "flac" });
});

it("replaces a track with its file and leaves the mix alone", async () => {
  const { project, bus, bass } = song();
  const before = samples((await project.renderAudio({ path: join(directory, "before.wav"), ...exact })).files[0]!.path);
  const { files } = await project.mixdownTrack(bass, { path: join(directory, "bass.wav"), ...exact });

  const path = files[0]!.path;
  const { sha256, format, sampleRate, channels, frames } = inspectSample(path);
  const sample = project.addSample({
    assetUri: path,
    sha256,
    format,
    sampleRate,
    channels: channels as 2,
    frames: BigInt(frames),
  });
  const channel = project.addChannel({ name: "bass audio", mixerChannelId: bus.id });
  project.addTrack("bass audio").use(channel).sample(sample).at({ bar: 1 });
  bass.enabled = false;

  const after = samples((await project.renderAudio({ path: join(directory, "after.wav"), ...exact })).files[0]!.path);
  expect(after).toHaveLength(before.length);
  expect(after.reduce((max, value, i) => Math.max(max, Math.abs(value - before[i]!)), 0)).toBeLessThan(1e-4);
});

it("rejects an unknown track and a stem directory", async () => {
  const { project, bass } = song();
  const path = join(directory, "none.wav");
  await expect(project.mixdownTrack("trk_missing", { path })).rejects.toMatchObject({
    code: ErrorCode.InvalidProject,
    message: expect.stringContaining("trk_missing"),
  });
  await expect(project.renderAudio({ path, stems: "tracks", track: { id: bass.id } })).rejects.toMatchObject({
    code: ErrorCode.InvalidProject,
  });
});
