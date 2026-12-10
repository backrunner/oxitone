import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { createEngine, dispose, registerOxp, renderWav } from "oxitone";
import createProject, { dubstep } from "../song.js";
import { horizonOxpRegistrations } from "../plugin.js";
import { outputRoot } from "../paths.js";
import { inspectSections } from "./verify.js";
import { MIX_BUS_DB } from "../mix/gain-staging.js";

/**
 * Floors of each bus's own level. A stem is the bus as it reaches the master, `MIX_BUS_DB` lower,
 * so the check adds that back before comparing.
 */
const dropFloors = [
  ["Drums · glue", -24],
  ["Sub · short kick duck", -26],
  ["Bassline · harmonic foundation", -27],
  ["Chords · rhythmic duck", -26],
  ["Hook · center", -27],
  ["Harmony · sustained inner voices", -35],
] as const;
const heavyFloors = [
  ["Drums · glue", -24],
  ["Sub · short kick duck", -26],
  ["Mid bass · kick sidechain", -27],
  ["Chords · rhythmic duck", -30],
  ["Voice · chopped vowel", -36],
] as const;
const breakFloors = [
  ["Piano · close and hall pairs", -38],
  ["Strings and plucked instruments", -37],
  ["Harmony · sustained inner voices", -38],
] as const;
const introFloors = [
  ["Piano · close and hall pairs", -35],
  ["Orbit · pulse and echoes", -39],
  ["Drums · glue", -43],
] as const;
// Kick, snare and tops feed the drum group, so their own Master contributions are silent by design.
const excerpts = [
  { directory: "intro-stems", name: "First light · call and answer", start: 1, leadIn: 0, floors: introFloors },
  { directory: "drop-stems", name: "Open sky · hook", start: 25, leadIn: 0, floors: dropFloors },
  { directory: "break-stems", name: "Weightless · first piano statement", start: 41, leadIn: 2, floors: breakFloors },
  { directory: "drop-ii-stems", name: "Undertow · bass sentences", start: 73, leadIn: 0, floors: heavyFloors },
  { directory: "final-stems", name: "Beyond · final chorus", start: 81, leadIn: 0, floors: dropFloors },
];

const engine = createEngine({ allowPlugins: "any", loadBuiltins: false });
try {
  const project = createProject();
  const registrations = project.registeredOxpPlugins.length ? project.registeredOxpPlugins : horizonOxpRegistrations();
  for (const registration of registrations) registerOxp(engine, registration);
  const snapshot = project.snapshot();
  for (const excerpt of excerpts) {
    const path = join(outputRoot, excerpt.directory);
    await mkdir(path, { recursive: true });
    // Direct master contributions retain the kick detector and the scored ducking envelopes.
    const result = renderWav(engine, snapshot, {
      path,
      start: { bar: excerpt.start - excerpt.leadIn },
      end: { bar: excerpt.start + 8 },
      tailSeconds: 0,
      bitDepth: 24,
      dither: "none",
      stems: "mixer-channels",
    });
    const files = result.files.map((file) => ({
      ...file,
      name: snapshot.mixerChannels.find((channel) => channel.id === file.stem)?.name ?? "Master",
      level: inspectSections(file.path, [[excerpt.name, excerpt.leadIn]], dubstep.bpm, 8 + excerpt.leadIn)[0]!,
    }));
    for (const [name, floor] of excerpt.floors) {
      const stem = files.find((file) => file.name === name);
      const busRms = stem && stem.level.rmsDbfs - MIX_BUS_DB;
      assert(
        busRms !== undefined && busRms > floor,
        `${excerpt.name} / ${name} measured ${busRms} dBFS RMS on its bus, expected above ${floor}`,
      );
    }
    if (excerpt.leadIn) {
      const rms = (name: string) => files.find((f) => f.name === name)!.level.rmsDbfs;
      assert(
        rms("Piano · close and hall pairs") > rms("Harmony · sustained inner voices") - 5,
        "Sustained harmony masks the break piano",
      );
    }
    const report = {
      ...result,
      sourceStartBar: excerpt.start - excerpt.leadIn,
      measuredStartBar: excerpt.start,
      measuredBars: 8,
      files,
    };
    await writeFile(join(path, "report.json"), `${JSON.stringify(report, null, 2)}\n`);
    console.log(
      excerpt.name,
      files.map(({ name, level }) => ({ name, rmsDbfs: level.rmsDbfs })),
    );
  }
} finally {
  dispose(engine);
}
