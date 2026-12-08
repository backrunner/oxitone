import { finalizePads, velLayers } from "./soundpack-drum-sources.mjs";

const ND = "Wilkinson Audio/Naked Drums/Samples";

export function buildModernRockKitRaw() {
  const tom1 = [`${ND}/-OH_D3_10_one-K58E.flac`, `${ND}/-OH_D3_20_one-SCPM.flac`, `${ND}/-OH_D3_30_one-E1OL.flac`];
  return finalizePads([
    ...velLayers(35, [`${ND}/-OH_Black_D2_20_one-35AH.flac`, `${ND}/-OH_Black_D2_40_one-DSR6.flac`], {
      role: "kick",
      volumeDb: 4,
    }),
    ...velLayers(
      36,
      [
        `${ND}/-Bottom_Black_D2_20_one-II9X.flac`,
        `${ND}/-Bottom_Black_D2_30_one-NLNF.flac`,
        `${ND}/-Bottom_Black_D2_40_one-HLYB.flac`,
        `${ND}/-Bottom_Black_D2_50_one-V4WI.flac`,
      ],
      { role: "kick" },
    ),
    ...velLayers(37, [`${ND}/TopOne_Black_D2_50_one-94P3.flac`], { role: "snare", volumeDb: -6 }),
    ...velLayers(
      38,
      [
        `${ND}/-TopOne_Black_D2_20_one-9XTQ.flac`,
        `${ND}/-TopOne_Black_D2_30_one-D1ZY.flac`,
        `${ND}/-TopOne_Black_D2_40_one-J3ZS.flac`,
        `${ND}/-TopOne_Black_D2_50_one-TPAQ.flac`,
      ],
      { role: "snare" },
    ),
    ...velLayers(
      40,
      [
        `${ND}/-TopOne_Black_D2_20_one-F0M6.flac`,
        `${ND}/-TopOne_Black_D2_30_one-V6JZ.flac`,
        `${ND}/-TopOne_Black_D2_50_one-19ON.flac`,
      ],
      { role: "snare" },
    ),
    ...velLayers(
      41,
      [`${ND}/-OH_D3_10_one-38X2.flac`, `${ND}/-OH_D3_20_one-1KRF.flac`, `${ND}/-OH_D3_30_one-ZWA5.flac`],
      { role: "tom", pan: -0.35, volumeDb: 5 },
    ),
    ...velLayers(
      43,
      [`${ND}/-OH_D3_10_one-MKLJ.flac`, `${ND}/-OH_D3_20_one-K1TI.flac`, `${ND}/-OH_D3_30_one-AW1C.flac`],
      { role: "tom", pan: -0.22 },
    ),
    ...velLayers(
      45,
      [`${ND}/-OH_D3_10_one-9AG1.flac`, `${ND}/-OH_D3_20_one-OJXT.flac`, `${ND}/-OH_D3_30_one-AATE.flac`],
      { role: "tom", pan: -0.08 },
    ),
    ...velLayers(
      47,
      [`${ND}/-OH_D3_10_one-C75T.flac`, `${ND}/-OH_D3_20_one-6XRU.flac`, `${ND}/-OH_D3_30_one-G8NW.flac`],
      { role: "tom", pan: 0.1 },
    ),
    ...velLayers(48, tom1, { role: "tom", pan: 0.25 }),
    ...velLayers(50, tom1, { role: "tom", pan: 0.35, tuneSemitones: 2 }),
    ...velLayers(42, [`${ND}/OH_A2_10_one-CWG6.flac`, `${ND}/OH_A2_20_one-4I2D.flac`, `${ND}/OH_A2_30_one-PF2U.flac`], {
      role: "hat",
      pan: 0.25,
      chokeGroup: 1,
    }),
    ...velLayers(44, [`${ND}/OH_E2_10_one-TCLW.flac`], { role: "hat", pan: 0.25, chokeGroup: 1 }),
    ...velLayers(46, [`${ND}/OH_F2_10_one-UFYV.flac`, `${ND}/OH_F2_20_one-GZYD.flac`, `${ND}/OH_F2_30_one-KL3V.flac`], {
      role: "hat",
      pan: 0.25,
      chokeGroup: 1,
      volumeDb: 5,
    }),
    ...velLayers(49, [`${ND}/OH_D3_10_one-H2DR.flac`, `${ND}/OH_D3_20_one-CX1I.flac`, `${ND}/OH_D3_30_one-W5TF.flac`], {
      role: "cymbal",
      pan: -0.36,
      volumeDb: -2,
    }),
    ...velLayers(51, [`${ND}/OH_D3_10_one-KXMA.flac`, `${ND}/OH_D3_20_one-NF8L.flac`, `${ND}/OH_D3_30_one-2HUY.flac`], {
      role: "cymbal",
      pan: 0.36,
      volumeDb: -2,
    }),
    ...velLayers(52, [`${ND}/OH_D3_10_one-KI3W.flac`, `${ND}/OH_D3_20_one-ZI80.flac`, `${ND}/OH_D3_30_one-DYXB.flac`], {
      role: "cymbal",
      pan: 0.42,
      volumeDb: -2,
    }),
    ...velLayers(53, [`${ND}/OH_E3_10_one-DJ89.flac`], { role: "cymbal", pan: 0.36 }),
    ...velLayers(55, [`${ND}/OH_D3_20_one-8T96.flac`, `${ND}/OH_D3_30_one-BN9R.flac`], {
      role: "cymbal",
      pan: -0.22,
      volumeDb: -2,
    }),
    ...velLayers(57, [`${ND}/OH_D3_10_one-6447.flac`, `${ND}/OH_D3_20_one-T1YU.flac`, `${ND}/OH_D3_30_one-2TAZ.flac`], {
      role: "cymbal",
      pan: 0.32,
      volumeDb: -2,
    }),
  ]);
}
