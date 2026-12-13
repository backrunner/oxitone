import assert from "node:assert/strict";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { AudioTap } from "@oxitone/protocol";
import createProject, { dubstep } from "../song.js";
import { outputRoot } from "../paths.js";
import { checkSubContinuity } from "./sub-continuity.js";

const project = createProject();
const snapshot = project.snapshot();
const path = join(outputRoot, "mix-audit");
await mkdir(path, { recursive: true });
const sub = snapshot.channels.find((c) => c.name === "Foundation · pure mono sub");
assert(sub, "Missing sine sub");
const pressure = snapshot.channels.find((c) => c.name === "Pressure · mono sub");
assert(pressure, "Missing Drop II sub");
const taps: { tap: AudioTap; name: string }[] = [
  { tap: { stage: "master" }, name: "Master" },
  ...snapshot.mixerChannels
    .filter((b) => b.id !== project.master.id)
    .map((b) => ({ tap: { stage: "bus" as const, busId: b.id }, name: b.name ?? b.id })),
  ...snapshot.channels
    .filter((c) => c.id !== sub.id && c.id !== pressure.id)
    .map((c) => ({ tap: { stage: "postFader" as const, channelId: c.id }, name: c.name ?? c.id })),
  { tap: { stage: "postFader", channelId: pressure.id }, name: pressure.name ?? pressure.id },
  { tap: { stage: "postFader", channelId: sub.id }, name: sub.name ?? sub.id },
];

// Limit the WAV export to the short last batch. Meter every channel and bus
// in the full mix, including sidechains, returns and automation.
const meters = [];
let continuity, pressureContinuity;
for (let i = 0; i < taps.length; i += 32) {
  const batch = taps.slice(i, i + 32);
  const result = await project.inspectAudio({
    path,
    taps: batch.map(({ tap }) => tap),
    end: { bar: dubstep.bars + 1 },
    includeAudio: i + batch.length === taps.length,
  });
  assert.equal(result.signals.length, batch.length);
  for (const signal of result.signals) {
    const { name, tap } = batch[signal.signalIndex]!;
    assert.deepEqual(signal.tap, tap);
    const { truePeakDbfs, rmsDbfs, pcmSha256 } = signal;
    const ceiling = tap.stage === "master" ? -1 : tap.stage === "bus" ? -4.5 : -6;
    assert(!signal.digitalSilence && rmsDbfs !== null, `Silent signal: ${name}`);
    assert(truePeakDbfs !== null && truePeakDbfs <= ceiling, `${name}: ${truePeakDbfs} dBTP exceeds ${ceiling}`);
    if (tap.stage === "postFader" && (tap.channelId === sub.id || tap.channelId === pressure.id)) {
      assert(signal.audio);
      const wav = await readFile(join(result.directory, signal.audio));
      const check = checkSubContinuity(wav, (dubstep.bars * 4 * 60 * 48000) / dubstep.bpm);
      if (tap.channelId === sub.id) continuity = check;
      else pressureContinuity = check;
    }
    meters.push({ name, stage: tap.stage, truePeakDbfs, rmsDbfs, pcmSha256 });
  }
  console.log(`Checked ${meters.length}/${taps.length} signals`);
}
assert(continuity && pressureContinuity);
await writeFile(join(path, "report.json"), `${JSON.stringify({ continuity, pressureContinuity, meters }, null, 2)}\n`);
console.log("Sub continuity", { continuity, pressureContinuity });
