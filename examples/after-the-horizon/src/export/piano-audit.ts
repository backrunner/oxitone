import assert from "node:assert/strict";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { Pattern, Project } from "@oxitone/core";
import { beatToWire } from "@oxitone/protocol";
import { songPianos } from "../instruments/piano.js";
import { pianoChannels } from "../mix/acoustic-channels.js";
import { channelStage, inputTrim } from "../mix/gain-staging.js";
import { preview } from "../plugin.js";
import { outputRoot } from "../paths.js";

// At 120 BPM a note lasts 800 ms, with 450 ms for the damper before the next key.
const stride = 2.5;
const framesPerBeat = 24000;
const strikes = [0.3, 0.47, 0.69, 0.85, 0.95].flatMap((velocity) =>
  Array.from({ length: 17 }, (_, i) => ({
    pitch: Math.min(83, Math.max(37, 36 + 3 * i)),
    velocity,
  })),
);

/** Play the actual edited recordings and measure the two microphones together before bus EQ. */
async function checkPiano(path: string) {
  const project = preview(new Project());
  project.setTempo(120);
  const bus = project.addMixerChannel({ name: "Piano calibration", inserts: [inputTrim("piano")] });
  const track = project.addTrack("Piano");
  for (const channel of pianoChannels(project, bus, "Grand Piano", songPianos(project).grand)) {
    channel.level *= channelStage(channel);
    track.use(channel);
  }
  const lengthBeats = strikes.length * stride;
  track
    .add(
      new Pattern({
        lengthBeats,
        notes: strikes.map((strike, i) => ({ ...strike, start: i * stride, duration: 1.6 })),
      }),
    )
    .at({ bar: 1 });
  const report = await project.inspectAudio({
    path,
    end: { beat: beatToWire(lengthBeats) },
    taps: [{ stage: "bus", busId: bus.id }],
    includeAudio: true,
  });
  const audio = report.signals[0]!.audio;
  assert(audio);
  const wav = await readFile(join(report.directory, audio));
  // Canonical inspection WAV, interleaved stereo float32.
  assert.equal(wav.readUInt16LE(20), 3);
  assert.equal(wav.readUInt16LE(22), 2);
  assert.equal(wav.readUInt32LE(24), 48000);
  assert.equal(wav.readUInt16LE(34), 32);
  assert.equal(wav.toString("ascii", 36, 40), "data");
  const readings = strikes.map(({ pitch, velocity }, i) => {
    let stereo = 0,
      mono = 0;
    // The hammer precedes this window. Measure only the string from 60 to 700 ms.
    const start = i * stride * framesPerBeat + 2880;
    const frames = 30720;
    for (let frame = start; frame < start + frames; frame++) {
      const left = wav.readFloatLE(44 + frame * 8);
      const right = wav.readFloatLE(48 + frame * 8);
      stereo += (left * left + right * right) / 2;
      mono += ((left + right) / 2) ** 2;
    }
    const target = -26.8 - 0.168 * (pitch - 60) + 24 * Math.log10(velocity / 0.88);
    const errorDb = 10 * Math.log10(stereo / frames) - target;
    const monoLossDb = 10 * Math.log10(stereo / mono);
    const key = `Piano key ${pitch} at velocity ${velocity}`;
    assert(Math.abs(errorDb) < 0.1, `${key} differs by ${errorDb} dB from target`);
    assert(monoLossDb < 1, `${key} loses ${monoLossDb} dB in mono`);
    return { pitch, velocity, errorDb, monoLossDb };
  });
  return {
    count: readings.length,
    maxErrorDb: Math.max(...readings.map((r) => Math.abs(r.errorDb))),
    maxMonoLossDb: Math.max(...readings.map((r) => r.monoLossDb)),
    readings,
  };
}

const directory = join(outputRoot, "piano-audit");
await mkdir(directory, { recursive: true });
const result = await checkPiano(directory);
await writeFile(join(directory, "report.json"), `${JSON.stringify(result, null, 2)}\n`);
console.log(
  `Piano: ${result.count} strikes, max error ${result.maxErrorDb.toFixed(3)} dB, max mono loss ${result.maxMonoLossDb.toFixed(2)} dB`,
);
