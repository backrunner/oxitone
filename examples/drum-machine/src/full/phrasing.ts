import { note, type Hit } from "./shared.js";

/** Four-bar cells develop within each eight-bar statement, without rewriting the lead. */
export function dropPhrase(bar: number) {
  const second = bar >= 72,
    position = bar - (second ? 72 : 24);
  const open = second && position >= 8,
    turn = position % 8 === 7,
    miniTurn = position % 4 === 3;
  const chords = open
    ? [0, 1.5, 2.75]
    : position % 4 === 1
      ? [0, 0.75, 1.5, 2.5, 3.25]
      : position % 4 === 2
        ? [0, 1.25, 1.75, 2.5, 3.5]
        : [0, 1.5, 2.5, 3.5];
  // The eighth-bar turnaround hands the last beat to bass growls, rock toms, and delay throws.
  const accents = turn ? chords.filter((t) => t < 3) : chords;
  const kicks =
    position % 4 === 1
      ? [0, 0.75, 3.25]
      : position % 4 === 2
        ? [0, 1.25, 3.5]
        : second && !turn && position % 4 === 3
          ? [0, 1.5, 3.5]
          : [0, 1.5];
  return { second, position, open, turn, miniTurn, accents, kicks };
}

/** FM turbine answers in the early bar pockets, never colliding with vowel or neuro bass onsets. */
export function bassAnswer(root: number, bar: number): Hit[] {
  const { position, second } = dropPhrase(bar);
  const times = position % 2 ? [0.5, 1.25] : [0.75];
  return times.map((t, i) =>
    note(root + 12 + (second && i === 1 ? 7 : 0), t, i ? 0.24 : 0.42, (second ? 0.94 : 0.88) - i * 0.05),
  );
}

/** Neuro growl syncopations and turnaround chugs occupying late-bar pockets distinct from FM/vowel hits. */
export function neuroFill(root: number, bar: number): Hit[] {
  const { position, second, turn, miniTurn } = dropPhrase(bar);
  if (turn) {
    return [
      note(root + 12, 2.75, 0.22, 0.92),
      note(root + 15, 3.0, 0.22, 0.95),
      note(root + 19, 3.25, 0.22, 0.9),
      note(root + 12, 3.5, 0.22, 0.94),
    ];
  }
  if (miniTurn) {
    return [note(root + 12, 3.0, 0.22, 0.86), note(root + 19, 3.25, 0.22, 0.84)];
  }
  if (second || position >= 4) {
    return [note(root + 12, 1.75, 0.2, 0.82)];
  }
  return [];
}

export function dropHats(bar: number): Hit[] {
  const { position, second, turn } = dropPhrase(bar);
  const grid = [0, 0.5, 1, 1.5, 2, 2.5, 3, 3.5];
  const hits = grid
    .filter((t) => !turn || t < 3)
    .map((t) =>
      note(t === 3.5 && position % 2 ? 46 : 42, t + (t % 1 ? 0.016 : 0), 0.05, t % 1 ? (second ? 0.72 : 0.63) : 0.44),
    );
  if (position % 4 === 2) hits.push(note(42, 3.25, 0.05, 0.34), note(42, 3.75, 0.05, 0.42));
  return hits;
}

/** Post-rock clean electric guitar arpeggio weaving eighth/sixteenth chord tones. */
export function guitarPicking(chord: readonly number[], bar: number, energy = 1): Hit[] {
  const tones = [chord[0]!, chord[2]!, chord[1]! + 12, chord[3]!, chord[2]! + 12, chord[3]!, chord[1]! + 12, chord[2]!];
  return tones.map((pitch, i) => {
    const start = i * 0.5;
    const accent = i === 0 || i === 3 || i === 6 ? 0.64 : 0.48;
    const shift = bar % 4 === 3 && i === 7 ? 2 : 0;
    return note(Math.min(78, pitch + shift), start, 0.44, Math.min(0.92, accent * energy));
  });
}

/** Upward concert harp cascade illuminating phrase entries. */
export function harpCascade(chord: readonly number[], quiet = false): Hit[] {
  const ladder = [...chord.slice(1), chord[1]! + 12, chord[2]! + 12, chord[0]! + 24].filter((p) => p >= 54 && p <= 84);
  return ladder.map((pitch, i) =>
    note(pitch, i * 0.125, Math.min(2.6, 3.8 - i * 0.125), (quiet ? 0.42 : 0.58) + i * 0.03),
  );
}
