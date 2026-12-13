import type { Project } from "@oxitone/core";
import { dropPhrases, form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { bar, note, type Hit } from "../shared.js";
import { chorusTurn, undertow, type Pull } from "./undertow.js";

type Voice = "yoi" | "wub" | "screech";
/** One pickup of the choruses. `offset` is in semitones above the chord root. */
type Word =
  | readonly [voice: "yoi", start: number, length: number, offset: number, vowel: number]
  | readonly [voice: "wub" | "screech", start: number, length: number, offset?: number];

// Fold a fifth back into the sine's range, E1–D2. Octaves stay on the root.
function subKey(root: number, offset = 0) {
  if (offset !== 7) return root;
  return root + (root > 31 ? -5 : 7);
}

/**
 * Drop I answers an octave above the sub. In the finale the growls speak in the sub's own
 * octave: the harmonics lie twice as close together, and the bus filter hands the fundamental
 * to the sine. A scored octave leap still rises above it.
 */
function growlKey(root: number, offset: number, low: boolean) {
  if (!low) return root + 12 + offset;
  return offset === 12 ? root + 12 : subKey(root, offset);
}

// The chorus pickups take over where the harmonic bassline rests.
const pickup: readonly Word[] = [["yoi", 3.5, 0.45, 0, 0.3]];
const halfTurn: readonly Word[] = [
  ["yoi", 2.5, 0.45, 0, 0],
  ["yoi", 3, 0.45, 12, 0.6],
  ["wub", 3.5, 0.48],
];
const fullTurn: readonly Word[] = [
  ["screech", 2.5, 0.45],
  ["yoi", 3, 0.45, 0, 0.2],
  ["yoi", 3.5, 0.45, 7, 0.8],
];

export interface BassColors {
  vowels: { beat: number; value: number }[];
  talk: (Pull & { beat: number })[];
}

export function writeDropBass(p: Project, mix: Mix): BassColors {
  const sub = p.addTrack("Sub").use(mix.sub);
  const bass = p.addTrack("Bassline · harmonic weight").use(mix.foundation);
  const tracks = {
    yoi: p.addTrack("Growl · yoi replies").use(mix.yoi),
    wub: p.addTrack("Growl · wub replies").use(mix.wub),
    screech: p.addTrack("Growl · screech accents").use(mix.screech),
  };
  const talk = p.addTrack("Growl · talking bass").use(mix.talk).use(mix.growlSaw);
  const surge = p.addTrack("Surge · gated reese").use(mix.surge);
  const pressure = p.addTrack("Pressure · drop sub").use(mix.pressure);
  const colors: BassColors = { vowels: [], talk: [] };

  for (const section of dropPhrases) {
    const low = section.start >= form.finale;
    for (let pos = 0; pos < 8; pos++) {
      const b = section.start + pos,
        root = harmonyAt(b).bass;
      if (section.kind === "climax" && pos === 7) {
        bar(sub, b, [note(root, 0, 1.94, 0.94)], "Sub · release into the backbeat");
        bar(bass, b, [note(root + 12, 0, 1.27, 0.84), note(root + 19, 1.5, 0.38, 0.71)], "Bassline · final fifth");
        continue;
      }
      if (section.kind === "undertow") {
        const { bed, subEnd, pulls } = undertow[pos]!;
        // Duck the existing sine through the snare without restarting
        // its phase. Leave a rest for the first tom fill only.
        bar(pressure, b, [note(root, 0, subEnd, 1)], "Pressure · continuous root");
        // The saws support the hook on calls. On replies, release all three
        // layers together and let Pressure sustain alone into the backbeat.
        const spans = bed ?? pulls.map(({ start, length }) => [start, length] as const);
        const weight = spans.map(([start, length]) => note(root + 12, start, length, 0.82));
        bar(surge, b, weight, "Surge · octave above the sub");
        const hits = pulls.map(({ start, length }) => note(root, start, length, 1));
        bar(talk, b, hits, "Undertow · vowel pulse");
        for (const pull of pulls) colors.talk.push({ ...pull, beat: b * 4 + pull.start });
        continue;
      }
      const turn = pos === 7 ? fullTurn : pos === 3 ? halfTurn : pos % 4 === 1 ? pickup : [];
      const words = turn.filter(([voice]) => !(section.full && voice === "wub"));
      if (section.full && turn === halfTurn) {
        bar(talk, b, [note(root, chorusTurn.start, chorusTurn.length, 1)], "Growl · talking pickup");
        colors.talk.push({ ...chorusTurn, beat: b * 4 + chorusTurn.start });
      }

      const pickups: Record<Voice, Hit[]> = { yoi: [], wub: [], screech: [] };
      for (const [voice, start, length, offset = 0, vowel] of words) {
        const velocity = voice === "screech" ? 0.8 : start % 1 === 0 ? 0.94 : 0.84;
        pickups[voice].push(note(growlKey(root, offset, low), start, length, velocity));
        if (vowel !== undefined) colors.vowels.push({ beat: b * 4 + start, value: vowel });
      }
      for (const voice of ["yoi", "wub", "screech"] as const) bar(tracks[voice], b, pickups[voice], `Growl · ${voice}`);

      const starts = words.map(([, start]) => start);
      const until = starts.length ? Math.min(...starts) - 0.06 : 3.92;
      bar(sub, b, [note(root, 0, 3.92, 0.94)], "Sub · root");
      const pickupNote = until > 3.5 ? [note(root + (pos % 4 === 0 ? 19 : 12), 3, 0.86, 0.66)] : [];
      bar(bass, b, [note(root + 12, 0, Math.min(until, 2.84), 0.84), ...pickupNote], "Bassline · root and pickup");
    }
  }
  return colors;
}
