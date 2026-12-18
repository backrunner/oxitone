/** Two-bar loops for comparing processors, with dedicated maps for drum pads and slices. */
import { visualizers } from "./catalog.mjs";

function drums() {
  const events = [];
  function hits(pitch, beats, velocity) {
    for (const start of beats) events.push([pitch, start, 0.23, velocity]);
  }
  hits(36, [0, 1.5, 2.75, 4, 4.75, 6, 7.5], 0.87);
  hits(38, [1, 3, 5, 7], 0.77);
  hits(38, [2.25, 5.75], 0.32);
  hits(37, [1.75, 4.25], 0.47);
  hits(40, [6.5, 6.75], 0.56);
  hits(47, [0], 0.48);
  for (let i = 1; i < 16; i++) {
    const open = i === 7 || i === 15;
    events.push([open ? 46 : 42, i / 2 + (i % 2) * 0.015, 0.22, i % 2 ? 0.66 : 0.38]);
  }
  return events.sort((a, b) => a[1] - b[1]);
}

function notes(id) {
  if (id === "drumkit") return drums();
  if (id === "slicer") {
    return [0, 1, 2, 3, 4, 5, 6, 7, 0, 1, 0, 3, 4, 5, 2, 1, 0, 3, 5, 7, 4, 1, 6, 7, 0, 3, 2, 2, 4, 4, 6, 1].map(
      (slice, i) => [36 + slice, i * 0.25, 0.25, i % 4 === 0 ? 0.93 : 0.6],
    );
  }
  if (id === "noise") return [[60, 0, 15.5, 0.65]];
  const bass = ["bass-contour", "bass-enhancer"].includes(id);
  const pitches = bass
    ? [38, 45, 50, 48, 45, 41, 45, 48, 34, 41, 46, 53, 43, 50, 45, 41]
    : [50, 57, 62, 65, 69, 72, 67, 62, 46, 53, 60, 65, 70, 65, 60, 57];
  const dynamics = [0.68, 0.36, 0.52, 0.41];
  return pitches.map((pitch, i) => [pitch, i / 2, bass ? 0.44 : 0.72, dynamics[i % 4]]);
}

export function phrase(id) {
  const lines = notes(id).map(
    ([pitch, start, duration, velocity]) =>
      `    { pitch: ${pitch}, start: ${start}, duration: ${duration}, velocity: ${velocity} },`,
  );
  const name = id === "noise" ? "Rise" : id === "drumkit" || id === "slicer" ? "Pocket" : "Glass";
  const loops = visualizers.includes(id) ? 12 : id === "noise" ? 1 : 4;
  return `const pattern = new Pattern({
  name: "${name}",
  lengthBeats: ${id === "noise" ? 16 : 8},
  notes: [
${lines.join("\n")}
  ],
});
project.addTrack("${name}").use(channel).add(pattern).at({ bar: 1 })${loops > 1 ? ".loop(" + loops + ")" : ""};
`;
}
