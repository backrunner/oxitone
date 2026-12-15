type Note = { start: number; pitch: number; duration: number; velocity: number };
type Line = [step: number, pitch: number, length?: number][];

// Sixteenths within each bar. The second phrase trades the melody between pulse widths.
const melody: Line[] = [
  [
    [0, 72, 2],
    [3, 76],
    [4, 79, 3],
    [8, 81, 2],
    [10, 79],
    [12, 76, 2],
    [15, 74],
  ],
  [
    [0, 72, 3],
    [4, 69, 2],
    [7, 72],
    [8, 76, 4],
    [13, 72],
    [14, 76],
  ],
  [
    [0, 77, 3],
    [3, 76],
    [4, 72, 2],
    [7, 69],
    [8, 72, 2],
    [11, 77],
    [12, 81, 3],
  ],
  [
    [0, 79, 2],
    [3, 74],
    [4, 71, 2],
    [6, 74, 2],
    [8, 79, 4],
  ],
  [
    [0, 84, 2],
    [3, 79],
    [4, 76, 2],
    [6, 79],
    [8, 84, 3],
    [12, 83, 2],
    [14, 79],
  ],
  [
    [0, 81, 3],
    [4, 76, 2],
    [7, 72],
    [8, 69, 2],
    [10, 72],
    [12, 76, 3],
  ],
  [
    [0, 77, 2],
    [3, 81],
    [4, 84, 3],
    [8, 81, 2],
    [11, 79],
    [12, 77, 3],
  ],
  [
    [0, 74, 3],
    [4, 71, 2],
    [6, 74, 2],
    [8, 79, 2],
    [10, 83, 2],
    [12, 86, 2],
  ],
  [
    [0, 88, 4],
    [6, 84, 2],
    [8, 81, 4],
    [14, 76, 2],
  ],
  [
    [0, 77, 3],
    [4, 76, 2],
    [7, 72],
    [8, 69, 2],
    [10, 72, 2],
    [12, 77, 3],
  ],
  [
    [0, 79, 2],
    [3, 74],
    [4, 79, 2],
    [6, 81, 2],
    [8, 83, 3],
    [11, 81],
    [12, 79, 2],
    [14, 83, 2],
  ],
  [
    [0, 84, 5],
    [6, 79],
    [7, 76],
    [8, 72, 6],
  ],
];

const part = (): Note[] => [];
export function score() {
  const parts = {
    lead: part(),
    reply: part(),
    bass: part(),
    chords: part(),
    arp: part(),
    kick: part(),
    snare: part(),
    hat: part(),
    fx: part(),
  };
  const roots = [36, 33, 41, 43, 36, 33, 41, 43, 33, 41, 43, 36];
  for (const [bar, root] of roots.entries()) {
    const ending = bar === 11;
    const play = (line: Note[], step: number, pitch: number, length: number, velocity = 0.8) =>
      line.push({ start: bar * 4 + step / 4, pitch, duration: length / 4, velocity });
    for (const [step, pitch, length = 1] of melody[bar]!) {
      const answer = (bar === 5 || bar === 7 || bar === 9) && step >= 7;
      play(answer ? parts.reply : parts.lead, step, pitch, length * 0.86, step % 4 ? 0.69 : 0.84);
      if (bar === 4 || bar === 6) play(parts.reply, step, pitch - 12, length * 0.7, 0.43);
    }
    if (bar === 3 || bar === 7) play(parts.fx, 13, 79, 3, 0.68);
    if (root === 33) {
      play(parts.arp, 0, 57, bar === 8 ? 14 : 7);
    }
    for (const step of ending ? [0, 8] : [2, 6, 10, 14]) {
      if (root === 33 && step < (bar === 8 ? 14 : 7)) continue;
      for (const interval of [0, root === 33 ? 3 : 4, 7]) {
        play(parts.chords, step, root + 24 + interval, ending ? 5 : 1.4, step === 10 ? 0.68 : 0.56);
      }
    }
    for (const step of ending ? [0, 6, 8] : [0, 3, 6, 8, 11, 14]) {
      const pitch = root + (step === 3 || step === 11 ? 12 : step === 6 ? 7 : 0);
      play(parts.bass, step, pitch, ending && step === 8 ? 6 : step % 4 ? 1.65 : 2.65, 0.88);
    }
    if (bar === 0) continue;
    for (const step of ending ? [0, 8] : [0, 6, 8, ...(bar % 2 ? [11] : [])]) {
      play(parts.kick, step, 36, 2.4, step % 8 ? 0.7 : 0.95);
    }
    if (ending) continue;
    for (const step of bar === 10 ? [4, 10, 12, 14, 15] : [4, 12]) {
      play(parts.snare, step, 52, 1.9, step % 4 ? 0.52 : 0.87);
    }
    for (let step = 0; step < 16; step += 2) {
      play(parts.hat, step, 84, 0.8, step % 4 ? 0.81 : 0.45);
    }
  }
  return parts;
}
