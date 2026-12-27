import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { createEngine, dispose, registerOxp, renderWav } from "oxitone";
import createProject, { dubstep } from "../song.js";
import { horizonOxpRegistrations } from "../plugin.js";
import { outputRoot } from "../paths.js";
import { inspectSections } from "./verify.js";
import { MIX_BUS_DB } from "../mix/gain-staging.js";
import { form } from "../score/form.js";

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
const undertowFloors = [
  ["Drums · glue", -24],
  ["Sub · short kick duck", -21],
  ["Growl rack · kick sidechain", -19],
  ["Chords · rhythmic duck", -33],
  ["Hook · center", -36],
] as const;
const breakFloors = [
  ["Piano · close and hall pairs", -38],
  ["Strings and plucked instruments", -37],
  ["Harmony · sustained inner voices", -38],
] as const;
// The last eight bars deliberately fade the inner voices behind piano and cello.
const outroFloors = [
  ["Piano · close and hall pairs", -34],
  ["Strings and plucked instruments", -38],
  ["Space · long hall", -42],
] as const;
const introFloors = [
  ["Piano · close and hall pairs", -35],
  ["Orbit · pulse and echoes", -39],
  ["Strings and plucked instruments", -38],
  ["Transitions · risers and impacts", -44],
  ["Hook · dotted echo", -49],
  ["Drums · glue", -43],
] as const;
// Kick, snare and tops feed the drum group, so their own Master contributions are silent by design.
const excerpts = [
  {
    directory: "intro-stems",
    name: "First light · call and answer",
    start: form.intro + 1,
    leadIn: 0,
    floors: introFloors,
  },
  { directory: "drop-stems", name: "Open sky · hook", start: form.dropI + 1, leadIn: 0, floors: dropFloors },
  {
    directory: "break-stems",
    name: "Weightless · first piano statement",
    start: form.breakdown + 1,
    leadIn: 2,
    floors: breakFloors,
  },
  {
    directory: "drop-ii-stems",
    name: "Undertow · cut-up drop",
    start: form.dropII + 1,
    leadIn: 0,
    floors: undertowFloors,
  },
  { directory: "final-stems", name: "Beyond · final chorus", start: form.finale + 1, leadIn: 0, floors: dropFloors },
  {
    directory: "reprise-stems",
    name: "Afterglow · handoff to the piano",
    start: form.reprise + 1,
    leadIn: 2,
    floors: breakFloors,
  },
  {
    directory: "outro-stems",
    name: "Horizon · cello across the bar line",
    start: form.outro + 1,
    leadIn: 2,
    floors: outroFloors,
  },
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
      if (excerpt.start === form.breakdown + 1) {
        // Only the first four bars need support. Averaging the whole break would hide a loud pad.
        const phrases = (name: string) =>
          inspectSections(
            files.find((f) => f.name === name)!.path,
            [
              ["Piano", excerpt.leadIn],
              ["Cello", excerpt.leadIn + 4],
            ],
            dubstep.bpm,
            excerpt.leadIn + 8,
          );
        const [pad, tail] = phrases("Mist · break atmosphere");
        const [piano] = phrases("Piano · close and hall pairs");
        const gap = piano!.rmsDbfs - pad!.rmsDbfs;
        assert(gap > 3 && gap < 10, `Break pad must sit behind the piano, measured gap ${gap} dB`);
        assert(tail!.rmsDbfs < pad!.rmsDbfs - 15, "Break pad obscures the cello entrance");
      }
      assert(
        rms("Piano · close and hall pairs") > rms("Harmony · sustained inner voices") - 5,
        `${excerpt.name} / sustained harmony masks the piano`,
      );
      if (excerpt.start > form.reprise) {
        const piano = rms("Piano · close and hall pairs");
        const backing = rms("Harmony · sustained inner voices");
        assert(piano - backing > (excerpt.start === form.outro + 1 ? 8 : 3), "Piano lost the foreground");
        for (const name of [
          "Chords · rhythmic duck",
          "Sub · short kick duck",
          "Hook · center",
          "Growl rack · kick sidechain",
        ])
          assert(rms(name) < -80, `${name} carried through the final release`);
        if (excerpt.start === form.outro + 1) {
          assert(backing > -50 + MIX_BUS_DB, "Missing inner voices in the outro");
          assert(rms("Drums · glue") < -80, "Drums crossed into the outro");
        }
      }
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
