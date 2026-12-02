import type { AdditiveOptions } from "@oxitone/protocol";
import type { AdditivePresetId } from "./additive-preset-fx.js";
import type { SynthPresetSummary } from "./wavetable-preset-types.js";

export interface AdditivePresetEntry {
  readonly summary: SynthPresetSummary<AdditivePresetId>;
  readonly options: AdditiveOptions;
  readonly level?: number;
}

export const ADDITIVE_PRESETS: Record<AdditivePresetId, AdditivePresetEntry> = {
  jazzDrawbarOrgan: {
    summary: {
      id: "jazzDrawbarOrgan",
      name: "Jazz Drawbar Organ",
      category: "organ",
      description: "Soulful harmonic organ with prominent odd drawbars, light comb, and fast key click.",
    },
    options: {
      partials: 16,
      rolloff: 0.72,
      evenOdd: -0.35,
      fundamental: 1.3,
      comb: 0.32,
      formant: { center: 1100, width: 0.65, depth: 0.35 },
      harmonicDecay: 0.05,
      spread: 0.2,
      amp: { attack: 0.002, decay: 0.05, sustain: 0.95, release: 0.06 },
    },
  },
  cathedralPipeOrgan: {
    summary: {
      id: "cathedralPipeOrgan",
      name: "Cathedral Pipe Organ",
      category: "organ",
      description: "Full 48-partial harmonic plenum with rich stereo pipe spread and deep fundamental.",
    },
    options: {
      partials: 48,
      rolloff: 0.85,
      evenOdd: 0.05,
      fundamental: 1.4,
      comb: 0.15,
      shimmer: 0.12,
      spread: 0.55,
      harmonicDecay: 0.0,
      amp: { attack: 0.045, decay: 0.1, sustain: 0.98, release: 0.35 },
    },
  },
  angelicChoirPad: {
    summary: {
      id: "angelicChoirPad",
      name: "Angelic Choir Pad",
      category: "pad",
      description: "LFO-swept vocal formant peaks sculpting 36 smooth harmonics into an airy choir pad.",
    },
    options: {
      partials: 36,
      rolloff: 1.05,
      fundamental: 1.1,
      formant: { center: 950, width: 0.42, depth: 0.85 },
      shimmer: 0.35,
      spread: 0.8,
      lfo: { shape: "sine", rateHz: 0.35, formant: 14, evenOdd: 0.25 },
      amp: { attack: 0.45, decay: 0.6, sustain: 0.88, release: 1.1 },
    },
  },
  tubularChurchBell: {
    summary: {
      id: "tubularChurchBell",
      name: "Tubular Church Bell",
      category: "mallet",
      description: "Inharmonic stretched overtones with brisk upper-partial damping and long metallic tail.",
    },
    options: {
      partials: 32,
      rolloff: 0.62,
      stretch: 0.38,
      fundamental: 0.9,
      phaseSpread: 0.7,
      harmonicDecay: 0.72,
      shimmer: 0.22,
      spread: 0.6,
      amp: { attack: 0.002, decay: 2.2, sustain: 0.0, release: 1.6 },
    },
  },
  crystalGlassHarmonica: {
    summary: {
      id: "crystalGlassHarmonica",
      name: "Crystal Glass Harmonica",
      category: "mallet",
      description: "Pure odd-biased crystalline singing bowls with delicate upper partial shimmer.",
    },
    options: {
      partials: 24,
      rolloff: 1.15,
      evenOdd: -0.65,
      stretch: 0.18,
      formant: { center: 2400, width: 0.35, depth: 0.55 },
      shimmer: 0.3,
      harmonicDecay: 0.35,
      spread: 0.7,
      amp: { attack: 0.14, decay: 1.4, sustain: 0.25, release: 1.2 },
    },
  },
  woodenHollowMarimba: {
    summary: {
      id: "woodenHollowMarimba",
      name: "Wooden Hollow Marimba",
      category: "mallet",
      description: "Fast high-partial decay isolating a woody fundamental bar knock.",
    },
    options: {
      partials: 20,
      rolloff: 1.25,
      evenOdd: -0.8,
      stretch: 0.45,
      fundamental: 1.75,
      harmonicDecay: 1.0,
      spread: 0.25,
      amp: { attack: 0.001, decay: 0.55, sustain: 0.0, release: 0.35 },
    },
  },
  tineElectricPiano: {
    summary: {
      id: "tineElectricPiano",
      name: "Tine Electric Piano",
      category: "keys",
      description: "Sparkling additive tine attack blooming via ModEnvelope into warm bell sustain.",
    },
    options: {
      partials: 28,
      rolloff: 1.15,
      evenOdd: 0.2,
      stretch: 0.08,
      fundamental: 1.45,
      harmonicDecay: 0.58,
      modEnvelope: { attack: 0.001, decay: 0.22, sustain: 0.0, release: 0.15, rolloff: 0.75, formant: 18 },
      formant: { center: 850, width: 0.5, depth: 0.35 },
      spread: 0.45,
      amp: { attack: 0.002, decay: 1.2, sustain: 0.22, release: 0.45 },
    },
  },
  spectralReedLead: {
    summary: {
      id: "spectralReedLead",
      name: "Spectral Reed Lead",
      category: "lead",
      description: "Expressive legato odd-harmonic reed lead with spectral formant bite.",
    },
    options: {
      partials: 40,
      rolloff: 0.7,
      evenOdd: -0.65,
      formant: { center: 1650, width: 0.45, depth: 0.65 },
      modEnvelope: { attack: 0.015, decay: 0.25, sustain: 0.4, release: 0.15, formant: 16 },
      lfo: { shape: "sine", rateHz: 5.2, pitch: 0.12 },
      voiceMode: "legato",
      glide: 0.06,
      spread: 0.3,
      amp: { attack: 0.012, decay: 0.2, sustain: 0.9, release: 0.2 },
    },
  },
  shimmerHarmonicPad: {
    summary: {
      id: "shimmerHarmonicPad",
      name: "Shimmer Harmonic Pad",
      category: "pad",
      description: "64-partial spectral cloud with combed overtones and detuned partial chorus.",
    },
    options: {
      partials: 64,
      rolloff: 0.92,
      comb: 0.55,
      shimmer: 0.45,
      formant: { center: 1400, width: 0.7, depth: 0.45 },
      lfo: { shape: "triangle", rateHz: 0.28, formant: 18, evenOdd: 0.4 },
      spread: 0.9,
      amp: { attack: 0.5, decay: 0.9, sustain: 0.85, release: 1.3 },
    },
  },
  pluckedHarpsichord: {
    summary: {
      id: "pluckedHarpsichord",
      name: "Plucked Harpsichord",
      category: "pluck",
      description: "Bright 48-partial plucked metal string with spectral comb notch.",
    },
    options: {
      partials: 48,
      rolloff: 0.58,
      comb: 0.48,
      harmonicDecay: 0.65,
      formant: { center: 2200, width: 0.6, depth: 0.4 },
      spread: 0.35,
      amp: { attack: 0.001, decay: 0.85, sustain: 0.08, release: 0.22 },
    },
  },
  harmonicSubBass: {
    summary: {
      id: "harmonicSubBass",
      name: "Harmonic Sub Bass",
      category: "bass",
      description: "Weighty mono bass combining pure fundamental and soft lower harmonics.",
    },
    options: {
      partials: 8,
      rolloff: 1.35,
      fundamental: 1.8,
      evenOdd: -0.3,
      harmonicDecay: 0.45,
      spread: 0.0,
      voiceMode: "mono",
      glide: 0.04,
      amp: { attack: 0.003, decay: 0.3, sustain: 0.85, release: 0.15 },
    },
  },
  metallicGongDrone: {
    summary: {
      id: "metallicGongDrone",
      name: "Metallic Gong Drone",
      category: "pad",
      description: "Dense compressed partial cluster creating bronze resonances.",
    },
    options: {
      partials: 56,
      rolloff: 0.5,
      stretch: -0.26,
      comb: 0.65,
      shimmer: 0.6,
      phaseSpread: 1.0,
      harmonicDecay: 0.38,
      spread: 0.95,
      amp: { attack: 0.12, decay: 3.0, sustain: 0.3, release: 2.2 },
    },
  },
};
