import type { Project } from "@oxitone/core";
import { cutup, sungCuts } from "./cutup.js";
import type { DrumArrangement } from "./drum-arrangement.js";
import { dropPhrases, dropStarts, form } from "./form.js";
import { harmonyAt, powerChord, rackRoot } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { dropBar } from "./phrasing.js";
import { bar, note, phrase } from "../shared.js";
import { dropMelody, dropPickup } from "./themes.js";

/** Lead, its octave layer and the four chord layers for every eight-bar drop phrase. */
export function writeDrops(p: Project, mix: Mix, drums: DrumArrangement) {
  const lead = p.addTrack("Lead · horizon theme").use(mix.lead);
  const flare = p.addTrack("Lead · octave layer").use(mix.flare);
  const saw = p.addTrack("Supersaw chords").use(mix.saw);
  const core = p.addTrack("Supersaw · inner triad").use(mix.core);
  const halo = p.addTrack("Supersaw · octave shimmer").use(mix.halo);
  const body = p.addTrack("Supersaw · low fifths").use(mix.body);

  for (const [i, start] of dropStarts.entries()) bar(lead, start - 1, dropPickup(i === 1), "Horizon · exposed upbeat");
  // The same upbeat closes Drop II and leads the hook back in.
  bar(
    lead,
    form.finale - 1,
    dropPickup(false).map((n) => ({ ...n, start: n.start + 1, duration: Math.min(n.duration, 0.48) })),
    "Horizon · upbeat into Beyond",
  );
  for (const section of dropPhrases) {
    if (section.kind === "cutup") {
      for (let pos = 0; pos < 8; pos++) {
        const b = section.start + pos;
        const { sky, inner, bass } = harmonyAt(b);
        drums.drop(section, pos);
        const edit = cutup[b - form.dropII]!;
        bar(
          lead,
          b,
          [
            ...edit.tune.map(([pitch, start, length]) => note(pitch, start, length, 0.9)),
            ...sungCuts(edit).map((n) => note(rackRoot(bass) + 36 + n.key, n.start, n.length, 0.9)),
          ],
          "Horizon · over the cuts",
        );
        // The whole stack plays the stabs, short enough to be one more edit of the bass line.
        const stab = (keys: readonly number[], velocity: number) =>
          dropBar(section, pos).strokes.flatMap(([t, length]) => keys.map((k) => note(k, t, length, velocity)));
        bar(saw, b, stab(sky, 0.92), "Sky · cut-up stabs");
        bar(core, b, stab(inner, 0.9), "Sky · cut-up stabs, inner triad");
        bar(halo, b, stab(sky.slice(1), 0.86), "Halo · cut-up stabs");
      }
      continue;
    }
    const melody = dropMelody(section.kind);
    const title = { hook: "drop hook", answer: "rising answer", climax: "last ascent" }[section.kind];
    phrase(lead, section.start, 8, melody, `Horizon · ${title}`);
    if (section.full || section.kind === "answer")
      phrase(
        flare,
        section.start,
        8,
        melody.filter((hit) => {
          if (section.start === form.finale) return hit.start >= 8;
          if (section.kind === "climax") return hit.start < 24;
          return true;
        }),
        `Flare · ${title} an octave above`,
      );

    for (let pos = 0; pos < 8; pos++) {
      const b = section.start + pos;
      const { sky, inner } = harmonyAt(b);
      const plan = dropBar(section, pos);
      drums.drop(section, pos);
      const bright = section.full || section.kind === "answer";
      // The pedal on top of the voicing is played hardest. Re-struck chords sit a little back.
      const stack = (keys: readonly number[], base: number) =>
        plan.strokes.flatMap(([t, len]) =>
          keys.map((k, i) => note(k, t, len, base + (i === keys.length - 1 ? 0.07 : i * 0.012) - (t > 0 ? 0.05 : 0))),
        );
      bar(saw, b, stack(sky, bright ? 0.83 : 0.78), bright ? "Sky · open chorus" : "Sky · stab and hold");
      // Bring out the lower chord tones in the first drop. Leave the E5 pedal to Sky.
      bar(core, b, stack(inner, section.full ? 0.76 : 0.84), "Sky · sixteen-voice saws");
      // Broaden the octave from two to three notes as the final chorus opens.
      const expand = section.full && b >= form.finale + 2;
      if (plan.turn !== "stop") {
        // Halo sounds an octave up. Release A5 before the hook drops to G#5.
        const upper = stack(sky.slice(expand ? 1 : 2), bright ? 0.8 : 0.7);
        const turn =
          section.start === form.finale && melody.find((n) => n.pitch === 80 && Math.floor(n.start / 4) === pos);
        const release = turn ? (turn.start % 4) - 0.18 : 4;
        const voices = upper.filter((n) => n.pitch !== 69 || n.start < release);
        for (const n of voices) {
          if (n.pitch === 69) n.duration = Math.min(n.duration, release - n.start);
        }
        bar(halo, b, voices, "Halo · upper chord tones");
      }
      bar(body, b, stack(powerChord(b), 0.8), "Body · root and fifth");
    }
  }
  // Let the octave go before the piano's E, then the fifths before its D.
  // The wide saws darken underneath the whole F#–E–D descent.
  const b = form.breakdown;
  const { sky } = harmonyAt(b);
  const landing = (keys: readonly number[], beats: number, base: number) =>
    keys.map((k, i) => note(k, 0, beats, base - i * 0.012));
  bar(saw, b, landing(sky, 3.6, 0.8), "Sky · landing chord");
  bar(halo, b, landing(sky.slice(2), 1.05, 0.58), "Halo · landing chord");
  bar(body, b, landing(powerChord(b), 2.45, 0.68), "Body · landing chord");
}
