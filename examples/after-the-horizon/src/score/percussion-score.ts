import type { DropPhrase } from "./form.js";
import type { DropBar } from "./phrasing.js";
import { note, type Hit } from "../shared.js";

// EDM kit: short snare 38 and rim click 37. Hand kit: tambourine 54, bongos 60 and 61, muted conga 62,
// open conga 63, and two maraca strokes on 69 and 70.
const SNARE = 38,
  STICK = 37,
  TAMBOURINE = 54,
  BONGO_HIGH = 60,
  BONGO_LOW = 61,
  CONGA_MUTED = 62,
  CONGA_OPEN = 63,
  MARACA_OUT = 70,
  MARACA_BACK = 69;

/** Where a bar stops so that its fill or its hand-off has room. */
const limit = (bar: DropBar) => (bar.turn === "stop" ? 1.9 : bar.turn === "full" ? 2.2 : bar.turn === "half" ? 2.9 : 4);
const within = (bar: DropBar, hits: Hit[]) => hits.filter((hit) => hit.start < limit(bar));
/** The bars that carry the hand-drum pickup: the second of every four, outside the bass phrase. */
const handBar = (phrase: DropPhrase, pos: number) => phrase.kind !== "heavy" && pos % 4 === 1;

/**
 * Ghost strokes around the backbeat for the three bars of every four that have no fill.
 * All stay below velocity 0.33, inside the quietest recorded dynamic of the snare.
 * A stroke that would land on a kick pickup is left out.
 */
export function ghostStrokes(pos: number, bar: DropBar): Hit[] {
  const strokes =
    pos % 4 === 0
      ? [note(SNARE, 3.75, 0.06, 0.28)]
      : pos % 4 === 1
        ? [note(SNARE, 1.75, 0.06, 0.3), note(SNARE, 2.5, 0.06, 0.22)]
        : [note(SNARE, 1.75, 0.06, 0.22), note(SNARE, 2.75, 0.06, 0.27), note(SNARE, 3.75, 0.06, 0.32)];
  return strokes.filter((stroke) => !bar.kicks.includes(stroke.start));
}

/** The second four bars of each lift: the side stick and one ghost stroke join the half-time groove. */
export function liftDetail(pos: number): { stick: Hit[]; ghost: Hit[] } {
  if (pos < 4 || pos > 7) return { stick: [], ghost: [] };
  const turn = pos === 7;
  return {
    stick: (turn ? [1.25] : [1.25, 3.25]).map((t, i) => note(STICK, t + 0.006, 0.08, i ? 0.44 : 0.36)),
    ghost: pos === 5 || pos === 6 ? [note(SNARE, 3.75, 0.06, 0.26)] : [],
  };
}

/** Side-stick clicks on the second sixteenth of a beat, which the kick and the ghost strokes never use. */
export function stickBar(phrase: DropPhrase, pos: number, bar: DropBar): Hit[] {
  const times = pos % 2 === 0 ? [1.25, 3.25] : handBar(phrase, pos) ? [1.25] : [0.25, 3.25];
  return within(
    bar,
    times.map((t, i) => note(STICK, t + 0.006, 0.08, i === times.length - 1 ? 0.46 : 0.38)),
  );
}

/** A tambourine on beats two and four turns the half-time bar into a double-time one. */
export function tambourineBar(phrase: DropPhrase, bar: DropBar): Hit[] {
  const hits = [note(TAMBOURINE, 1.004, 0.12, 0.6), note(TAMBOURINE, 3.004, 0.12, 0.68)];
  if (phrase.kind === "climax") hits.push(note(TAMBOURINE, 1.504, 0.1, 0.4), note(TAMBOURINE, 3.504, 0.1, 0.44));
  return within(bar, hits).sort((a, b) => a.start - b.start);
}

/** Bongos and congas roll into the third bar of every four. */
export function handDrums(phrase: DropPhrase, pos: number, bar: DropBar): Hit[] {
  if (!handBar(phrase, pos)) return [];
  return within(bar, [
    note(CONGA_MUTED, 2.51, 0.1, 0.5),
    note(BONGO_HIGH, 3.005, 0.1, 0.58),
    note(BONGO_LOW, 3.255, 0.1, 0.5),
    note(CONGA_OPEN, 3.75, 0.16, 0.66),
  ]);
}

/** Sixteenth-note maracas: out on the eighths, back in between, with a soft accent on every beat. */
export function shakerBar(end = 4): Hit[] {
  return Array.from({ length: 16 }, (_, i) => i / 4)
    .filter((t) => t < end)
    .map((t) =>
      note(t % 0.5 === 0 ? MARACA_OUT : MARACA_BACK, t + 0.006, 0.07, t % 1 === 0 ? 0.52 : t % 0.5 === 0 ? 0.4 : 0.3),
    );
}
