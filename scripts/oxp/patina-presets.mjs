import { analogPresets } from "./patina-presets-analog.mjs";

// Expand presets to complete parameter maps so switching presets never inherits stale stage settings.
export function presets(specs) {
  const defaults = Object.fromEntries(specs.map((p) => [p.id, p.default]));
  const patch = (id, name, overrides) => {
    const parameters = { ...defaults, ...overrides };
    for (const [key, value] of Object.entries(parameters)) {
      const spec = specs.find((p) => p.id === key);
      if (
        !spec ||
        !Number.isFinite(value) ||
        value < spec.min ||
        value > spec.max ||
        (spec.unit === "enum" && !Number.isInteger(value))
      ) {
        throw new Error(`Invalid Patina preset ${id} parameter ${key}`);
      }
    }
    return { id, name, data: { parameters } };
  };

  const analog = analogPresets(patch);

  return [
    analog.warmTube,
    analog.dustyVinyl,
    analog.wornCassette,
    patch("sp-crunch", "12-Bit Drum Grit", {
      driveMode: 2,
      driveDb: 10.5,
      driveBias: 0.18,
      driveColor: 0.24,
      driveMix: 0.76,
      digitalMode: 0,
      bits: 11,
      rateHz: 26040,
      jitter: 0.14,
      digitalMix: 0.92,
      wow: 0.02,
      flutter: 0.02,
      timbreProfile: 0,
      timbreAmount: 0,
      lowCutHz: 34,
      highCutHz: 13200,
      timbreResonance: 0.28,
      monoLowHz: 140,
      width: 0.92,
    }),
    patch("arcade-crush", "8-Bit Arcade Crush", {
      driveMode: 2,
      driveDb: 7.5,
      driveBias: 0,
      driveColor: 0.35,
      driveMix: 0.55,
      digitalMode: 1,
      bits: 6.5,
      rateHz: 11025,
      jitter: 0.24,
      digitalMix: 1,
      wow: 0,
      flutter: 0,
      timbreProfile: 5,
      timbreAmount: 0.45,
      lowCutHz: 65,
      highCutHz: 10500,
      timbreResonance: 0.2,
      width: 0.78,
    }),
    patch("folded-glitch", "Wavefold Fuzz", {
      driveMode: 2,
      driveDb: 14,
      driveBias: -0.25,
      driveColor: 0.42,
      driveMix: 0.85,
      digitalMode: 2,
      bits: 8,
      rateHz: 16500,
      jitter: 0.38,
      digitalMix: 0.82,
      wow: 0.08,
      flutter: 0.16,
      timbreProfile: 0,
      timbreAmount: 0,
      lowCutHz: 52,
      highCutHz: 12400,
      timbreResonance: 0.35,
      outputDb: -2.5,
    }),
    analog.tubeRadio,
    patch("late-night-phone", "Late-Night Handset", {
      driveMode: 2,
      driveDb: 15,
      driveBias: 0.12,
      driveColor: 0.3,
      driveMix: 0.92,
      digitalMode: 0,
      bits: 8,
      rateHz: 8000,
      jitter: 0.06,
      digitalMix: 0.65,
      wow: 0,
      flutter: 0,
      timbreProfile: 4,
      timbreAmount: 1,
      lowCutHz: 340,
      highCutHz: 3100,
      timbreResonance: 0.36,
      width: 0,
      outputDb: -2,
    }),
    patch("boombox-speaker", "Portable Speaker", {
      driveMode: 2,
      driveDb: 9.5,
      driveBias: -0.14,
      driveColor: 0.22,
      driveMix: 0.8,
      wow: 0.09,
      flutter: 0.11,
      timbreProfile: 5,
      timbreAmount: 0.9,
      lowCutHz: 145,
      highCutHz: 9600,
      timbreResonance: 0.26,
      monoLowHz: 260,
      width: 0.45,
    }),
    analog.velvetFelt,
    analog.ironConsole,
    analog.reelMaster,
    analog.brokenDeck,
    patch("shortwave-ghost", "Shortwave Ghost", {
      driveMode: 0,
      driveDb: 12,
      driveBias: 0.35,
      driveColor: 0.28,
      driveMix: 0.88,
      digitalMode: 0,
      bits: 9,
      rateHz: 9200,
      jitter: 0.52,
      digitalMix: 0.58,
      wow: 0.48,
      flutter: 0.28,
      driftRate: 1.3,
      dropout: 0.44,
      timbreProfile: 3,
      timbreAmount: 0.86,
      lowCutHz: 190,
      highCutHz: 4600,
      timbreResonance: 0.42,
      noiseType: 3,
      noiseLevel: 0.3,
      noiseFollow: 1,
      noiseTone: 0.25,
      width: 0.25,
      outputDb: -1,
    }),
  ];
}
