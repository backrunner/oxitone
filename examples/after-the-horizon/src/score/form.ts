/** Song clock and section map. Every other score file measures its bars from these names. */
export const bpm = 150;
export const hzPerBeat = bpm / 60;

/** Zero-based bar on which each section starts. */
export const form = {
  intro: 0,
  buildI: 8,
  dropI: 24,
  breakdown: 40,
  buildII: 56,
  dropII: 72,
  finale: 88,
  reprise: 104,
  outro: 112,
  end: 120,
} as const;

export const sectionNames = [
  ["First light / Intro", form.intro],
  ["Lift / Build I", form.buildI],
  ["Open sky / Drop I", form.dropI],
  ["Weightless / Break", form.breakdown],
  ["Signal / Build II", form.buildII],
  ["Undertow / Drop II", form.dropII],
  ["Beyond / Final chorus", form.finale],
  ["Afterglow / Reprise", form.reprise],
  ["Horizon / Outro", form.outro],
] as const;

/** A drop is scored in eight-bar phrases. Undertow belongs to the bass and is written in `cutup.ts`. */
export interface DropPhrase {
  start: number;
  kind: "hook" | "answer" | "cutup" | "climax";
  /** Layers added for the last chorus: octave lead and arpeggio. */
  full: boolean;
}

export const dropPhrases: readonly DropPhrase[] = [
  { start: form.dropI, kind: "hook", full: false },
  { start: form.dropI + 8, kind: "answer", full: false },
  { start: form.dropII, kind: "cutup", full: false },
  { start: form.dropII + 8, kind: "cutup", full: false },
  { start: form.finale, kind: "hook", full: true },
  { start: form.finale + 8, kind: "climax", full: true },
];

export const builds = [
  { start: form.buildI, second: false },
  { start: form.buildII, second: true },
] as const;

/** The two downbeats on which a drop lands and hands the tune to the piano. */
export const seams = [form.breakdown, form.reprise] as const;

/** The downbeats that open a drop; each follows a cleared final beat. */
export const dropStarts = [form.dropI, form.dropII] as const;
