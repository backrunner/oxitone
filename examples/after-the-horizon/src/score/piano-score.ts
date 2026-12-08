import type { Track } from "@oxitone/core";
import { form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import { writePianoBookends } from "./piano-bookends.js";
import { note, phrase, type Hit } from "../shared.js";

/** One melody note: pitch, beat within the two-bar unit, length. */
type Tone = readonly [pitch: number, beat: number, length: number];

/** Two bars over one chord. `figure` is the left hand from the bass upward. */
interface Unit {
  figure: readonly [low: number, middle: number, high: number];
  melody: readonly Tone[];
}

/** How the two hands accompany a unit. Every onset lies on the eighth-note grid of the bar. */
interface Texture {
  /** Left-hand strokes as [beat, index into the figure]. Beats 0 and 4 are the two bar lines. */
  left: readonly (readonly [beat: number, tone: number])[];
  /** Beats on which the right hand plays the two upper chord tones under the melody. */
  chords: readonly number[];
  /** Double the melody an octave below. */
  octaves: boolean;
  /** Melody velocity. From 0.79 the piano plays its fourth recorded dynamic, from 0.91 its loudest. */
  melody: number;
}

const D = [38, 45, 50] as const,
  A_OVER_C_SHARP = [37, 45, 52] as const,
  F_SHARP_MINOR = [42, 49, 54] as const,
  E = [40, 47, 52] as const,
  B_MINOR = [47, 54, 59] as const,
  A = [45, 52, 57] as const;

// The break keeps the 3+3+2 grouping of the opening pulse: three notes on beats 1, 2½ and 4, then a
// long note on the next downbeat. Two units fall, the third quotes the hook C#–E–F#–A, the fourth closes.
const statement: readonly Unit[] = [
  {
    figure: D,
    melody: [
      [78, 0, 1.5],
      [76, 1.5, 1.5],
      [74, 3, 1],
      [69, 4, 3],
      [74, 7, 1],
    ],
  },
  {
    figure: A_OVER_C_SHARP,
    melody: [
      [76, 0, 1.5],
      [73, 1.5, 1.5],
      [71, 3, 1],
      [69, 4, 3],
      [71, 7, 1],
    ],
  },
  {
    figure: F_SHARP_MINOR,
    melody: [
      [73, 0, 1.5],
      [76, 1.5, 1.5],
      [78, 3, 2.5],
      [81, 5.5, 2.5],
    ],
  },
  {
    figure: E,
    melody: [
      [80, 0, 1.5],
      [78, 1.5, 1.5],
      [76, 3, 1],
      [71, 4, 3],
      [76, 7, 1],
    ],
  },
];

// The second pass rises where the first fell, reaches B5 over Bm7 and resolves the suspension A–G#.
const reply: readonly Unit[] = [
  {
    figure: D,
    melody: [
      [78, 0, 1.5],
      [76, 1.5, 1.5],
      [74, 3, 1],
      [78, 4, 1.5],
      [81, 5.5, 2.5],
    ],
  },
  {
    figure: A_OVER_C_SHARP,
    melody: [
      [81, 0, 1.5],
      [80, 1.5, 1.5],
      [76, 3, 1],
      [73, 4, 4],
    ],
  },
  {
    figure: B_MINOR,
    melody: [
      [74, 0, 1.5],
      [76, 1.5, 1.5],
      [78, 3, 1],
      [81, 4, 1.5],
      [83, 5.5, 2.5],
    ],
  },
  {
    figure: E,
    melody: [
      [81, 0, 4],
      [80, 4, 3],
      [71, 7, 1],
    ],
  },
];

// Under the returning groove the piano plays the first four bars of the hook, then two held chords.
const signal: readonly Unit[] = [
  {
    figure: F_SHARP_MINOR,
    melody: [
      [73, 0, 1.5],
      [76, 1.5, 1.5],
      [78, 3, 2.5],
      [81, 5.5, 1.5],
      [80, 7, 1],
    ],
  },
  {
    figure: D,
    melody: [
      [78, 0, 3],
      [76, 3, 1],
      [73, 4, 1.5],
      [76, 5.5, 1.5],
      [78, 7, 1],
    ],
  },
  { figure: A, melody: [[81, 0, 4]] },
  { figure: E, melody: [[80, 0, 4]] },
];

/** Alone: half notes in the left hand, the bass on both bar lines, chords on the beats of the 3+3+2. */
const alone: Texture = {
  left: [
    [0, 0],
    [2, 1],
    [4, 0],
    [6, 2],
  ],
  chords: [0, 3, 4, 7],
  octaves: false,
  melody: 0.86,
};
/** With strings: quarter notes in the left hand, every 3+3+2 beat in the right, melody in octaves. */
const flowing: Texture = {
  left: [
    [0, 0],
    [1, 1],
    [2, 2],
    [3, 1],
    [4, 0],
    [5, 1],
    [6, 2],
    [7, 1],
  ],
  chords: [0, 1.5, 3, 4, 5.5, 7],
  octaves: true,
  melody: 0.92,
};
/** With the kit: the drums carry the pulse, so the left hand marks only the two downbeats. */
const withKit: Texture = {
  left: [
    [0, 0],
    [4, 0],
  ],
  chords: [0, 3, 4, 7],
  octaves: true,
  melody: 0.88,
};
/** One chord per unit, in the middle dynamic, as the build takes over. */
const held: Texture = { left: [[0, 0]], chords: [0], octaves: false, melody: 0.72 };

/**
 * The sampler has no sustain pedal, so the pedal is written into the note lengths: the accompaniment
 * rings until the harmony changes and each melody note is held up to the next one. A key that is
 * struck again is released just before, the way a pianist re-strikes it.
 */
function hands(track: Track, bar: number, { figure, melody }: Unit, texture: Texture, name: string) {
  const notes: Hit[] = [];
  const strike = (n: Hit) => {
    let duration = n.duration;
    for (const sounding of notes) {
      if (sounding.pitch !== n.pitch) continue;
      // Two voices on one key at the same moment are one stroke.
      if (sounding.start === n.start) return;
      if (sounding.start < n.start) sounding.duration = Math.min(sounding.duration, n.start - 0.03 - sounding.start);
      else duration = Math.min(duration, sounding.start - 0.03 - n.start);
    }
    notes.push({ ...n, duration });
  };
  // The pedal lifts where the harmony changes: after two bars, or after one under the suspension.
  const change = harmonyAt(bar).inner.join() === harmonyAt(bar + 1).inner.join() ? 8 : 4;
  const ring = (beat: number) => (beat < change ? change : 8) - 0.05 - beat;

  for (const [i, [pitch, beat, length]] of melody.entries()) {
    const next = melody[i + 1]?.[1];
    const duration = next === undefined ? length : next - beat - 0.04;
    strike(note(pitch, beat, duration, Math.min(1, texture.melody + (i === 0 ? 0.05 : length > 2 ? 0.03 : 0))));
    if (texture.octaves) strike(note(pitch - 12, beat, duration, 0.62));
  }
  // Both hands accompany well below the melody. The firmest strokes are the two on the bar lines,
  // so the bar is counted from the left hand even where the melody is tied across it.
  for (const [beat, tone] of texture.left)
    strike(note(figure[tone]!, beat, ring(beat), beat === 0 ? 0.66 : beat === 4 ? 0.64 : beat % 2 === 0 ? 0.46 : 0.4));
  for (const beat of texture.chords) {
    const { inner } = harmonyAt(bar + (beat >= 4 ? 1 : 0));
    for (const pitch of inner.slice(1)) strike(note(pitch, beat, ring(beat), beat % 4 === 0 ? 0.5 : 0.4));
  }
  phrase(
    track,
    bar,
    2,
    notes.sort((a, b) => a.start - b.start || a.pitch - b.pitch),
    name,
  );
}

export function writePiano(soft: Track, grand: Track) {
  writePianoBookends(soft);
  for (const [i, unit] of statement.entries())
    hands(grand, form.breakdown + 2 * i, unit, alone, "Weightless · the piano alone");
  for (const [i, unit] of reply.entries())
    hands(grand, form.breakdown + 8 + 2 * i, unit, flowing, "Weightless · with strings");
  for (const [i, unit] of signal.entries())
    hands(grand, form.buildII + 2 * i, unit, i < 2 ? withKit : held, "Signal · the hook on the piano");
}
