import { basename } from "node:path";

export function velLayers(key, paths, opts = {}) {
  const { role = "perc", pan = 0, tuneSemitones = 0, chokeGroup = 0, volumeDb = 0, flattenDir = false } = opts;
  return paths.map((remotePath, idx) => {
    const soft = Math.floor((idx * 127) / paths.length) + 1;
    const loud = Math.floor(((idx + 1) * 127) / paths.length);
    const parts = remotePath.split("/");
    const file =
      flattenDir && parts.length >= 2 ? `${parts[parts.length - 2]}_${parts[parts.length - 1]}` : basename(remotePath);
    return {
      file,
      remotePath,
      rootKey: key,
      keyRange: [key, key],
      velocityRange: [soft, loud],
      role,
      pan,
      tuneSemitones,
      chokeGroup,
      volumeDb,
    };
  });
}

export function finalizePads(entries) {
  const uniqueFiles = new Map();
  const rawRegions = [];
  for (const e of entries) {
    if (uniqueFiles.has(e.file) && uniqueFiles.get(e.file).remotePath !== e.remotePath) {
      throw new Error(`Drum soundpack filename collision: ${e.file} (${e.remotePath})`);
    }
    uniqueFiles.set(e.file, { file: e.file, remotePath: e.remotePath });
    rawRegions.push({
      file: e.file,
      rootKey: e.rootKey,
      keyRange: e.keyRange,
      velocityRange: e.velocityRange,
      role: e.role,
      pan: e.pan,
      tuneSemitones: e.tuneSemitones,
      chokeGroup: e.chokeGroup,
      volumeDb: e.volumeDb,
    });
  }
  return { rawFiles: [...uniqueFiles.values()], rawRegions };
}

export function buildStudioJazzKitRaw() {
  const ltom = [
    "Samples/oh/ltom/oh_ltom_center_vl4.flac",
    "Samples/oh/ltom/oh_ltom_center_vl10.flac",
    "Samples/oh/ltom/oh_ltom_center_vl16.flac",
  ];
  const htom = [
    "Samples/oh/htom/oh_htom_center_vl4.flac",
    "Samples/oh/htom/oh_htom_center_vl10.flac",
    "Samples/oh/htom/oh_htom_center_vl16.flac",
  ];
  return finalizePads([
    ...velLayers(35, ["Samples/oh/kick/oh_kick_snoff_vl2_rr1.flac", "Samples/oh/kick/oh_kick_snoff_vl4_rr1.flac"], {
      role: "kick",
    }),
    ...velLayers(
      36,
      [1, 2, 3, 4].map((v) => `Samples/kickmic/kick/kickmic_kick_snon_vl${v}_rr1.flac`),
      { role: "kick" },
    ),
    ...velLayers(
      37,
      ["Samples/oh/snare/oh_snare_crossstick_vl2.flac", "Samples/oh/snare/oh_snare_crossstick_vl5.flac"],
      { role: "snare" },
    ),
    ...velLayers(
      38,
      [3, 7, 11, 16].map((v) => `Samples/oh/snare/oh_snare_center_vl${v}.flac`),
      { role: "snare" },
    ),
    ...velLayers(
      40,
      [2, 5, 8].map((v) => `Samples/oh/snare/oh_snare_rimshot_vl${v}.flac`),
      { role: "snare" },
    ),
    ...velLayers(41, ltom, { role: "tom", pan: -0.35, tuneSemitones: -3 }),
    ...velLayers(43, ltom, { role: "tom", pan: -0.22 }),
    ...velLayers(45, ltom, { role: "tom", pan: -0.08, tuneSemitones: 2 }),
    ...velLayers(47, htom, { role: "tom", pan: 0.06, tuneSemitones: -2 }),
    ...velLayers(48, htom, { role: "tom", pan: 0.2 }),
    ...velLayers(50, htom, { role: "tom", pan: 0.34, tuneSemitones: 3 }),
    ...velLayers(
      42,
      [1, 2, 3, 4].map((v) => `Samples/oh/hh/oh_hh_closed_vl${v}_rr1.flac`),
      { role: "hat", pan: 0.25, chokeGroup: 1 },
    ),
    ...velLayers(
      44,
      [1, 2, 3].map((v) => `Samples/oh/hh/oh_hh_pedal_vl${v}_rr1.flac`),
      { role: "hat", pan: 0.25, chokeGroup: 1 },
    ),
    ...velLayers(
      46,
      [1, 2, 3, 4].map((v) => `Samples/oh/hh/oh_hh_open_vl${v}_rr1.flac`),
      { role: "hat", pan: 0.25, chokeGroup: 1 },
    ),
    ...velLayers(
      49,
      [1, 2, 3].map((v) => `Samples/oh/crash/oh_crash_crash_vl${v}_rr1.flac`),
      { role: "cymbal", pan: -0.35 },
    ),
    ...velLayers(
      51,
      [1, 2, 3].map((v) => `Samples/oh/ride/oh_ride_ride_vl${v}_rr1.flac`),
      { role: "cymbal", pan: 0.35 },
    ),
    ...velLayers(
      53,
      [1, 3].map((v) => `Samples/oh/ride/oh_ride_bell_vl${v}_rr1.flac`),
      { role: "cymbal", pan: 0.35 },
    ),
    ...velLayers(57, ["Samples/oh/crash/oh_crash_sizzle_vl2_rr1.flac"], { role: "cymbal", pan: 0.28 }),
    ...velLayers(59, ["Samples/oh/flatride/oh_flatride_ride_vl2_rr1.flac"], { role: "cymbal", pan: -0.25 }),
  ]);
}

export function buildLofiAcousticKitRaw() {
  const ltom = ["Samples/lofi/ltom/lofi_ltom_center_vl5.flac", "Samples/lofi/ltom/lofi_ltom_center_vl12.flac"];
  const htom = ["Samples/lofi/htom/lofi_htom_center_vl5.flac", "Samples/lofi/htom/lofi_htom_center_vl12.flac"];
  return finalizePads([
    ...velLayers(
      35,
      ["Samples/lofi/kick/lofi_kick_snoff_vl2_rr1.flac", "Samples/lofi/kick/lofi_kick_snoff_vl4_rr1.flac"],
      { role: "kick" },
    ),
    ...velLayers(
      36,
      [1, 2, 3, 4].map((v) => `Samples/lofi/kick/lofi_kick_snon_vl${v}_rr1.flac`),
      { role: "kick" },
    ),
    ...velLayers(
      37,
      ["Samples/lofi/snare/lofi_snare_crossstick_vl2.flac", "Samples/lofi/snare/lofi_snare_crossstick_vl5.flac"],
      { role: "snare" },
    ),
    ...velLayers(
      38,
      [3, 8, 12, 16].map((v) => `Samples/lofi/snare/lofi_snare_center_vl${v}.flac`),
      { role: "snare" },
    ),
    ...velLayers(
      40,
      ["Samples/lofi/snare/lofi_snare_rimshot_vl3.flac", "Samples/lofi/snare/lofi_snare_rimshot_vl7.flac"],
      { role: "snare" },
    ),
    ...velLayers(41, ltom, { role: "tom", pan: -0.3, tuneSemitones: -2 }),
    ...velLayers(43, ltom, { role: "tom", pan: -0.18 }),
    ...velLayers(45, ltom, { role: "tom", pan: -0.06, tuneSemitones: 2 }),
    ...velLayers(47, htom, { role: "tom", pan: 0.05, tuneSemitones: -2 }),
    ...velLayers(48, htom, { role: "tom", pan: 0.15 }),
    ...velLayers(50, htom, { role: "tom", pan: 0.28, tuneSemitones: 3 }),
    ...velLayers(
      42,
      [1, 2, 3, 4].map((v) => `Samples/lofi/hh/lofi_hh_closed_vl${v}_rr1.flac`),
      { role: "hat", pan: 0.22, chokeGroup: 1 },
    ),
    ...velLayers(44, ["Samples/lofi/hh/lofi_hh_pedal_vl1_rr1.flac", "Samples/lofi/hh/lofi_hh_pedal_vl3_rr1.flac"], {
      role: "hat",
      pan: 0.22,
      chokeGroup: 1,
    }),
    ...velLayers(
      46,
      [1, 2, 4].map((v) => `Samples/lofi/hh/lofi_hh_open_vl${v}_rr1.flac`),
      { role: "hat", pan: 0.22, chokeGroup: 1 },
    ),
    ...velLayers(
      49,
      ["Samples/lofi/crash/lofi_crash_crash_vl1_rr1.flac", "Samples/lofi/crash/lofi_crash_crash_vl3_rr1.flac"],
      { role: "cymbal", pan: -0.32 },
    ),
    ...velLayers(
      51,
      ["Samples/lofi/ride/lofi_ride_ride_vl1_rr1.flac", "Samples/lofi/ride/lofi_ride_ride_vl3_rr1.flac"],
      { role: "cymbal", pan: 0.32 },
    ),
    ...velLayers(53, ["Samples/lofi/ride/lofi_ride_bell_vl2_rr1.flac"], { role: "cymbal", pan: 0.32 }),
    ...velLayers(59, ["Samples/lofi/flatride/lofi_flatride_ride_vl2_rr1.flac"], { role: "cymbal", pan: -0.22 }),
  ]);
}

export function buildVintageRockKitRaw() {
  const t22 = [2, 5, 7].map((v) => `Samples/tom_22/center/oh/t22_vl${v}_rr1.flac`);
  const t15 = [3, 7].map((v) => `Samples/tom_15/center/oh/t15_vl${v}_rr1.flac`);
  return finalizePads([
    ...velLayers(
      35,
      [
        "Samples/kick_24_nodamp/kick/kick/k_nodamp_vl3_rr1.flac",
        "Samples/kick_24_nodamp/kick/kick/k_nodamp_vl6_rr1.flac",
      ],
      { role: "kick" },
    ),
    ...velLayers(
      36,
      [3, 7, 11, 14].map((v) => `Samples/kick_24/kick/kick/k_vl${v}_rr1.flac`),
      { role: "kick" },
    ),
    ...velLayers(
      37,
      ["Samples/snare_14/sidestick/oh/sn_ss_vl2_rr1.flac", "Samples/snare_14/sidestick/oh/sn_ss_vl4_rr1.flac"],
      { role: "snare" },
    ),
    ...velLayers(
      38,
      [3, 6, 10].map((v) => `Samples/snare_14/center/top/sn_center_vl${v}_rr1.flac`),
      { role: "snare" },
    ),
    ...velLayers(
      40,
      ["Samples/snare_14/rimshot/top/sn_rims_vl2_rr1.flac", "Samples/snare_14/rimshot/top/sn_rims_vl5_rr1.flac"],
      { role: "snare" },
    ),
    ...velLayers(41, t22, { role: "tom", pan: -0.35 }),
    ...velLayers(43, t22, { role: "tom", pan: -0.22, tuneSemitones: 2 }),
    ...velLayers(45, ["Samples/tom_18/center/oh/t18_vl3_rr1.flac", "Samples/tom_18/center/oh/t18_vl8_rr1.flac"], {
      role: "tom",
      pan: -0.08,
    }),
    ...velLayers(47, t15, { role: "tom", pan: 0.08 }),
    ...velLayers(48, t15, { role: "tom", pan: 0.18, tuneSemitones: 2 }),
    ...velLayers(50, ["Samples/tom_14/center/oh/t14_vl2_rr1.flac", "Samples/tom_14/center/oh/t14_vl6_rr1.flac"], {
      role: "tom",
      pan: 0.3,
    }),
    ...velLayers(
      42,
      [2, 4, 6].map((v) => `Samples/hihat_14/cl/oh/ht_cl_vl${v}_rr1.flac`),
      { role: "hat", pan: 0.25, chokeGroup: 1 },
    ),
    ...velLayers(
      44,
      ["Samples/hihat_14/chik/oh/ht_chik_vl2_rr1.flac", "Samples/hihat_14/chik/oh/ht_chik_vl5_rr1.flac"],
      { role: "hat", pan: 0.25, chokeGroup: 1 },
    ),
    ...velLayers(
      46,
      [2, 4, 6].map((v) => `Samples/hihat_14/open/oh/ht_open_vl${v}_rr1.flac`),
      { role: "hat", pan: 0.25, chokeGroup: 1 },
    ),
    ...velLayers(49, ["Samples/crash_17/cr/oh/cr_vl2_rr1.flac", "Samples/crash_17/cr/oh/cr_vl5_rr1.flac"], {
      role: "cymbal",
      pan: -0.38,
    }),
    ...velLayers(
      51,
      [2, 5, 10].map((v) => `Samples/ride_22/rd/oh/rd_vl${v}_rr1.flac`),
      { role: "cymbal", pan: 0.36 },
    ),
    ...velLayers(52, ["Samples/china_18/cn/oh/cn_vl3_rr1.flac"], { role: "cymbal", pan: 0.42 }),
    ...velLayers(53, ["Samples/ride_22/bl/oh/rd_bl_vl2_rr1.flac", "Samples/ride_22/bl/oh/rd_bl_vl4_rr1.flac"], {
      role: "cymbal",
      pan: 0.36,
    }),
    ...velLayers(
      57,
      ["Samples/crash_sizzle_17/cr/oh/crs_vl3_rr1.flac", "Samples/crash_sizzle_17/cr/oh/crs_vl6_rr1.flac"],
      { role: "cymbal", pan: 0.28 },
    ),
  ]);
}
