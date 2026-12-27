import type { Track } from "@oxitone/core";
import { form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import { note, phrase, type Hit } from "../shared.js";

/** Keep A and E ringing from Dadd9 into A/C#. Let the cello inherit the sustain in bar 45. */
export function writeBreakPad(track: Track) {
  const first = harmonyAt(form.breakdown);
  const second = harmonyAt(form.breakdown + 2);
  phrase(
    track,
    form.breakdown,
    4,
    [
      note(first.left, 0, 6, 0.65),
      note(57, 0, 14, 0.58),
      note(64, 0.25, 14.25, 0.47),
      note(66, 0.5, 6.5, 0.38),
      note(second.left, 8, 5.5, 0.63),
      note(71, 8.5, 4.25, 0.35),
    ],
    "Mist · Dadd9 to Aadd9/C#",
  );
}

/** Let each inner voice breathe only when its note changes. */
export function writeInnerVoices(track: Track) {
  const boundaries = [2, 8, 16, 24, 32, 38, 42, 48, 54, 58, 64, 72, 88, 96, 102, 106, 112, 118, form.end];
  for (let i = 1; i < boundaries.length; i++) {
    const first = boundaries[i - 1]!,
      end = boundaries[i]!;
    // The cut-up drop has no sustained harmony.
    if (first === form.dropII) continue;
    const notes: Hit[] = [];
    let held = new Map<number, Hit>();
    for (let b = first; b < end; b++) {
      const { inner } = harmonyAt(b);
      const next = new Map<number, Hit>();
      const length = b === form.dropI - 1 || b === form.dropII - 1 ? 2.45 : b === form.end - 1 ? 1.5 : 4;
      for (const key of inner) {
        let voice = held.get(key);
        if (voice) voice.duration += length;
        else {
          voice = note(key, (b - first) * 4, length, key === inner[1] ? 0.68 : 0.62);
          notes.push(voice);
        }
        next.set(key, voice);
      }
      held = next;
    }
    phrase(track, first, end - first, notes, "Inner strings · held common tones");
  }
}
