import { finalizePads, velLayers } from "./soundpack-drum-sources.mjs";

export function buildBrushIndieKitRaw() {
  const floorTom = ["Samples/tom_floor/tom_floor_vl4_rr1.wav", "Samples/tom_floor/tom_floor_vl10_rr1.wav"];
  const xmedTom = ["Samples/tom_xmed/tom_xmed_vl4_rr1.wav", "Samples/tom_xmed/tom_xmed_vl10_rr1.wav"];
  return finalizePads([
    ...velLayers(
      35,
      [4, 9, 13].map((v) => `Samples/marching_kick/marching_kick_vl${v}_rr1_beater.wav`),
      { role: "kick" },
    ),
    ...velLayers(
      36,
      [3, 7, 11].map((v) => `Samples/cajon_kick/cajon_kick_vl${v}_rr1_front.wav`),
      { role: "kick" },
    ),
    ...velLayers(
      37,
      ["Samples/snare_edge/snare_edge_vl3_rr1_top.wav", "Samples/snare_edge/snare_edge_vl8_rr1_top.wav"],
      { role: "snare" },
    ),
    ...velLayers(
      38,
      [3, 7, 11].map((v) => `Samples/snare_main/snare_hit_vl${v}_rr1_top.wav`),
      { role: "snare" },
    ),
    ...velLayers(39, ["Samples/snare_stir/stir_dl1_rr1.wav"], { role: "snare" }),
    ...velLayers(40, ["Samples/snare_dig/snare_dig_vl5_rr1_top.wav", "Samples/snare_dig/snare_dig_vl10_rr1_top.wav"], {
      role: "snare",
    }),
    ...velLayers(41, floorTom, { role: "tom", pan: -0.32 }),
    ...velLayers(43, floorTom, { role: "tom", pan: -0.22, tuneSemitones: 2 }),
    ...velLayers(45, ["Samples/tom_mlow/tom_mlow_vl4_rr1.wav", "Samples/tom_mlow/tom_mlow_vl10_rr1.wav"], {
      role: "tom",
      pan: -0.14,
    }),
    ...velLayers(47, xmedTom, { role: "tom", pan: 0.04, tuneSemitones: -1 }),
    ...velLayers(48, xmedTom, { role: "tom", pan: 0.12 }),
    ...velLayers(50, ["Samples/tom_mhi/tom_mhi_vl4_rr1.wav", "Samples/tom_mhi/tom_mhi_vl10_rr1.wav"], {
      role: "tom",
      pan: 0.26,
    }),
    ...velLayers(
      42,
      [4, 9, 14].map((v) => `Samples/hat_tight/hh_tight_vl${v}_rr1.wav`),
      { role: "hat", pan: 0.22, chokeGroup: 1 },
    ),
    ...velLayers(44, ["Samples/hat_foot/hh_foot_vl3_rr1.wav", "Samples/hat_foot/hh_foot_vl7_rr1.wav"], {
      role: "hat",
      pan: 0.22,
      chokeGroup: 1,
    }),
    ...velLayers(
      46,
      [4, 9, 14].map((v) => `Samples/hat_open/hh_open_vl${v}_rr1.wav`),
      { role: "hat", pan: 0.22, chokeGroup: 1 },
    ),
    ...velLayers(49, ["Samples/crash/crash_vl4_rr1.wav", "Samples/crash/crash_vl10_rr1.wav"], {
      role: "cymbal",
      pan: -0.35,
    }),
    ...velLayers(51, ["Samples/ride/ride_vl4_rr1.wav", "Samples/ride/ride_vl10_rr1.wav"], {
      role: "cymbal",
      pan: 0.34,
    }),
    ...velLayers(55, ["Samples/splash/splash_vl5_rr1.wav"], { role: "cymbal", pan: -0.2 }),
    ...velLayers(56, ["Samples/cowbell/cowbell_vl5_rr1.wav"], { role: "perc", pan: 0.15 }),
  ]);
}

export function buildAnalog808KitRaw() {
  return finalizePads([
    ...velLayers(35, ["bd8/BD7575.WAV"], { role: "kick", chokeGroup: 2 }),
    ...velLayers(36, ["bd8/BD2525.WAV", "bd8/BD5050.WAV"], { role: "kick", chokeGroup: 2 }),
    ...velLayers(37, ["rs8/RS.WAV"], { role: "snare" }),
    ...velLayers(38, ["sd8/SD2525.WAV", "sd8/SD5050.WAV", "sd8/SD7575.WAV"], { role: "snare" }),
    ...velLayers(39, ["cp8/CP.WAV"], { role: "snare" }),
    ...velLayers(40, ["sd8/SD7550.WAV"], { role: "snare" }),
    ...velLayers(41, ["lt8/LT25.WAV", "lt8/LT75.WAV"], { role: "tom", pan: -0.28 }),
    ...velLayers(43, ["lt8/LT25.WAV", "lt8/LT75.WAV"], { role: "tom", pan: -0.18, tuneSemitones: 2 }),
    ...velLayers(45, ["mt8/MT25.WAV", "mt8/MT75.WAV"], { role: "tom", pan: 0.08 }),
    ...velLayers(47, ["mt8/MT25.WAV", "mt8/MT75.WAV"], { role: "tom", pan: 0.18, tuneSemitones: 2 }),
    ...velLayers(48, ["ht8/HT25.WAV", "ht8/HT75.WAV"], { role: "tom", pan: 0.28 }),
    ...velLayers(50, ["ht8/HT25.WAV", "ht8/HT75.WAV"], { role: "tom", pan: 0.35, tuneSemitones: 2 }),
    ...velLayers(42, ["ch8/CH.WAV"], { role: "hat", pan: 0.2, chokeGroup: 1 }),
    ...velLayers(44, ["ch8/CH.WAV"], { role: "hat", pan: 0.2, tuneSemitones: -2, chokeGroup: 1, volumeDb: -1.4 }),
    ...velLayers(46, ["oh8/OH25.WAV", "oh8/OH75.WAV"], { role: "hat", pan: 0.2, chokeGroup: 1 }),
    ...velLayers(49, ["cy8/CY2525.WAV", "cy8/CY7550.WAV"], { role: "cymbal", pan: -0.3 }),
    ...velLayers(51, ["cy8/CY5050.WAV"], { role: "cymbal", pan: 0.3 }),
    ...velLayers(56, ["cb8/CB.WAV"], { role: "perc", pan: 0.16 }),
    ...velLayers(62, ["hc8/HC50.WAV"], { role: "perc", pan: 0.22 }),
    ...velLayers(63, ["mc8/MC50.WAV"], { role: "perc", pan: 0.05 }),
    ...velLayers(64, ["lc8/LC50.WAV"], { role: "perc", pan: -0.2 }),
    ...velLayers(70, ["ma8/MA.WAV"], { role: "perc", pan: -0.24 }),
    ...velLayers(75, ["cl8/CL.WAV"], { role: "perc", pan: 0.24 }),
  ]);
}

export function buildSynthElectroKitRaw() {
  return finalizePads([
    ...velLayers(35, ["samples/Kick06.flac"], { role: "kick" }),
    ...velLayers(36, ["samples/Kick04.flac"], { role: "kick" }),
    ...velLayers(37, ["samples/Claves01.flac"], { role: "perc", pan: 0.18, volumeDb: -2 }),
    ...velLayers(38, ["samples/Snare09.flac"], { role: "snare" }),
    ...velLayers(39, ["samples/Clap01.flac"], { role: "snare" }),
    ...velLayers(40, ["samples/Snare14.flac"], { role: "snare" }),
    ...velLayers(41, ["samples/LowTom02-01.flac"], { role: "tom", pan: -0.3 }),
    ...velLayers(43, ["samples/LowTom02-02.flac"], { role: "tom", pan: -0.2 }),
    ...velLayers(45, ["samples/MidTom02-01.flac"], { role: "tom", pan: -0.05 }),
    ...velLayers(47, ["samples/MidTom02-02.flac"], { role: "tom", pan: 0.1 }),
    ...velLayers(48, ["samples/HighTom02-01.flac"], { role: "tom", pan: 0.22 }),
    ...velLayers(50, ["samples/HighTom02-02.flac"], { role: "tom", pan: 0.32 }),
    ...velLayers(42, ["samples/ClosedHiHat01-01.flac"], { role: "hat", pan: 0.22, chokeGroup: 1 }),
    ...velLayers(44, ["samples/ClosedHiHat02-01.flac"], { role: "hat", pan: 0.22, chokeGroup: 1 }),
    ...velLayers(46, ["samples/OpenHiHat02-01.flac"], { role: "hat", pan: 0.22, chokeGroup: 1, volumeDb: -2 }),
    ...velLayers(49, ["samples/Cymbal01-01.flac"], { role: "cymbal", pan: -0.35 }),
    ...velLayers(51, ["samples/Cymbal02.flac"], { role: "cymbal", pan: 0.35, volumeDb: -3 }),
    ...velLayers(57, ["samples/Cymbal01-02.flac"], { role: "cymbal", pan: 0.25 }),
    ...velLayers(70, ["samples/Shaker04.flac"], { role: "perc", pan: -0.25, volumeDb: -7 }),
    ...velLayers(82, ["samples/ShakerLong01.flac"], { role: "perc", pan: 0.25, volumeDb: -4 }),
  ]);
}

export function buildWorldPercussionKitRaw() {
  const flat = { flattenDir: true };
  return finalizePads([
    ...velLayers(36, ["samples/CajonFlamenco/101.flac", "samples/CajonFlamenco/104.flac"], { ...flat, role: "kick" }),
    ...velLayers(37, ["samples/Claves/01.flac"], { ...flat, role: "perc", pan: 0.2 }),
    ...velLayers(38, ["samples/CajonFlamenco/106.flac", "samples/CajonFlamenco/203.flac"], { ...flat, role: "snare" }),
    ...velLayers(39, ["samples/HandClap/01_02.flac", "samples/HandClap/01_06.flac"], { ...flat, role: "snare" }),
    ...velLayers(41, ["samples/Darbuka/doom_01_01.flac"], { ...flat, role: "tom", pan: -0.22 }),
    ...velLayers(42, ["samples/EggShaker/fast_01.flac"], { ...flat, role: "hat", pan: 0.25, chokeGroup: 1 }),
    ...velLayers(44, ["samples/EggShaker/fast_04.flac"], { ...flat, role: "hat", pan: 0.25, chokeGroup: 1 }),
    ...velLayers(45, ["samples/Darbuka/tak_02_01.flac"], { ...flat, role: "tom", pan: 0.08 }),
    ...velLayers(46, ["samples/Tambourine/05.flac"], { ...flat, role: "hat", pan: 0.25, chokeGroup: 1 }),
    ...velLayers(48, ["samples/Darbuka/pa_03_01.flac"], { ...flat, role: "tom", pan: 0.25 }),
    ...velLayers(54, ["samples/Tambourine/01_01.flac"], { ...flat, role: "cymbal", pan: -0.25 }),
    ...velLayers(56, ["samples/Castanets/01.flac"], { ...flat, role: "perc", pan: 0.18 }),
    ...velLayers(60, ["samples/Bongos/1_01.flac"], { ...flat, role: "perc", pan: 0.22 }),
    ...velLayers(61, ["samples/Bongos/2_08.flac"], { ...flat, role: "perc", pan: -0.22 }),
    ...velLayers(62, ["samples/MutedConga/High_v2_01_01.flac"], { ...flat, role: "perc", pan: 0.16, chokeGroup: 2 }),
    ...velLayers(63, ["samples/HighConga/v3_01_01.flac"], { ...flat, role: "perc", pan: 0.16, chokeGroup: 2 }),
    ...velLayers(64, ["samples/LowConga/v4_01_01.flac"], { ...flat, role: "perc", pan: -0.18 }),
    ...velLayers(69, ["samples/Maracas/01_01.flac"], { ...flat, role: "perc", pan: -0.28 }),
    ...velLayers(70, ["samples/Maracas/02_01.flac"], { ...flat, role: "perc", pan: 0.28 }),
    ...velLayers(75, ["samples/Claves/02.flac"], { ...flat, role: "perc", pan: 0.2 }),
  ]);
}

/**
 * Synthesized and analog-processed one-shots. The kicks and snares arrive at full scale, the hats
 * and cymbals 9 to 15 dB below it, so the tops are raised toward a mix-ready balance.
 * The uncredited files of the source repository and its sampled break are left out.
 */
export function buildModernEdmKitRaw() {
  const top = { volumeDb: 4 };
  return finalizePads([
    ...velLayers(33, ["bd/15_bd_switchangel.wav"], { role: "kick", chokeGroup: 2 }),
    ...velLayers(34, ["bd/17_bd_switchangel.wav"], { role: "kick", chokeGroup: 2 }),
    ...velLayers(35, ["bd/13_bd_mot4i.wav"], { role: "kick", chokeGroup: 2 }),
    ...velLayers(36, ["bd/10_bd_switchangel.wav"], { role: "kick", chokeGroup: 2 }),
    ...velLayers(37, ["rim/10_rim_switchangel.wav"], { role: "snare", pan: 0.12 }),
    ...velLayers(38, ["sd/11_sd_switchangel_3.wav", "sd/10_sd_switchangel-bounce-2.wav"], { role: "snare" }),
    ...velLayers(39, ["cp/11_cp_mot4i.wav", "cp/10_cp_switchangel.wav"], { role: "snare" }),
    ...velLayers(40, ["sd/13_sd_switchangel_2.wav"], { role: "snare" }),
    ...velLayers(41, ["lt/10_lt_mot4i.wav"], { role: "tom", pan: -0.3 }),
    ...velLayers(43, ["lt/10_lt_mot4i.wav"], { role: "tom", pan: -0.2, tuneSemitones: 3 }),
    ...velLayers(45, ["mt/10_mt_mot4i.wav"], { role: "tom", pan: -0.05 }),
    ...velLayers(47, ["mt/10_mt_mot4i.wav"], { role: "tom", pan: 0.1, tuneSemitones: 3 }),
    ...velLayers(48, ["ht/10_ht_mot4i.wav"], { role: "tom", pan: 0.22 }),
    ...velLayers(50, ["ht/10_ht_mot4i.wav"], { role: "tom", pan: 0.32, tuneSemitones: 3 }),
    ...velLayers(42, ["hh/13_hh_switchangel.wav", "hh/12_hh_switchangel.wav"], {
      ...top,
      role: "hat",
      pan: 0.1,
      chokeGroup: 1,
    }),
    ...velLayers(44, ["hh/11_hh_mot4i.wav"], { ...top, role: "hat", pan: 0.1, chokeGroup: 1 }),
    ...velLayers(46, ["oh/11_oh_switchangel.wav"], { ...top, role: "hat", pan: 0.1, chokeGroup: 1 }),
    ...velLayers(49, ["cr/11_cr_mot4i.wav"], { ...top, role: "cymbal" }),
    ...velLayers(51, ["rd/10_rd_switchangel.wav"], { ...top, role: "cymbal", pan: 0.3 }),
    ...velLayers(55, ["oh/10_oh_switchangel.wav"], { ...top, role: "cymbal", pan: -0.2 }),
    ...velLayers(56, ["cb/10_perc_switchangel.wav"], { role: "perc", pan: 0.16 }),
    ...velLayers(57, ["cr/10_cr_switchangel.wav"], { ...top, role: "cymbal", pan: 0.25 }),
    ...velLayers(70, ["sh/10_sh_switchangel.wav"], { ...top, role: "perc", pan: -0.25 }),
    ...[10, 11, 12, 13, 14].flatMap((n, i) =>
      velLayers(75 + i, [`misc/${n}_misc_switchangel_ludens.wav`], { role: "perc", pan: i % 2 ? 0.2 : -0.2 }),
    ),
  ]);
}
