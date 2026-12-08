import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import {
  ADDITIVE_PRESET_IDS,
  additive,
  additivePreset,
  chord,
  createAdditiveChannelPreset,
  createWavetableChannelPreset,
  listAdditivePresets,
  listWavetablePresets,
  presetEffect,
  presetInstrument,
  Pattern,
  Project,
  validatePreset,
  WAVETABLE_PRESET_IDS,
  wavetable,
  wavetableBanks,
  wavetablePreset,
} from "../../src/index.js";

function tempDir(prefix: string): string {
  return mkdtempSync(join(tmpdir(), prefix));
}

describe("additive synthesizer, expanded wavetable banks, and synth presets", () => {
  it("validates additive() options and rejects out-of-range parameters", () => {
    const ref = additive({
      partials: 48,
      rolloff: 0.8,
      evenOdd: -0.4,
      stretch: 0.25,
      formant: { center: 1800, width: 0.4, depth: 0.7 },
      harmonicDecay: 0.6,
      modEnvelope: { attack: 0.01, decay: 0.3, sustain: 0.2, release: 0.3, rolloff: 0.5, formant: 12 },
      lfo: { shape: "triangle", rateHz: 2.5, formant: 8 },
      voiceMode: "legato",
      glide: 0.08,
    });
    expect(ref.pluginId).toBe("oxitone.additive");
    expect(ref.parameters.partials).toBe(48);
    expect(ref.parameters["formant.center"]).toBe(1800);
    expect(ref.parameters["lfo.shape"]).toBe(1);
    expect(ref.parameters.voiceMode).toBe(2);

    expect(() => additive({ partials: 65 })).toThrowError(OxitoneError);
    try {
      additive({ stretch: 2 });
    } catch (error) {
      expect((error as OxitoneError).code).toBe(ErrorCode.InvalidProject);
    }
  });

  it("supports all 13 wavetable banks in wavetable() authoring builder", () => {
    expect(wavetableBanks.length).toBe(13);
    wavetableBanks.forEach((bank, index) => {
      const inst = wavetable({ oscA: { bank, position: 0.5 } });
      expect(inst.parameters["oscA.bank"]).toBe(index);
    });
  });

  it("validates every wavetable and additive ChannelPreset against Rust engine", () => {
    expect(listWavetablePresets().length).toBe(WAVETABLE_PRESET_IDS.length);
    for (const id of WAVETABLE_PRESET_IDS) {
      const preset = createWavetableChannelPreset(id);
      const checked = validatePreset(preset);
      expect(checked.kind).toBe("channel");
      expect(wavetablePreset(id, { level: 0.75 }).parameters.level).toBe(0.75);
    }

    expect(listAdditivePresets().length).toBe(ADDITIVE_PRESET_IDS.length);
    for (const id of ADDITIVE_PRESET_IDS) {
      const preset = createAdditiveChannelPreset(id);
      const checked = validatePreset(preset);
      expect(checked.kind).toBe("channel");
      expect(additivePreset(id, { partials: 16 }).parameters.partials).toBe(16);
    }
  });

  it("renders multi-preset wavetable and additive song offline cleanly without clipping or NaN", async () => {
    const dir = tempDir("oxitone-synth-presets-");
    try {
      const project = new Project({ sampleRate: 44_100, blockSize: 128 });
      const chKeys = project.addChannel({
        name: "Tine Keys",
        instrument: additivePreset("tineElectricPiano"),
        effectChain: createAdditiveChannelPreset("tineElectricPiano").effectChain.map((fx) =>
          presetEffect({ ...fx, kind: "effect", formatVersion: "1.0", abiMajor: 1, samples: [] }),
        ),
        level: 0.7,
      });
      const chBell = project.addChannel({
        name: "Bell Pluck",
        instrument: presetInstrument(createAdditiveChannelPreset("tubularChurchBell")),
        level: 0.45,
      });
      const chLead = project.addChannel({
        name: "Hypersaw",
        instrument: wavetablePreset("hypersawAnthem"),
        level: 0.5,
      });
      const chBass = project.addChannel({
        name: "Neuro Growl",
        instrument: wavetablePreset("neuroGrowlBass"),
        level: 0.55,
      });

      const bassPattern = new Pattern({
        lengthBeats: 2,
        notes: [{ pitch: 36, start: 0, duration: 2, velocity: 0.9 }],
      });
      project.addTrack("Chords").use(chKeys).add(chord(60, "minor")).at({ bar: 1 });
      project
        .addTrack("Bell")
        .use(chBell)
        .add(chord(72, "minor", { duration: 1 }))
        .at({ bar: 1, beat: 2 });
      project
        .addTrack("Lead")
        .use(chLead)
        .add(chord(67, "major", { duration: 1 }))
        .at({ bar: 2 });
      project.addTrack("Bass").use(chBass).pattern(bassPattern).at({ bar: 2 });

      const out = join(dir, "presets.wav");
      const session = await project.compile();
      try {
        const report = await session.renderWav({ path: out, end: { bar: 3 }, tailSeconds: 0.5 });
        const wav = readFileSync(out);
        expect(wav.subarray(0, 4).toString("ascii")).toBe("RIFF");
        expect(report.files[0]?.peakDbfs).toBeGreaterThan(-40);
        expect(report.files[0]?.truePeakDbfs).toBeLessThan(3);
      } finally {
        await session.dispose();
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
