import type { Project } from "@oxitone/core";
import type { createDrumMix } from "../mix/drum-mix.js";
import { fullTurn, halfTurn, undertowFill } from "./drum-fills.js";
import { form, type DropPhrase } from "./form.js";
import { ghostStrokes, handDrums, liftDetail, shakerBar, stickBar, tambourineBar } from "./percussion-score.js";
import { dropBar, dropHats } from "./phrasing.js";
import { bar, note } from "../shared.js";

export function createDrumArrangement(p: Project, d: ReturnType<typeof createDrumMix>) {
  // One track can drive several channels: every kick and backbeat plays all of its layers.
  const kick = p.addTrack("Kick").use(d.kick).use(d.click);
  const snare = p.addTrack("Half-time snare").use(d.snare).use(d.snareTop).use(d.air);
  const clap = p.addTrack("Clap · behind the snare").use(d.clap);
  const hats = p.addTrack("Hats · pocket").use(d.hats);
  const shaker = p.addTrack("Shaker · sixteenths").use(d.shaker);
  const crash = p.addTrack("Crash").use(d.crash);
  const ride = p.addTrack("Ride and crash layer").use(d.ride);
  const toms = p.addTrack("Toms · phrase fills").use(d.toms);
  const ghost = p.addTrack("Snare · ghost strokes").use(d.ghost);
  const stick = p.addTrack("Side stick · between the beats").use(d.stick);
  const tambourine = p.addTrack("Tambourine · two and four").use(d.tambourine);
  const hands = p.addTrack("Bongos and congas · pickups").use(d.hands);
  const roll = p.addTrack("Build · accelerating snare roll").use(d.roll);

  /** The mixer derives every ducking envelope from these two lists. */
  const kickHits: Onset[] = [],
    backbeats: Onset[] = [];
  const kicks = (
    b: number,
    times: readonly number[],
    velocity: (t: number, i: number) => number,
    name: string,
    ducks = true,
  ) => {
    if (ducks) kickHits.push(...times.map((t, i) => ({ beat: b * 4 + t, weight: Math.min(1, velocity(t, i) / 0.86) })));
    bar(
      kick,
      b,
      times.map((t, i) => note(36, t, 0.1, velocity(t, i))),
      name,
    );
  };

  return {
    kickHits,
    backbeats,
    drop(phrase: DropPhrase, pos: number) {
      const b = phrase.start + pos,
        plan = dropBar(phrase, pos);
      // Pickups on an eighth are firmer than those on a sixteenth.
      kicks(b, plan.kicks, (t) => (t === 0 ? 1 : t % 0.5 === 0 ? 0.86 : 0.78), "Kick · downbeat and pickups");
      backbeats.push({ beat: b * 4 + 2, weight: 1 });
      bar(snare, b, [note(38, 2, 0.14, 0.97)], "Snare · beat three");
      const response = phrase.kind === "undertow";
      bar(clap, b, [note(39, response ? 2.043 : 2.028, 0.15, response ? 0.95 : 0.82)], "Clap · behind the snare");
      bar(hats, b, dropHats(phrase, pos, plan), "Hats · offbeat accents");
      if ((phrase.full && b > form.finale) || phrase.kind === "answer")
        bar(shaker, b, shakerBar(plan.turn === "stop" ? 1.8 : plan.turn === "full" ? 2.5 : 4), "Shaker · sixteenths");

      // Use only the recorded cymbal on the two sides of Undertow.
      // Save the doubled crash for the third melodic call, four bars in.
      const singleCrash = b === form.dropII || b === form.finale;
      if (pos === 0 || (response && pos === 4)) {
        const strength = singleCrash ? 0.72 : pos === 0 ? 0.94 : 0.81;
        bar(crash, b, [note(49, 0, 1.5, strength)], "Crash · phrase entry");
      }
      const layer = pos % 4 === 0 && !singleCrash ? [note(49, 0, 1, pos === 0 ? 0.7 : 0.72)] : [];
      if (phrase.full && b >= form.finale + 2 && plan.turn !== "full" && plan.turn !== "stop")
        layer.push(
          ...[0, 1, 2, 3].filter((t) => pos % 4 !== 0 || t > 0).map((t) => note(51, t, 0.4, t === 2 ? 0.5 : 0.64)),
        );
      bar(ride, b, layer, pos % 4 === 0 ? "Crash · electronic layer" : "Ride · final chorus");

      const fill =
        phrase.kind === "undertow"
          ? undertowFill(pos)
          : plan.turn === "full"
            ? fullTurn(phrase.start / 8)
            : plan.turn === "half"
              ? halfTurn(phrase.start / 8)
              : [];
      bar(toms, b, fill, "Toms · phrase turn");
      if (plan.turn === "none") bar(ghost, b, ghostStrokes(pos, plan), "Snare · ghost strokes");
      bar(stick, b, stickBar(phrase, pos, plan), "Side stick · syncopation");
      bar(hands, b, handDrums(phrase, pos, plan), "Hands · pickup into the next bar");
      if (phrase.full || phrase.kind === "answer")
        bar(tambourine, b, tambourineBar(phrase, plan), "Tambourine · two and four");
    },
    build(b: number, pos: number, second: boolean) {
      const last = pos === 15;
      const pulse =
        pos < 8
          ? pos % 2 === 1 && (second || pos >= 4)
            ? [0, 3.5]
            : [0]
          : pos < 12
            ? [0, 1, 2, 3]
            : last
              ? [0, 0.5, 1, 1.5]
              : [0, 0.5, 1, 1.5, 2, 2.5, 3, 3.5];
      // In the rise the kick is a light pulse under the roll. It stays out of the ducking list
      // so the chords can swell instead of pumping at eighth-note speed.
      kicks(
        b,
        pulse,
        (t) => (pos < 8 ? 0.72 : 0.36 + (pos - 8) * 0.02) * (t % 1 ? 0.8 : 1),
        "Build · kick pulse",
        pos < 8,
      );
      if (pos < 8) {
        backbeats.push({ beat: b * 4 + 2, weight: 0.7 });
        bar(snare, b, [note(38, 2, 0.1, 0.62)], "Build · backbeat");
        bar(
          hats,
          b,
          [0.5, 1.5, 2.5, 3.5].map((t, i) => note(42, t + 0.012, 0.07, i % 2 ? 0.4 : 0.54)),
          "Hats · build pocket",
        );
        if (pos === 7) bar(toms, b, halfTurn(1), "Toms · into the roll");
        const detail = liftDetail(pos);
        bar(stick, b, detail.stick, "Side stick · lift");
        bar(ghost, b, detail.ghost, "Snare · ghost stroke");
        return;
      }
      const step = pos < 12 ? 1 : pos < 14 ? 0.5 : 0.25;
      const times = Array.from({ length: (last ? 2 : 4) / step }, (_, i) => i * step);
      // The last bar doubles to thirty-seconds, then leaves beat four empty.
      if (last) times.push(...Array.from({ length: 8 }, (_, i) => 2 + i / 8));
      bar(
        roll,
        b,
        times.map((t) => note(38, t, 0.06, 0.5 + (pos - 8) * 0.04 + (t % 1 === 0 ? 0.14 : 0))),
        "Build · snare subdivisions",
      );
      if (pos >= 12 && !last) bar(shaker, b, shakerBar(), "Shaker · build");
    },
    intro(b: number) {
      const pos = b - 4;
      kicks(b, pos === 3 ? [0, 3.25] : [0], (t) => (t === 0 ? 0.32 + pos * 0.045 : 0.29), "First light · low pulse");
      if (pos >= 1) {
        const ticks = pos === 3 ? [0.5, 1.5, 2.5, 3.5] : [1.5, 3.5];
        bar(
          hats,
          b,
          ticks.map((t, i) => note(42, t + 0.012, 0.07, 0.31 + pos * 0.035 + (i % 2 ? 0 : 0.05))),
          "First light · hat pickup",
        );
      }
      if (pos >= 2) bar(snare, b, [note(38, 2, 0.1, pos === 2 ? 0.26 : 0.35)], "First light · half-time pickup");
    },
    /**
     * The last four bars of the break. The kick returns on the downbeats and the hats on beats two
     * and four, so the pulse is counted from the bar line before the groove comes back.
     */
    bridge(b: number) {
      const pos = b - (form.buildII - 4);
      kicks(b, [0], () => 0.3 + pos * 0.04, "Kick · distant pulse");
      const times = [[], [3], [1, 3], [1, 2, 3, 3.5]][pos]!;
      bar(
        hats,
        b,
        times.map((t, i) => note(42, t, 0.075, 0.34 + pos * 0.03 + (i === times.length - 1 ? 0.05 : 0))),
        "Hats · two and four",
      );
    },
    // Keep the double crash for the bridge. Leave the piano attack clear on the return.
    land(b: number) {
      if (b === form.reprise) {
        kicks(b, [0], () => 0.63, "Afterglow · soft landing");
        return;
      }
      kicks(b, [0], () => 0.95, "Landing · last kick");
      bar(crash, b, [note(49, 0, 2.5, 0.9)], "Crash · landing");
      bar(ride, b, [note(49, 0, 1.5, 0.7)], "Crash · electronic layer");
    },
    /** Trade the backbeat for a rim click, then let the bow carry the final two bars. */
    reprise(b: number) {
      const pos = b - form.reprise;
      if (pos > 0 && pos <= 4) kicks(b, [0], () => 0.55 - pos * 0.05, "Reprise · fading pulse");
      if (pos < 2) bar(snare, b, [note(38, 2, 0.1, 0.46 - pos * 0.06)], "Reprise · backbeat");
      else if (pos < 4) bar(stick, b, [note(37, 2.01, 0.08, pos === 2 ? 0.42 : 0.34)], "Reprise · rim echo");
      if (pos < 4) {
        const v = 0.43 - pos * 0.024;
        bar(hats, b, [note(42, 1.5, 0.06, v - 0.06), note(42, 3.5, 0.06, v)], "Hats · reprise");
      }
    },
  };
}

export type DrumArrangement = ReturnType<typeof createDrumArrangement>;

/** A scored hit in beats. `weight` is 1 for a full-strength hit and scales the ducking it causes. */
export interface Onset {
  beat: number;
  weight: number;
}
