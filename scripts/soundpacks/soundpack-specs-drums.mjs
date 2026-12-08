import { buildLofiAcousticKitRaw, buildStudioJazzKitRaw, buildVintageRockKitRaw } from "./soundpack-drum-sources.mjs";
import { buildModernRockKitRaw } from "./soundpack-drum-rock.mjs";
import {
  buildAnalog808KitRaw,
  buildBrushIndieKitRaw,
  buildModernEdmKitRaw,
  buildSynthElectroKitRaw,
  buildWorldPercussionKitRaw,
} from "./soundpack-drum-electronic.mjs";

export const DRUM_COMMITS = {
  virtuosityDrums: "9f04cf9a734527edfbb0a4eee1f674e45bbf71bc",
  bigRustyDrums: "f07ce00df34a46b6b08375be56fe116cf15782bc",
  swirlyDrums: "c40dafe0011cb2e54c0c220ff0fa308a11fc60f5",
  tr808Fischer: "85fbecf1bec32553395625ea659e2a56dfd7c0e1",
  synthPercussion: "39bbabce8e0e10aa259d5d94fca329f668733185",
  worldPercussion: "e54eb2912a0d6d4444ab205d52f778e27da0fc96",
  uzuDrumkit: "2f3e05c70ab4d73ad053a1467adec89bd27377a0",
  nakedDrums: "407732a548606ac715ad8f3fbac63d9f4df77c0d",
};

export function buildDrumKitSpecs(p) {
  const base = (defaults) => ({
    groupFile: "drum-kits.ts",
    category: "drums",
    engine: "drumkit",
    drumDefaults: defaults,
  });
  return [
    p(
      "studio-jazz-kit",
      "Studio & Jazz Acoustic Kit",
      "sfzinstruments/virtuosity_drums",
      DRUM_COMMITS.virtuosityDrums,
      null,
      [35, 59],
      {},
      "Virtuosity Drums (close kick & stereo overhead multi-velocity set) by Versilian Studios and Karoryfer Samples (CC0 1.0).",
      {
        ...base({ playMode: "oneshot", velocitySensitivity: 0.85, attack: 0.0005, decay: 1 }),
        custom: buildStudioJazzKitRaw,
      },
    ),
    p(
      "lofi-acoustic-kit",
      "Lo-Fi Acoustic Drum Kit",
      "sfzinstruments/virtuosity_drums",
      DRUM_COMMITS.virtuosityDrums,
      null,
      [35, 59],
      {},
      "Virtuosity Drums Lo-Fi mic perspective by Versilian Studios and Karoryfer Samples (CC0 1.0).",
      {
        ...base({ playMode: "oneshot", velocitySensitivity: 0.78, attack: 0.0005, decay: 0.85, tone: -0.18 }),
        custom: buildLofiAcousticKitRaw,
      },
    ),
    p(
      "vintage-rock-kit",
      "80s Vintage Rock Drum Kit",
      "sfzinstruments/karoryfer.big-rusty-drums",
      DRUM_COMMITS.bigRustyDrums,
      null,
      [35, 57],
      {},
      "Big Rusty Drums (1980s oversized acoustic rock kit) by Karoryfer Samples (CC0 1.0).",
      {
        ...base({ playMode: "oneshot", velocitySensitivity: 0.82, attack: 0.0005, decay: 1 }),
        custom: buildVintageRockKitRaw,
      },
    ),
    p(
      "brush-indie-kit",
      "Brushed Indie Drum Kit",
      "sfzinstruments/karoryfer.swirly-drums",
      DRUM_COMMITS.swirlyDrums,
      null,
      [35, 56],
      {},
      "Swirly Drums (brushed acoustic drums & cajon kick) by Karoryfer Samples (CC0 1.0).",
      {
        ...base({ playMode: "oneshot", velocitySensitivity: 0.85, attack: 0.001, decay: 1 }),
        custom: buildBrushIndieKitRaw,
      },
    ),
    p(
      "analog-808-kit",
      "TR-808 Analog Drum Machine",
      "tidalcycles/sounds-tr808-fischer",
      DRUM_COMMITS.tr808Fischer,
      null,
      [35, 75],
      {},
      "Roland TR-808 Rhythm Composer hardware recordings by Michael Fischer / Technopolis (CC0 1.0).",
      {
        ...base({ playMode: "oneshot", velocitySensitivity: 0.65, attack: 0, decay: 1 }),
        custom: buildAnalog808KitRaw,
      },
    ),
    p(
      "synth-electro-kit",
      "Synth Electronic Drum Kit",
      "freepats/synthesizer-percussion",
      DRUM_COMMITS.synthPercussion,
      null,
      [35, 82],
      {},
      "FreePats Synthesizer Percussion bank (CC0 1.0).",
      {
        ...base({ playMode: "oneshot", velocitySensitivity: 0.7, attack: 0, decay: 1 }),
        custom: buildSynthElectroKitRaw,
      },
    ),
    p(
      "world-percussion-kit",
      "World & Latin Percussion Kit",
      "freepats/world-percussion",
      DRUM_COMMITS.worldPercussion,
      null,
      [36, 75],
      {},
      "FreePats World Percussion bank (cajon, darbuka, bongos, congas, shakers, claves) (CC0 1.0).",
      {
        ...base({ playMode: "oneshot", velocitySensitivity: 0.78, attack: 0.0005, decay: 1 }),
        custom: buildWorldPercussionKitRaw,
      },
    ),
    p(
      "modern-edm-kit",
      "Modern EDM Drum Kit",
      "tidalcycles/uzu-drumkit",
      DRUM_COMMITS.uzuDrumkit,
      null,
      [33, 79],
      {},
      "uzu-drumkit (public domain, Unlicense): synthesized drums through an LA-76 style compressor by Switch Angel, analog-processed drums by Mot4i, modular percussion by Ludens and Switch Angel.",
      {
        ...base({ playMode: "oneshot", velocitySensitivity: 0.6, attack: 0, decay: 1 }),
        license: "Unlicense",
        custom: buildModernEdmKitRaw,
      },
    ),
    p(
      "modern-rock-kit",
      "Modern Rock Acoustic Kit",
      "sfzinstruments/WilkinsonAudio.NakedDrums",
      DRUM_COMMITS.nakedDrums,
      null,
      [35, 57],
      {},
      "Wilkinson Audio Naked Drums (unprocessed close-mic kick/snare & stereo overhead toms/cymbals, CC BY 4.0).",
      {
        ...base({ playMode: "oneshot", velocitySensitivity: 0.84, attack: 0.0005, decay: 1 }),
        license: "CC-BY-4.0",
        custom: buildModernRockKitRaw,
      },
    ),
  ];
}
