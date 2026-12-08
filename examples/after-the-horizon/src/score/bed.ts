import type { Track } from "@oxitone/core";
import { form } from "./form.js";
import { harmonyAt } from "./harmony.js";
import { note, phrase, type Hit } from "../shared.js";

/** Let each inner voice breathe only when its note changes. Three clips straddle section markers. */
export function writeInnerVoices(track: Track) {
  const boundaries = [2, 8, 16, 24, 32, 38, 42, 48, 54, 58, 64, 72, 80, 88, 94, 98, 104, 110, form.end];
  for (let i = 1; i < boundaries.length; i++) {
    const first = boundaries[i - 1]!,
      end = boundaries[i]!;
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
