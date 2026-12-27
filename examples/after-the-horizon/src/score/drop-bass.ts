import type { Project } from "@oxitone/core";
import type { SpokenCut } from "../automation/growl-motion.js";
import type { RackVoice } from "../mix/growl-rack.js";
import { chorusCuts } from "./chorus-cuts.js";
import type { Cut } from "./cuts.js";
import { cutup } from "./cutup.js";
import { dropPhrases, form } from "./form.js";
import { harmonyAt, rackRoot } from "./harmony.js";
import type { Mix } from "../mix/mix.js";
import { bar, note } from "../shared.js";

const VOICES = ["maw", "razor", "chainsaw", "piston", "chip"] as const;
/** The growls speak an octave above the sub, the scream one higher, the arpeggio on top. */
const REGISTER: Record<RackVoice, number> = { maw: 12, chainsaw: 12, piston: 12, razor: 24, chip: 36 };
const NAMES: Record<RackVoice, string> = {
  maw: "Maw · talking growl",
  razor: "Razor · scream",
  chainsaw: "Chainsaw · tearing saws",
  piston: "Piston · metal stabs",
  chip: "Chip · pulse arpeggio",
};

/** Voices that leave the octave above the sub empty. */
const HOLLOW: ReadonlySet<RackVoice> = new Set(["razor", "chip"]);

/** Join cuts that follow each other within a sixteenth, so the sine does not restart under every edit. */
function weight(cuts: readonly Cut[], end: number): [start: number, length: number][] {
  const spans: [number, number][] = [];
  for (const { start, length } of [...cuts].sort((a, b) => a.start - b.start)) {
    const last = spans.at(-1);
    if (last && start - (last[0] + last[1]) <= 0.25) last[1] = Math.max(last[1], start + length - last[0]);
    else spans.push([start, length]);
  }
  return spans.map(([start, length]) => [start, Math.min(length, end - start)]);
}

/** Writes every bass part of the drops and returns the cuts on the song clock for `growl-motion.ts`. */
export function writeDropBass(p: Project, mix: Mix): SpokenCut[] {
  const sub = p.addTrack("Sub").use(mix.sub);
  const bass = p.addTrack("Bassline · harmonic weight").use(mix.foundation);
  const rack = VOICES.map((voice) => [voice, p.addTrack(NAMES[voice]).use(mix[voice])] as const);
  const spoken: SpokenCut[] = [];

  for (const section of dropPhrases) {
    for (let pos = 0; pos < 8; pos++) {
      const b = section.start + pos;
      const root = harmonyAt(b).bass;
      const stop = section.kind === "climax" && pos === 7;
      const cuts = section.kind === "cutup" ? cutup[b - form.dropII]!.cuts : stop ? [] : chorusCuts(pos);
      for (const [voice, track] of rack) {
        const own = cuts.filter((cut) => cut.voice === voice);
        bar(
          track,
          b,
          own.map((cut) => note(rackRoot(root) + REGISTER[voice] + cut.key, cut.start, cut.length, 1)),
          `Cut-up · ${voice}`,
        );
        for (const { start, length, gesture, pulses, bend } of own)
          spoken.push({ voice, beat: b * 4 + start, length, gesture, pulses, ...(bend && { bend }) });
      }
      if (section.kind === "cutup") {
        const held = weight(
          [...cuts, ...cutup[b - form.dropII]!.stabs.map(([start, length]) => ({ start, length }) as Cut)],
          4,
        );
        bar(
          sub,
          b,
          held.map(([start, length]) => note(rackRoot(root), start, length, 1)),
          "Sub · under the cuts",
        );
        // The scream and the arpeggio have no chest of their own. The saw bassline fills it in.
        bar(
          bass,
          b,
          weight(
            cuts.filter(({ voice }) => HOLLOW.has(voice)),
            4,
          ).map(([start, length]) => note(rackRoot(root) + 12, start, length, 1)),
          "Bassline · body of the high cuts",
        );
        continue;
      }
      if (stop) {
        bar(sub, b, [note(root, 0, 1.94, 0.94)], "Sub · release into the backbeat");
        bar(bass, b, [note(root + 12, 0, 1.27, 0.84), note(root + 19, 1.5, 0.38, 0.71)], "Bassline · final fifth");
        continue;
      }
      // The rack takes over where the bassline rests.
      const until = cuts.length ? cuts[0]!.start - 0.06 : 3.92;
      bar(sub, b, [note(root, 0, 3.92, 0.94)], "Sub · root");
      const push = until > 3.5 ? [note(root + (pos % 4 === 0 ? 19 : 12), 3, 0.86, 0.72)] : [];
      bar(bass, b, [note(root + 12, 0, Math.min(until, 2.84), 0.84), ...push], "Bassline · root and pickup");
    }
  }
  return spoken;
}
