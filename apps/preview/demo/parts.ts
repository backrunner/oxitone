// Time is in beats. Bring the third of each chord forward by a few milliseconds.
const note = (pitch: number, start: number, duration: number, velocity: number) => ({
  pitch, start, duration, velocity,
});
const chords = [
  [50, 57, 60, 65],
  [46, 53, 57, 62],
  [53, 57, 60, 64],
  [48, 55, 62, 64],
];
export const chordBed = chords.flatMap((chord, bar) =>
  chord.map((pitch, i) => note(pitch, bar * 4 + i * 0.011, 3.64, 0.58 - i * 0.038)),
);
export const bassLine = [38, 34, 41, 36].flatMap((root, bar) => [
  note(root, 4 * bar, 1.26, 0.86),
  note(root + 12, 4 * bar + 1.5, 0.28, 0.51),
  note(root + 7, 4 * bar + 2, 0.72, 0.68),
  note(root, 4 * bar + 3, 0.82, 0.74),
]);
export const counterLine = [
  note(65, 0, 1.44, 0.68),
  note(72, 0.5, 0.75, 0.61),
  note(76, 1, 0.66, 0.68),
  note(81, 1.75, 0.68, 0.75),
  note(77, 2.5, 0.34, 0.64),
  note(76, 3, 0.41, 0.56),
  note(67, 4, 1.52, 0.71),
  note(72, 4.5, 0.58, 0.57),
  note(74, 5, 0.69, 0.64),
  note(76, 5.75, 0.48, 0.63),
  note(72, 6.5, 0.76, 0.55),
  note(67, 7.25, 0.45, 0.49),
];
export const ripples = [84, 81, 79, 77, 76, 79, 74, 72].map((pitch, i) =>
  note(pitch, [0.5, 1.25, 1.75, 2.5, 4.5, 5.25, 5.75, 6.5][i]!, 0.32, 0.65 - (i % 4) * 0.072),
);
export const drumHits = (pitch: number, beats: number[]) =>
  beats.map((beat) => note(pitch, beat, 0.46, beat % 1 === 0 ? 0.9 : 0.67));
export const eighths = Array.from({ length: 16 }, (_, i) =>
  note(80, i / 2 + (i % 2) * 0.034, 0.14, i % 2 ? 0.8 : 0.33 + (i % 3) * 0.066),
);
