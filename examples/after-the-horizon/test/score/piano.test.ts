import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";
import { Pattern, Project, grandPiano, softPiano } from "@oxitone/core";
import { createEngine, dispose, renderWav } from "oxitone";
import { beatToWire } from "@oxitone/protocol";
import { fixturePiano } from "../helpers/piano-fixture.js";

// Measure the period between positive-going crossings of the fixture's single sine.
function fundamental(wav: Buffer, seconds: number): number {
  const data = wav.indexOf("data", 12) + 8;
  expect(data).toBeGreaterThan(12);
  const start = Math.round(seconds * 48000);
  let first = 0,
    last = 0,
    crossings = 0;
  let previous = wav.readFloatLE(data + (start - 1) * 8);
  for (let i = start; i < start + 9600; i++) {
    const value = wav.readFloatLE(data + i * 8);
    if (previous <= 0 && value > 0) {
      if (crossings === 0) first = i;
      last = i;
      crossings++;
    }
    previous = value;
  }
  expect(crossings).toBeGreaterThan(2);
  return ((crossings - 1) * 48000) / (last - first);
}

it("renders root, semitone and octave pitches across soft and grand velocity layers", () => {
  const dir = mkdtempSync(join(tmpdir(), "oxitone-piano-")),
    engine = createEngine();
  try {
    const levels = [softPiano, grandPiano].map((instrument, index) => {
      const p = new Project(),
        bank = fixturePiano(dir)(p);
      p.setTempo(120);
      const pitches = [60, 61, 72];
      p.addTrack("Piano")
        .use(p.addChannel({ instrument: instrument(bank) }))
        .add(
          new Pattern({
            lengthBeats: 8,
            notes: pitches.map((pitch, i) => ({ pitch, start: i * 3, duration: 1, velocity: i === 1 ? 0.4 : 1 })),
          }),
        )
        .at({ bar: 1 });
      const file = renderWav(engine, p.snapshot(), {
        path: join(dir, `${index}.wav`),
        end: { beat: beatToWire(8) },
        bitDepth: "float32",
        dither: "none",
        tailSeconds: 0,
      }).files[0]!;
      const wav = readFileSync(file.path);
      pitches.forEach((pitch, i) => {
        const expected = 440 * 2 ** ((pitch - 69) / 12);
        expect(Math.abs(fundamental(wav, i * 1.5 + 0.08) - expected)).toBeLessThan(1);
      });
      return file.peakDbfs;
    });
    expect(levels.every(Number.isFinite)).toBe(true);
    expect(levels[1]! - levels[0]!).toBeGreaterThan(10);
  } finally {
    dispose(engine);
    rmSync(dir, { recursive: true, force: true });
  }
});
