import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, expect, it } from "vitest";
import {
  compile,
  createEngine,
  dispose,
  enqueueTransport,
  inspectSample,
  renderAudio,
  setParameter,
} from "../../src/index.js";
import { snapshot } from "./tone.js";

const dir = mkdtempSync(join(tmpdir(), "oxitone-rate-"));
afterAll(() => rmSync(dir, { recursive: true, force: true }));

function render(engineRate: number, frame: number, immediate = false) {
  const engine = createEngine({ sampleRate: engineRate, audioBackend: "simulated" });
  const song = snapshot();
  try {
    compile(engine, song);
    if (immediate) enqueueTransport(engine, { command: "seek", frame: String(frame) });
    setParameter(engine, "chn_plugin", "level", 0, immediate ? undefined : BigInt(frame));
    const path = join(dir, "event.wav");
    renderAudio(engine, song, { path, sampleRate: 96_000, end: { frames: "8193" } });
    return readFileSync(path);
  } finally {
    dispose(engine);
  }
}

it("replays a scheduled event at the same elapsed time across engine and export rates", () => {
  const reference = render(96_000, 2000);
  expect(reference.equals(render(96_000, 1000))).toBe(false);
  expect(reference.equals(render(48_000, 1000))).toBe(true);
  expect(render(96_000, 2001).equals(render(44_100, 919))).toBe(true);
});

it("captures the engine cursor for an immediate event before offline replay", () => {
  expect(render(48_000, 1000, true).equals(render(96_000, 2000))).toBe(true);
});

it("honors the single requested target in every exported track", () => {
  const engine = createEngine({ audioBackend: "simulated" });
  try {
    const { files } = renderAudio(engine, snapshot(), {
      path: join(dir, "tracks"),
      stems: "tracks",
      formats: [{ format: "wav", bitDepth: 16, dither: "none" }],
      sampleRate: 96_000,
      end: { frames: "2051" },
    });
    expect(files).toHaveLength(2);
    for (const { path } of files) {
      expect(inspectSample(path)).toMatchObject({ sourceBitDepth: 16, sampleRate: 96_000, frames: "2051" });
    }
  } finally {
    dispose(engine);
  }
});

it("waits for a complete 400 ms loudness window at the output rate", () => {
  const engine = createEngine({ audioBackend: "simulated" });
  try {
    for (const sampleRate of [11_025, 47_999, 48_000]) {
      const boundary = Math.round((4 * sampleRate) / 10);
      const levels = (frames: number) =>
        renderAudio(engine, snapshot(), {
          path: join(dir, `window-${sampleRate}-${frames}.wav`),
          sampleRate,
          end: { frames: String(frames) },
          tailSeconds: 0,
        }).files[0]!;
      const short = levels(boundary - 1);
      expect(short.peakDbfs).toBeGreaterThan(-70);
      expect(short.integratedLufs).toBe(-144);
      expect(levels(boundary).integratedLufs).toBeGreaterThan(-70);
    }
  } finally {
    dispose(engine);
  }
});
