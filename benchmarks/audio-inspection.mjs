// Cover all assignments of two sources to three independently varied musical properties.
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { Pattern, Project, wavetable } from "../packages/core/dist/index.js";
import { readAudioAnalysis } from "../packages/native/dist/index.js";

const root = resolve(process.argv[2] ?? "target/inspection-reading-test");
await mkdir(root, { recursive: true });
for (const [caseName, late, decays, indirect] of [
  ["one", "B", "A", "B"],
  ["two", "A", "B", "A"],
  ["three", "A", "A", "B"],
  ["four", "B", "B", "A"],
  ["five", "A", "A", "A"],
  ["six", "B", "B", "B"],
  ["seven", "A", "B", "B"],
  ["eight", "B", "A", "A"],
]) {
  const path = join(root, caseName);
  const project = new Project({ name: "Study", seed: 91, sampleRate: 48000, blockSize: 128 });
  project.setTempo(120);
  const relay = project.addMixerChannel({ name: "R" });
  const taps = [{ stage: "master" }];
  const sources = [];
  for (const label of ["A", "B"]) {
    const delayed = label === late;
    const bus = project.addMixerChannel({ name: label, masterSendRatio: label === indirect ? 0 : 1 });
    if (label === indirect) bus.send(relay, { ratio: 1 });
    const channel = project.addChannel({
      name: label,
      mixerChannelId: bus.id,
      instrument: wavetable({
        oscA: { wave: "sine" },
        amp: {
          attack: 0.002,
          decay: label === decays ? 0.06 : 0.15,
          sustain: label === decays ? 0.002 : 0.9,
          release: 0.03,
        },
      }),
    });
    const track = project.addTrack(label).use(channel);
    track
      .add(
        new Pattern({
          lengthBeats: 8,
          notes: [0, 4].map((start) => ({ pitch: 60, velocity: 0.8, start, duration: 3 })),
        }),
      )
      .at({ bar: delayed ? 2 : 1 });
    sources.push({ label, channelId: channel.id, busId: bus.id, trackId: track.id });
    taps.push(
      { stage: "instrument", channelId: channel.id },
      { stage: "bus", busId: bus.id },
      { stage: "masterSend", busId: bus.id },
    );
  }
  // Freeze the scoring key before inspecting any rendered signal.
  await mkdir(path, { recursive: true });
  await writeFile(join(path, "key.json"), JSON.stringify({ late, decays, indirect }));
  const report = await project.inspectAudio({ path, start: { bar: 1 }, end: { bar: 4 }, taps, includeAudio: true });
  const { catalog, events, signals, regions, sampleRate, columnEdgesFrames } = await readAudioAnalysis(report);
  const edges = columnEdgesFrames.map(BigInt);
  const evidence = [];
  const clips = [];
  const round = (value) => (value === null ? null : Math.round(value * 10) / 10);
  for (const { label, channelId, busId, trackId } of sources) {
    const ons = events.filter((e) => e.kind === "noteOn" && e.trackId === trackId);
    const first = BigInt(ons[0].frame);
    const spec = signals.find((s) => s.tap.stage === "instrument" && s.tap.channelId === channelId);
    clips.push({ source: label, path: join(report.directory, spec.audio), startFrame: Number(first) });
    const sourceLevel = (ms) => {
      const frame = first + BigInt(Math.round((ms * sampleRate) / 1000));
      const column = edges.findIndex((edge) => edge > frame) - 1;
      return column < 0 ? null : round(spec.columnRmsDbfs[column]);
    };
    const bus = catalog.buses.find((b) => b.id === busId);
    const busLevel = (stage) => round(signals.find((s) => s.tap.stage === stage && s.tap.busId === busId).rmsDbfs);
    evidence.push({
      source: label,
      noteOnBars: ons.map(
        (e) => regions.find((r) => BigInt(e.frame) >= BigInt(r.startFrame) && BigInt(e.frame) < BigInt(r.endFrame)).bar,
      ),
      gateSeconds:
        Number(BigInt(events.find((e) => e.kind === "noteOff" && e.trackId === trackId).frame) - first) / sampleRate,
      sourceRmsDbfsAtMs: [25, 250, 750].map((ms) => [ms, sourceLevel(ms)]),
      busRmsDbfs: busLevel("bus"),
      directMasterSendRmsDbfs: busLevel("masterSend"),
      routeDestinations: bus.sends.map((s) => catalog.buses.find((b) => b.id === s.destinationId).name),
    });
  }
  const observations = await readFile(join(report.directory, report.observations), "utf8");
  await writeFile(
    join(path, "input.json"),
    JSON.stringify({ image: join(report.directory, report.overview), evidence, observations, clips }, null, 2),
  );
}
