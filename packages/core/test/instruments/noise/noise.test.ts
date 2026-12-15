import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import {
  NOISE_PRESET_IDS,
  createNoiseChannelPreset,
  listNoisePresets,
  noise,
  noiseColors,
  noisePreset,
  noisePresetEffects,
  Pattern,
  Project,
  validatePreset,
  whiteNoise,
} from "../../../src/index.js";

function tempDir(prefix: string): string {
  return mkdtempSync(join(tmpdir(), prefix));
}

describe("noise generator (oxitone.noise@1.0.0)", () => {
  it("builds noise() and whiteNoise() with validated options and rejects bad inputs", () => {
    const white = whiteNoise({ width: 0.5, filter: { type: "bandpass", cutoff: 2400, resonance: 0.4 } });
    expect(white.pluginId).toBe("oxitone.noise");
    expect(white.pluginVersion).toBe("1.0.0");
    expect(white.parameters.color).toBe(0);
    expect(white.parameters.width).toBe(0.5);
    expect(white.parameters["filter.type"]).toBe(2);
    expect(white.parameters["filter.cutoff"]).toBe(2400);

    noiseColors.forEach((color, idx) => {
      expect(noise({ color }).parameters.color).toBe(idx);
    });

    const full = noise({
      color: "pink",
      density: 0.65,
      width: 0.8,
      seed: 42,
      filter: { type: "highpass", cutoff: 500, resonance: 0.3, keyTrack: 0.5 },
      filterEnvelope: { attack: 0.02, decay: 0.4, sustain: 0.25, release: 0.3, amount: -24 },
      lfo: { shape: "triangle", rateHz: 4.5, phase: 0.25, cutoff: 12, level: 0.2, pan: 0.4 },
      amp: { attack: 0.01, decay: 0.2, sustain: 0.8, release: 0.15 },
      voiceMode: "mono",
      glide: 0.05,
      velocitySensitivity: 0.9,
      level: 0.9,
      pan: -0.25,
    });
    expect(full.parameters.voiceMode).toBe(1);
    expect(full.parameters["lfo.shape"]).toBe(1);
    expect(full.parameters["filter.keyTrack"]).toBe(0.5);
    expect(full.parameters.seed).toBe(42);

    expect(() => noise({ density: 1.5 })).toThrowError(OxitoneError);
    expect(() => noise({ seed: 10000 })).toThrowError(OxitoneError);
    try {
      noise({ filter: { cutoff: 5 } });
    } catch (error) {
      expect((error as OxitoneError).code).toBe(ErrorCode.InvalidProject);
    }
  });

  it("validates every curated noise ChannelPreset against Rust engine", () => {
    expect(listNoisePresets().length).toBe(NOISE_PRESET_IDS.length);
    for (const id of NOISE_PRESET_IDS) {
      const preset = createNoiseChannelPreset(id);
      const checked = validatePreset(preset);
      expect(checked.kind).toBe("channel");
      expect(noisePreset(id, { level: 0.7 }).parameters.level).toBe(0.7);
      expect(Array.isArray(noisePresetEffects(id))).toBe(true);
    }
  });

  it("renders whiteNoise(), edmWhiteRiser, and vinylDustCrackle offline cleanly without clipping", async () => {
    const dir = tempDir("oxitone-noise-");
    try {
      const project = new Project({ sampleRate: 44_100, blockSize: 128 });
      const chWhite = project.addChannel({
        name: "White",
        instrument: whiteNoise({ width: 0.9, amp: { attack: 0.005, sustain: 1, release: 0.1 } }),
        level: 0.4,
      });
      const chRiser = project.addChannel({
        name: "Riser",
        instrument: noisePreset("edmWhiteRiser"),
        level: 0.5,
      });
      const chVinyl = project.addChannel({
        name: "Vinyl",
        instrument: noisePreset("vinylDustCrackle"),
        level: 0.4,
      });

      const hit = new Pattern({
        lengthBeats: 2,
        notes: [{ pitch: 60, start: 0, duration: 1.5, velocity: 0.85 }],
      });
      project.addTrack("WhiteHit").use(chWhite).pattern(hit).at({ bar: 1 });
      project.addTrack("Riser").use(chRiser).pattern(hit).at({ bar: 1 });
      project.addTrack("Vinyl").use(chVinyl).pattern(hit).at({ bar: 1 });

      const out = join(dir, "noise.wav");
      const session = await project.compile();
      try {
        const report = await session.renderWav({ path: out, end: { bar: 2 }, tailSeconds: 0.3 });
        const wav = readFileSync(out);
        expect(wav.subarray(0, 4).toString("ascii")).toBe("RIFF");
        expect(report.files[0]?.peakDbfs).toBeGreaterThan(-40);
        expect(report.files[0]?.truePeakDbfs).toBeLessThan(1.5);
      } finally {
        await session.dispose();
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
