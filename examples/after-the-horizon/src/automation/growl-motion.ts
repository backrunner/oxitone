import type { Channel } from "@oxitone/core";
import type { RackVoice } from "../mix/growl-rack.js";
import type { Mix } from "../mix/mix.js";
import { bends, gestures, type Bend, type Gesture } from "../score/gestures.js";
import { automation, hz } from "../shared.js";

/** A cut on the song clock. */
export interface SpokenCut {
  voice: RackVoice;
  beat: number;
  length: number;
  gesture: Gesture;
  /** Repeat the gesture this often inside the note. */
  pulses: number;
  bend?: Bend;
}

/** Travel of the two post-drive formants of a voice, from a closed to an open vowel. */
const formants: Partial<
  Record<RackVoice, readonly [throat: readonly [number, number], mouth: readonly [number, number]]>
> = {
  maw: [
    [280, 780],
    [820, 2900],
  ],
  razor: [
    [620, 1350],
    [1500, 3900],
  ],
};

type Point = { beat: number; value: number };
/** Hold each value to the edge of the next cut. A step this short is below one 128-frame block. */
const EDGE = 0.004;

function lane(cuts: readonly SpokenCut[], points: (cut: SpokenCut) => Point[], rest: number) {
  const line: Point[] = [{ beat: 0, value: rest }];
  for (const cut of cuts) {
    const own = points(cut);
    line.push({ beat: cut.beat - EDGE, value: line.at(-1)!.value }, ...own);
  }
  return automation.polyline(line);
}

/** Write every syllable of the rack: the vowel, the opening, both formants and the pitch bend. */
export function applyGrowlMotion(mix: Mix, spoken: readonly SpokenCut[]) {
  for (const voice of ["maw", "razor", "chainsaw", "piston", "chip"] as const) {
    const cuts = spoken.filter((cut) => cut.voice === voice).sort((a, b) => a.beat - b.beat);
    if (cuts.length) speak(mix[voice], cuts, formants[voice]);
  }
}

function speak(channel: Channel, cuts: readonly SpokenCut[], mouth: (typeof formants)[RackVoice]) {
  const trace = (pick: (vowel: number, open: number) => number) => (cut: SpokenCut) =>
    Array.from({ length: cut.pulses }, (_, pulse) =>
      gestures[cut.gesture].map(([time, vowel, open]) => ({
        // End a pulse just inside its slot so the next one can start from its own first knot.
        beat: cut.beat + (cut.length * (pulse + time * 0.97)) / cut.pulses,
        value: pick(vowel, open),
      })),
    ).flat();
  channel.automate(
    "macro1",
    lane(
      cuts,
      trace((vowel) => vowel),
      0,
    ),
  );
  channel.automate(
    "macro2",
    lane(
      cuts,
      trace((_, open) => open),
      0,
    ),
  );
  channel.automate(
    "macro3",
    lane(
      cuts,
      (cut) =>
        cut.bend
          ? bends[cut.bend].map(([time, semitones]) => ({
              beat: cut.beat + cut.length * time,
              value: 0.5 + semitones / 24,
            }))
          : [{ beat: cut.beat, value: 0.5 }],
      0.5,
    ),
  );
  if (!mouth) return;
  const slot = channel.effectChain.findIndex((fx) => fx.pluginId === "oxitone.eq");
  for (const [band, [closed, open]] of [
    [2, mouth[0]],
    [3, mouth[1]],
  ] as const)
    channel.automate(
      `insert.${slot}.parameter.band${band}.freqHz`,
      lane(
        cuts,
        trace((vowel) => hz(closed * (open / closed) ** vowel)),
        hz(closed),
      ),
    );
}
