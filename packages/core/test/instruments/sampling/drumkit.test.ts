import { expect, it } from "vitest";
import { ErrorCode, type DrumkitOptions } from "@oxitone/protocol";
import { Project, drumkit, type DrumPadRegion } from "../../../src/index.js";

function fixture() {
  const project = new Project();
  const kick = project.addSample({
    assetUri: "kick.wav",
    sha256: "11".repeat(32),
    sampleRate: 48000,
    channels: 1,
    format: "wav",
    frames: 24000,
  });
  const hat = project.addSample({
    assetUri: "hat.wav",
    sha256: "22".repeat(32),
    sampleRate: 48000,
    channels: 1,
    format: "wav",
    frames: 24000,
  });
  const kickPad: DrumPadRegion = { sample: kick, rootKey: 36, role: "kick", gain: 1.1 };
  const closedHatPad: DrumPadRegion = {
    sample: hat,
    rootKey: 42,
    role: "hat",
    pan: 0.25,
    chokeGroup: 1,
  };
  const pedalHatPad: DrumPadRegion = {
    sample: hat,
    rootKey: 44,
    role: "hat",
    pan: 0.25,
    tuneSemitones: -2,
    chokeGroup: 1,
  };
  return { project, kick, hat, kickPad, closedHatPad, pedalHatPad };
}

it("builds deduplicated drumkit state and flattens role parameters without mutating inputs", () => {
  const { project, kick, hat, kickPad, closedHatPad, pedalHatPad } = fixture();
  const before = project.snapshot();
  const keyRange: [number, number] = [36, 36];
  const ref = drumkit([{ ...kickPad, keyRange }, closedHatPad, pedalHatPad], {
    playMode: "gate",
    transpose: -2,
    decay: 0.65,
    attack: 0.002,
    tone: 0.35,
    velocitySensitivity: 0.7,
    level: 0.95,
    pan: -0.1,
    kick: { level: 1.2, tune: -1.5, decay: 0.8 },
    snare: { level: 0.9, tune: 2, decay: 0.7 },
    hat: { level: 0.85, tune: 1, decay: 0.5 },
    tom: { level: 1.1, tune: -3 },
    cymbal: { level: 0.8, decay: 0.9 },
    perc: { level: 0.75 },
  });

  expect(ref.pluginId).toBe("oxitone.drumkit");
  expect(ref.pluginVersion).toBe("1.0.0");
  expect(ref.resources).toEqual({ pad_0: kick.id, pad_1: hat.id });
  expect(ref.parameters).toEqual({
    playMode: 1,
    transpose: -2,
    decay: 0.65,
    attack: 0.002,
    tone: 0.35,
    velocitySensitivity: 0.7,
    level: 0.95,
    pan: -0.1,
    "kick.level": 1.2,
    "kick.tune": -1.5,
    "kick.decay": 0.8,
    "snare.level": 0.9,
    "snare.tune": 2,
    "snare.decay": 0.7,
    "hat.level": 0.85,
    "hat.tune": 1,
    "hat.decay": 0.5,
    "tom.level": 1.1,
    "tom.tune": -3,
    "cymbal.level": 0.8,
    "cymbal.decay": 0.9,
    "perc.level": 0.75,
  });

  expect(project.snapshot()).toEqual(before);
  keyRange[0] = 35;
  expect(ref.state).toHaveProperty("regions.0.keyRange", [36, 36]);
  expect(ref.state).toHaveProperty("regions.1.chokeGroup", 1);
  expect(ref.state).toHaveProperty("regions.2.resource", "pad_1");

  project.addChannel({ instrument: ref });
  expect(Project.fromSnapshot(project.snapshot()).snapshot()).toEqual(project.snapshot());
});

it("rejects empty, inverted, overlapping, or out-of-range drumkit configurations", () => {
  const { kickPad, closedHatPad } = fixture();
  const bad = expect.objectContaining({ code: ErrorCode.InvalidProject });
  for (const regions of [
    [],
    [kickPad, kickPad],
    [{ ...kickPad, keyRange: [38, 36] }],
    [{ ...kickPad, keyRange: [0, 128] }],
    [{ ...kickPad, velocityRange: [0, 64] }],
    [{ ...kickPad, velocityRange: [65, 64] }],
    [{ ...kickPad, chokeGroup: 17 }],
    [{ ...kickPad, pan: 1.5 }],
    [{ ...kickPad, tuneSemitones: 25 }],
    [{ ...kickPad, gain: Number.NaN }],
    [{ ...closedHatPad, role: "brass" as never }],
  ]) {
    expect(() => drumkit(regions as DrumPadRegion[])).toThrowError(bad);
  }
  for (const options of [
    { transpose: 25 },
    { decay: 0.01 },
    { attack: 0.1 },
    { tone: 2 },
    { kick: { tune: -15 } },
    { cymbal: { decay: 2 } },
    { unknown: 1 },
  ]) {
    expect(() => drumkit([kickPad], options as DrumkitOptions)).toThrowError(bad);
  }
});
