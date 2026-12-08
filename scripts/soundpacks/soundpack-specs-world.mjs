import { COMMITS, firstAttackRegion } from "./soundpack-sources.mjs";
import { buildButtonAccordionRaw, buildMtgSaxRaw, expandMidpointRange } from "./soundpack-sources-extra.mjs";

export function buildWorldAndSaxSpecs(p) {
  const rr = { filter: firstAttackRegion };
  return [
    // MTG Solo Saxophones (CC-BY-4.0)
    p(
      "soprano-saxophone",
      "Soprano Saxophone",
      "sfzinstruments/MTG.SoloSax",
      COMMITS.mtgSoloSax,
      null,
      [56, 88],
      { velocitySensitivity: 0.72, amp: { attack: 0.025, decay: 0, sustain: 1, release: 0.42 } },
      "MTG Solo Saxophones (Soprano Saxophone) by Music Technology Group, Universitat Pompeu Fabra (CC BY 4.0).",
      {
        groupFile: "saxophones.ts",
        category: "woodwinds",
        license: "CC-BY-4.0",
        custom: () =>
          buildMtgSaxRaw("sop", [
            ["p", 1, 100],
            ["f", 101, 127],
          ]),
      },
    ),
    p(
      "alto-saxophone",
      "Alto Saxophone",
      "sfzinstruments/MTG.SoloSax",
      COMMITS.mtgSoloSax,
      null,
      [49, 81],
      { velocitySensitivity: 0.72, amp: { attack: 0.028, decay: 0, sustain: 1, release: 0.45 } },
      "MTG Solo Saxophones (Alto Saxophone) by Music Technology Group, Universitat Pompeu Fabra (CC BY 4.0).",
      {
        groupFile: "saxophones.ts",
        category: "woodwinds",
        license: "CC-BY-4.0",
        custom: () =>
          buildMtgSaxRaw("alt", [
            ["p", 1, 100],
            ["f", 101, 127],
          ]),
      },
    ),
    p(
      "baritone-saxophone",
      "Baritone Saxophone",
      "sfzinstruments/MTG.SoloSax",
      COMMITS.mtgSoloSax,
      null,
      [36, 69],
      { velocitySensitivity: 0.74, amp: { attack: 0.035, decay: 0, sustain: 1, release: 0.5 } },
      "MTG Solo Saxophones (Baritone Saxophone) by Music Technology Group, Universitat Pompeu Fabra (CC BY 4.0).",
      {
        groupFile: "saxophones.ts",
        category: "woodwinds",
        license: "CC-BY-4.0",
        custom: () =>
          buildMtgSaxRaw("bar", [
            ["p", 1, 85],
            ["m", 86, 106],
            ["f", 107, 127],
          ]),
      },
    ),

    // World & Ethnic Instruments (CC0-1.0)
    p(
      "handpan",
      "D-Minor Handpan (Hang)",
      "freepats/hang-D-minor",
      COMMITS.hangDMinor,
      "Hang-D-minor 20220330.sfz",
      [52, 79],
      { velocitySensitivity: 0.72, amp: { attack: 0.002, decay: 0, sustain: 1, release: 2.2 } },
      "Hang D-Minor Handpan sampled by FreePats (CC0 1.0).",
      {
        groupFile: "world-instruments.ts",
        category: "mallets",
        ...rr,
        transform: expandMidpointRange(52, 79),
      },
    ),
    p(
      "accordion",
      "Button Accordion",
      "freepats/button-accordion-HN",
      COMMITS.buttonAccordion,
      null,
      [43, 86],
      { velocitySensitivity: 0.55, transpose: -0.25, amp: { attack: 0.045, decay: 0, sustain: 1, release: 0.22 } },
      "Button Accordion HN sampled by FreePats (CC0 1.0); Oxitone applies -25 cent master tuning to concert A440.",
      {
        groupFile: "world-instruments.ts",
        category: "keys",
        custom: buildButtonAccordionRaw,
      },
    ),
    p(
      "dan-tranh",
      "Dan Tranh Zither",
      "sgossner/VCSL",
      COMMITS.vcslSfz,
      "Chordophones/Zithers/Dan Tranh - Normal.sfz",
      [47, 84],
      { velocitySensitivity: 0.72, amp: { attack: 0.002, decay: 0, sustain: 1, release: 1.4 } },
      "Vietnamese Dan Tranh 16-string zither from Versilian Community Sample Library (CC0 1.0).",
      { groupFile: "world-instruments.ts", category: "plucked", sfzCommit: COMMITS.vcslSfz, ...rr },
    ),
    p(
      "harmonica",
      "Chromatic Harmonica",
      "sgossner/VCSL",
      COMMITS.vcslSfz,
      "Aerophones/Free Aerophones/Harmonica-Hohner-Super64 - Normal.sfz",
      [48, 97],
      { velocitySensitivity: 0.65, amp: { attack: 0.02, decay: 0, sustain: 1, release: 0.3 } },
      "Hohner Super 64 Chromatic Harmonica from Versilian Community Sample Library (CC0 1.0).",
      { groupFile: "world-instruments.ts", category: "woodwinds", sfzCommit: COMMITS.vcslSfz, ...rr },
    ),
    p(
      "balafon",
      "African Balafon",
      "sgossner/VCSL",
      COMMITS.vcslSfz,
      "Idiophones/Struck Idiophones/Balafon - Traditional Mallet.sfz",
      [60, 91],
      { velocitySensitivity: 0.75, amp: { attack: 0.001, decay: 0, sustain: 1, release: 0.9 } },
      "West African Balafon (Traditional Mallet) from Versilian Community Sample Library (CC0 1.0).",
      { groupFile: "world-instruments.ts", category: "mallets", sfzCommit: COMMITS.vcslSfz, ...rr },
    ),
    p(
      "wine-glasses",
      "Crystal Wine Glasses",
      "freepats/glass",
      COMMITS.glass,
      "Glass-20191227.sfz",
      [69, 93],
      { velocitySensitivity: 0.68, amp: { attack: 0.003, decay: 0, sustain: 1, release: 2.0 } },
      "Tuned Crystal Glasses (mallet struck) sampled by FreePats (CC0 1.0).",
      { groupFile: "world-instruments.ts", category: "mallets", ...rr },
    ),
  ];
}
