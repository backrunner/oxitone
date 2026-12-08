import { execFile } from "node:child_process";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { createAutomationNamespace, Pattern, Project } from "@oxitone/core";
import { readAudioAnalysis } from "@oxitone/native";
import { audioAnalysisSchema, audioInspectionSchema } from "@oxitone/protocol";
import { expect, it } from "vitest";

const execute = promisify(execFile);
const cli = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
function song() {
  const project = new Project({ name: "Shared source", seed: 123 });
  const channel = project.addChannel({ name: "Source" });
  const track = project.addTrack("Part").use(channel);
  track
    .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 43, start: 0, duration: 3, velocity: 0.7 }] }))
    .at({ bar: 1 });
  return { project, channel, track };
}
it("inspects a portable project and a TypeScript entry; probes use the project's scheduled keys", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-inspect-cli-"));
  try {
    const { project, channel } = song();
    const portable = join(dir, "song");
    await project.save(portable);
    const run = async (...args: string[]) =>
      audioInspectionSchema.parse(JSON.parse((await execute(process.execPath, [cli, "inspect", ...args])).stdout));
    const result = await run(portable, dir, "--probe", channel.id, "--audio");
    expect(result.selection).toEqual({ kind: "probe", channelId: channel.id, notes: [{ pitch: 43, velocity: 0.7 }] });
    expect(result.signals[0]).toMatchObject({
      tap: { stage: "instrument", channelId: channel.id, port: 0 },
      digitalSilence: false,
    });
    const artifact = (file: string) => readFile(join(result.directory, file));
    expect((await artifact(result.signals[0]!.audio!)).subarray(0, 4).toString()).toBe("RIFF");
    expect((await artifact(result.overview)).subarray(0, 8).toString("hex")).toBe("89504e470d0a1a0a");
    expect((await artifact(result.observations)).toString()).toContain("MIDI 43");
    const source = fileURLToPath(new URL("../../../../examples/offline/src/pattern-parts.ts", import.meta.url));
    const short = await run(source, dir, "--frames", "133..2011", "--tap", "master");
    expect(short).toMatchObject({
      startFrame: "133",
      endFrame: "2011",
      signals: [{ audio: null, digitalSilence: false }],
    });
    const before = await readdir(dir);
    await expect(run(portable, dir, "--tap", `instrument:${channel.id}:15`)).rejects.toThrow();
    expect(await readdir(dir)).toEqual(before);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

it("keeps Session controls, the accepted snapshot and project authoring isolated", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-inspect-session-"));
  const { project, channel } = song();
  const session = await project.compile({ audioBackend: "simulated" });
  try {
    const options = {
      path: dir,
      start: { frames: "18293" },
      end: { frames: "24267" },
      taps: [{ stage: "master" } as const],
    };
    const original = await project.inspectAudio(options);
    await session.setParameter(channel.id, "level", 0, 0);
    project.addMarker("Subsequent edit", 1);
    const controlled = await session.inspectAudio(options);
    const revised = await project.inspectAudio(options);
    expect(controlled.snapshotSha256).toBe(original.snapshotSha256);
    expect(controlled.signals[0]!.pcmSha256).not.toBe(original.signals[0]!.pcmSha256);
    expect(revised.snapshotSha256).not.toBe(original.snapshotSha256);
    expect(revised.signals[0]!.pcmSha256).toBe(original.signals[0]!.pcmSha256);
    expect(
      JSON.parse(await readFile(join(controlled.directory, controlled.catalog), "utf8")).hostParameterEvents,
    ).toContainEqual({ entityId: channel.id, parameterId: "level", value: 0, atFrame: "0" });
    const data = await readAudioAnalysis(controlled);
    expect(data.catalog.hostParameterEvents).toContainEqual({
      entityId: channel.id,
      parameterId: "level",
      value: 0,
      atFrame: "0",
    });
    expect(data.events[0]).toMatchObject({ kind: "heldAtStart", onFrame: "0", frame: "18293", pitch: 43 });
    expect(data.signals[0]!.pcmSha256).toBe(controlled.signals[0]!.pcmSha256);
    const olderIndex = audioInspectionSchema.parse({ ...controlled, analysis: undefined });
    await expect(readAudioAnalysis(olderIndex)).rejects.toMatchObject({ code: "AssetUnavailable" });
  } finally {
    await session.dispose();
    await rm(dir, { recursive: true, force: true });
  }
});

it("emits standalone JSON from saved and logging source projects, with aligned numeric spectra", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-analysis-cli-"));
  try {
    const { project, channel } = song();
    const saved = join(dir, "song");
    await project.save(saved);
    const source = fileURLToPath(new URL("../../../../examples/offline/src/pattern-parts.ts", import.meta.url));
    const logging = join(dir, "logging.ts");
    await writeFile(
      logging,
      `process.stdout.write("authoring log\\n");\nexport { default } from ${JSON.stringify(source)};`,
    );
    for (const input of [saved, logging]) {
      const args = [cli, "inspect", input, dir, "--frames", "137..883", "--tap", "master", "--json"];
      if (input === saved) args.push("--tap", `instrument:${channel.id}`);
      const before = new Set(await readdir(dir));
      const { stdout, stderr } = await execute(process.execPath, args);
      if (input === logging) expect(stderr).toContain("authoring log");
      const [run] = (await readdir(dir)).filter((name) => !before.has(name));
      expect(stdout).toBe(await readFile(join(dir, run!, "analysis.json"), "utf8"));
      const copy = join(dir, "standalone.json");
      await writeFile(copy, stdout);
      const analysis = await readAudioAnalysis(copy);
      await writeFile(copy, JSON.stringify({ ...analysis, startFrame: "invalid-frame" }));
      await expect(readAudioAnalysis(copy)).rejects.toMatchObject({ code: "InvalidProject" });
      expect(analysis.columnEdgesFrames).toEqual(["137", "386", "635", "883"]);
      expect(
        audioAnalysisSchema.safeParse({ ...analysis, columnEdgesFrames: ["137", "385", "635", "883"] }).success,
      ).toBe(false);
      expect(analysis.signals[0]!.spectrogramDbfs).toHaveLength(3);
      expect(analysis.signals[0]!.spectrogramDbfs![0]).toHaveLength(80);
      expect(analysis.events[0]?.kind).toBe("heldAtStart");
      if (input === saved) {
        expect(analysis.signals[1]!.tap).toMatchObject({ stage: "instrument", channelId: channel.id });
        expect(analysis.catalog.channels[0]!.trackIds).toContain(analysis.events[0]!.trackId);
      }
      analysis.signals[0]!.spectrogramDbfs!.pop();
      expect(audioAnalysisSchema.safeParse(analysis).success).toBe(false);
      await writeFile(copy, JSON.stringify({ ...analysis, formatVersion: 2 }));
      await expect(readAudioAnalysis(copy)).rejects.toMatchObject({ code: "ProtocolVersionUnsupported" });
    }
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

it("auditions two tracks sharing an instrument while retaining the tempo and level lanes on other tracks", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-inspect-group-"));
  try {
    const { project, channel, track } = song();
    const answer = project.addTrack("Answer").use(channel);
    answer
      .add(new Pattern({ lengthBeats: 3, notes: [{ pitch: 67, start: 0, duration: 2, velocity: 0.8 }] }))
      .at({ bar: 2 });
    project.addTimeSignature({ startBar: 2, numerator: 3, denominator: 4 });
    project.automateParameter({
      target: { kind: "project" },
      scope: "project",
      parameter: "tempo",
      value: Math.log(175 / 20) / Math.log(999 / 20),
      interpolation: "step",
      startBeat: 1,
      durationBeats: 5,
      trackName: "Tempo control",
    });
    const controls = project.addTrack("Level control");
    const lane = project.addAutomationLane(
      { entityId: channel.id, parameterId: "level" },
      createAutomationNamespace().line(0.15, 0.95, 6),
      { playback: "playlist" },
    );
    project.createAutomationClip(lane, controls, 0, 6);
    const options = { path: dir, start: { bar: 1 }, end: { bar: 3 }, taps: [{ stage: "master" } as const] };
    const mix = await project.inspectAudio(options);
    const audition = await project.inspectAudio({
      ...options,
      selection: { kind: "audition", trackIds: [track.id, answer.id] },
    });
    expect(audition.regions).toEqual(mix.regions);
    expect(audition.regions[1]?.timeSignature).toEqual([3, 4]);
    expect(audition.noteOnCount).toBe(2);
    expect(audition.signals[0]?.pcmSha256).toBe(mix.signals[0]?.pcmSha256);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
