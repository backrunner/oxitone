import type { NoteInput } from "oxitone";

export function score(): Record<"keys" | "bass" | "drums" | "radio" | "crush", NoteInput[]> {
  const keys: NoteInput[] = [];
  const bass: NoteInput[] = [];
  const drums: NoteInput[] = [];
  const radio: NoteInput[] = [];
  const crush: NoteInput[] = [];

  // Dm9 -> G13 -> Cmaj9 -> A7(b13) across two four-bar cycles (32 beats at 88 BPM).
  const progression = [
    { root: 38, chord: [62, 65, 69, 72, 76] },
    { root: 43, chord: [59, 62, 65, 69, 76] },
    { root: 36, chord: [60, 64, 67, 71, 74] },
    { root: 33, chord: [57, 61, 64, 69, 73] },
  ];

  for (let bar = 0; bar < 8; bar++) {
    const base = bar * 4;
    const harmony = progression[bar % 4]!;

    // Rolled felt electric-piano voicings with gentle human timing stagger.
    harmony.chord.forEach((pitch, idx) => {
      keys.push({
        pitch,
        start: base + idx * 0.035,
        duration: 2.35,
        velocity: 0.56 + (idx === 4 ? 0.1 : 0),
      });
      keys.push({
        pitch,
        start: base + 2.5 + idx * 0.03,
        duration: 1.25,
        velocity: 0.44,
      });
    });

    // Warm triode bassline anchored in the fundamental octave.
    bass.push(
      { pitch: harmony.root, start: base, duration: 1.35, velocity: 0.82 },
      { pitch: harmony.root + 7, start: base + 1.5, duration: 0.75, velocity: 0.64 },
      { pitch: harmony.root, start: base + 2.5, duration: 1.1, velocity: 0.76 },
      { pitch: harmony.root + (bar % 2 === 0 ? 5 : -2), start: base + 3.75, duration: 0.22, velocity: 0.58 },
    );

    // Swung boom-bap drum groove entering fully in bar 2.
    if (bar >= 1) {
      for (const k of [0, 1.75, 2.5]) {
        drums.push({ pitch: 36, start: base + k, duration: 0.12, velocity: k === 0 ? 0.92 : 0.76 });
      }
      for (const s of [1, 3]) {
        drums.push({ pitch: 38, start: base + s, duration: 0.12, velocity: 0.82 });
      }
      drums.push({ pitch: 38, start: base + 2.29, duration: 0.08, velocity: 0.26 });
    }
    for (let step = 0; step < 8; step++) {
      const swing = step % 2 === 1 ? 0.06 : 0;
      const open = bar >= 1 && step === 7 && bar % 2 === 1;
      drums.push({
        pitch: open ? 46 : 42,
        start: base + step * 0.5 + swing,
        duration: 0.1,
        velocity: step % 2 === 0 ? 0.62 : 0.44,
      });
    }

    // Distant 1950s tube-radio melody answering the chord changes in bars 3–8.
    if (bar >= 2) {
      const motif: readonly [number, number, number][] =
        bar % 2 === 0
          ? [
              [0.5, harmony.chord[4]!, 0.85],
              [1.5, harmony.chord[3]!, 0.75],
              [2.75, harmony.chord[2]!, 0.95],
            ]
          : [
              [0.75, harmony.chord[3]! + 12, 0.7],
              [1.75, harmony.chord[4]!, 0.8],
              [3.0, harmony.chord[1]! + 12, 0.85],
            ];
      for (const [beat, pitch, duration] of motif) {
        radio.push({ pitch, start: base + beat, duration, velocity: 0.6 });
      }
    }

    // 8-bit arcade bitcrushed turnaround arpeggio at the end of bars 4 and 8.
    if (bar === 3 || bar === 7) {
      [76, 73, 69, 64, 61, 57].forEach((pitch, step) => {
        crush.push({
          pitch,
          start: base + 2.5 + step * 0.25,
          duration: 0.2,
          velocity: 0.66,
        });
      });
    }
  }

  return { keys, bass, drums, radio, crush };
}
