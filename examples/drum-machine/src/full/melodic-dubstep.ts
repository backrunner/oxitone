import { Project } from "@oxitone/core";
import { defaultSongAssets, type SongAssetFactory } from "./acoustic-assets.js";
import { createDrumArrangement } from "./drum-arrangement.js";
import { createMix } from "./mix.js";
import { applyMotion } from "./motion.js";
import { createOrchestration } from "./orchestration.js";
import { bassAnswer, dropPhrase, neuroFill } from "./phrasing.js";
import { bar, note, preview, sections } from "./shared.js";
import { horizonHook } from "./themes.js";

export const dubstep = {
  slug: "after-the-horizon",
  title: "After the Horizon / 地平线之后",
  bpm: 140,
  bars: 104,
  sections: [
    ["First light / Soft Piano", 0],
    ["Lift / Build I", 8],
    ["Open sky / Drop I", 24],
    ["Weightless / Break", 40],
    ["Signal / Build II", 56],
    ["Beyond / Drop II", 72],
    ["Afterglow / Reprise", 88],
    ["Horizon / Outro", 96],
  ] as const,
};

/** 104 bars in F# minor; multi-sampled pianos/strings/guitar, multi-engine synthesis, and hybrid half-time drops. */
export function createDubstepSong(makeAssets: SongAssetFactory = defaultSongAssets): Project {
  const p = new Project({ name: dubstep.title, seed: 2026090802 });
  p.setTempo(dubstep.bpm);
  const mix = createMix(p, makeAssets(p));
  const orchestration = createOrchestration(p, mix);
  const drumArrangement = createDrumArrangement(p, mix.percussion);

  const ct = p.addTrack("Supersaw chords").use(mix.saw);
  const bodyT = p.addTrack("Chords · center body").use(mix.body);
  const pulseT = p.addTrack("Chords · upper pulse sheen").use(mix.pulse);
  const edgeT = p.addTrack("Chords · distorted rhythm edge").use(mix.edge);
  const choirT = p.addTrack("Choir · vocal formant stack").use(mix.choir);
  const chordAirT = p.addTrack("Air · drop chord sustain").use(mix.chordAir);
  const haloT = p.addTrack("Halo · final chorus air").use(mix.shimmer);

  const st = p.addTrack("Sub").use(mix.sub);
  const subBoomT = p.addTrack("FX · sub impact boom").use(mix.subBoom);
  const basslineT = p.addTrack("Bassline · harmonic weight").use(mix.foundation);
  const wt = p.addTrack("Mid bass · syncopation").use(mix.growl);
  const vowelT = p.addTrack("Vowel bass · response").use(mix.vowel);
  const laserT = p.addTrack("Laser bass · turnaround stabs").use(mix.laser);
  const neuroT = p.addTrack("Neuro bass · turnaround chugs").use(mix.neuro);
  const reeseT = p.addTrack("Undertow · bridge bassline").use(mix.reese);

  const lt = p.addTrack("Lead · horizon theme").use(mix.lead);
  const reedT = p.addTrack("Lead · vocal reed body").use(mix.reedLead);
  const glassLeadT = p.addTrack("Lead · octave glass air").use(mix.glassLead);
  const sparkT = p.addTrack("Drop II · answering phrase").use(mix.sparkle);
  const arpT = p.addTrack("Orbit · pluck movement").use(mix.arp);
  const pluckT = p.addTrack("Ember · chord pluck answers").use(mix.pluck);
  const at = p.addTrack("Bloom / build tension").use(mix.air);
  const liftT = p.addTrack("Noise · build lifts").use(mix.lift);
  const fallT = p.addTrack("Noise · downlifters").use(mix.fall);

  const chordAttacks: number[] = [];
  const chords = [
    [54, 57, 61, 64, 68],
    [50, 54, 57, 61, 64],
    [57, 61, 64, 71],
    [52, 59, 64, 68],
  ];
  const roots = [30, 26, 33, 28];

  for (let b = 0; b < dubstep.bars; b++) {
    const drop = (b >= 24 && b < 40) || (b >= 72 && b < 88);
    const build = (b >= 8 && b < 24) || (b >= 56 && b < 72);
    const buildPos = b < 24 ? b - 8 : b - 56;
    const final = b === 103;
    const index = b >= 102 ? 0 : Math.floor(b / 2) % 4,
      chord = chords[index]!,
      root = roots[index]!;

    orchestration.write(b, chord, root);

    if (drop) {
      const { accents: rhythm, open, second, position, turn } = dropPhrase(b);
      chordAttacks.push(...rhythm.map((t) => b * 4 + t));
      const voicing = [...chord.slice(1), chord[1]! + 12];
      const gateLen = (t: number, i: number, cap: number) =>
        Math.min(cap, (rhythm[i + 1] ?? (turn ? 2.95 : 4)) - t - 0.05);

      bar(
        ct,
        b,
        rhythm.flatMap((t, i) =>
          voicing.map((pitch) => note(pitch, t, gateLen(t, i, open ? 1.4 : 0.95), i === 0 ? 0.9 : 0.82)),
        ),
        open ? "Sky · open final chorus" : "Sky · rhythmic bloom",
      );
      bar(
        bodyT,
        b,
        rhythm.flatMap((t, i) =>
          chord.slice(0, 3).map((pitch) => note(pitch, t, gateLen(t, i, open ? 1.25 : 0.74), 0.78)),
        ),
        "Sky · chord foundation",
      );
      bar(
        pulseT,
        b,
        rhythm.flatMap((t, i) =>
          chord.slice(-3).map((pitch) => note(pitch + 12, t, gateLen(t, i, open ? 1.25 : 0.7), second ? 0.78 : 0.66)),
        ),
        "Pulse · upper chord texture",
      );
      bar(
        choirT,
        b,
        rhythm.flatMap((t, i) =>
          chord
            .slice(1, 4)
            .map((pitch) => note(pitch + 12, t, gateLen(t, i, open ? 1.35 : 0.85), second ? 0.76 : 0.64)),
        ),
        "Choir · formant chord bloom",
      );
      bar(
        chordAirT,
        b,
        rhythm.map((t, i) => note(72, t, gateLen(t, i, open ? 1.35 : 0.88), i === 0 ? 0.86 : 0.74)),
        "Air · gated stadium sheen",
      );
      bar(
        edgeT,
        b,
        [0, ...(turn ? [] : [1.5])].flatMap((t) =>
          chord.slice(0, 3).map((pitch) => note(pitch, t, 0.38, second ? 0.86 : 0.74)),
        ),
        "Edge · chord attack contrast",
      );

      bar(st, b, [note(root, 0, turn ? 3.12 : 3.88, 0.96)], "Sub · sustained weight");
      bar(
        basslineT,
        b,
        [
          note(root, 0, 1.38, 0.88),
          note(root, 1.5, 0.85, 0.84),
          note(root, 2.5, turn ? 0.45 : 0.65, 0.86),
          ...(turn ? [] : [note(root + 12, 3.25, 0.57, 0.76)]),
        ],
        "Bassline · driving harmonics",
      );
      bar(wt, b, bassAnswer(root, b), turn ? "Signal · turnaround" : "Signal · bass answer");
      if (position >= 2 || second) {
        bar(vowelT, b, [note(root + 12, 2.25, turn ? 0.44 : 0.68, 0.88)], "Formant · call / response");
      }
      const neuroNotes = neuroFill(root, b);
      if (neuroNotes.length) bar(neuroT, b, neuroNotes, turn ? "Neuro · turnaround blitz" : "Neuro · mid-bar chug");
      if (position % 4 >= 2) {
        bar(
          laserT,
          b,
          (turn ? [3.125, 3.625] : [3.5]).map((t, i) => note(root + 12 + (i ? 7 : 12), t, 0.18, 0.84 - i * 0.06)),
          "Laser · spectral turnaround",
        );
      }
      if (second || position >= 8) bar(reeseT, b, [note(root + 12, 0, 1.15, 0.72)], "Undertow · drop weight");

      const hook = horizonHook(b);
      bar(lt, b, hook, second ? "Horizon · final chorus" : "Horizon · drop hook");
      if (second || position >= 4) {
        bar(
          reedT,
          b,
          hook.map((h) => ({ ...h, velocity: h.velocity * (second ? 0.92 : 0.78) })),
          "Horizon · vocal reed double",
        );
      }
      if (second || position >= 8) {
        bar(
          glassLeadT,
          b,
          hook.map((h) => ({ ...h, velocity: h.velocity * (open ? 0.88 : 0.72) })),
          "Horizon · crystalline octave double",
        );
      }
      if (second && b % 2) {
        bar(
          sparkT,
          b,
          [note(chord[2]! + 12, 1.75, 0.6, 0.62), note(chord[1]! + 24, 3.0, 0.28, 0.56)],
          "Prism · answer",
        );
      }
      if (position >= 4 && (b % 4 === 2 || second)) {
        bar(
          arpT,
          b,
          [0.25, 0.75, 1.25, 2.75, 3.25, 3.75]
            .filter((t) => !turn || t < 3)
            .map((t, i) => note(chord[1 + (i % 3)]! + 24, t, 0.16, second ? 0.56 : 0.48)),
          "Orbit · phrase sparkle",
        );
      }
      if (position >= 4 && !turn) {
        bar(
          pluckT,
          b,
          [0.5, 2.75].flatMap((t) => chord.slice(1).map((pitch) => note(pitch, t, 0.22, second ? 0.72 : 0.64))),
          "Ember · offbeat chord answer",
        );
      }
      if (open) bar(haloT, b, [note(chord[2]! + 24, 0.25, 3.2, 0.62)], "Halo · final lift");
    }

    if (((b >= 60 && b < 71) || (b >= 88 && b < 96)) && !drop) {
      bar(
        choirT,
        b,
        chord.slice(1, 4).map((pitch) => note(pitch + 12, 0, 3.75, b < 71 ? 0.42 + (b - 60) * 0.02 : 0.48)),
        "Choir · atmospheric swell",
      );
    }
    if ((build || (drop && b % 8 >= 4) || (b >= 44 && b < 56) || (b >= 88 && b < 100)) && !final) {
      bar(
        at,
        b,
        chord
          .slice(1)
          .map((pitch) =>
            note(pitch + 12, 0, build && buildPos === 15 ? 3.0 : 3.8, build ? 0.4 + buildPos * 0.015 : 0.48),
          ),
        "Bloom · widening horizon",
      );
    }
    if ((b >= 48 && b < 56) || (build && buildPos < 8) || (b >= 88 && b < 96)) {
      bar(reeseT, b, [note(root + 12, 0, 1.8, 0.66), note(root + 12, 2.5, 1.25, 0.58)], "Undertow · rolling bridge");
      if (b % 2) {
        bar(
          pluckT,
          b,
          [0.75, 2.5, 3.25].flatMap((t) => chord.slice(1).map((pitch) => note(pitch, t, 0.2, 0.54))),
          "Ember · bridge pulse",
        );
      }
    }
    if (build && buildPos >= 4) {
      bar(liftT, b, [note(72, 0, buildPos === 15 ? 2.95 : 3.9, 0.12 + buildPos * 0.03)], "Air · rising tension");
      if (buildPos < 15) {
        const steps = buildPos >= 12 ? 16 : 8;
        bar(
          arpT,
          b,
          Array.from({ length: steps }, (_, i) =>
            note(chord[1 + (i % 3)]! + 12, i * (4 / steps), 0.17, 0.38 + buildPos * 0.016),
          ),
          "Orbit · accelerating lift",
        );
      }
    }
    if ([24, 32, 40, 72, 80, 88, 96].includes(b)) {
      bar(fallT, b, [note(72, 0, 2.4, b === 40 || b === 96 ? 0.36 : 0.68)], "Air · transition wash");
    }
    if ([24, 32, 40, 72, 80, 88].includes(b)) {
      bar(subBoomT, b, [note(root, 0, 1.6, drop ? 0.88 : 0.62)], "FX · sub impact arrival");
    }
    if ((b >= 48 && b < 56) || (b >= 88 && b < 100)) {
      bar(st, b, [note(root, 0, 2.9, b >= 96 ? 0.38 : 0.56)], "Sub · reprise foundation");
    }

    drumArrangement.write(b, root);
  }

  applyMotion(mix, drumArrangement.duckHits, chordAttacks, drumArrangement.kickHits);
  // Master fader stays at unity (1.0) so the insert limiter ceiling governs true-peak delivery.
  sections(p, dubstep.sections, dubstep.bars, 1.0);
  return p;
}

export default function createProject() {
  return preview(createDubstepSong());
}
