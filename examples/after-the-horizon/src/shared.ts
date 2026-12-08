import { Pattern, createAutomationNamespace, type Project, type Track } from "@oxitone/core";

export type Hit = { pitch: number; start: number; duration: number; velocity: number };
export type Section = readonly [name: string, startBar: number];
export const automation = createAutomationNamespace();
/** Automation values are normalized. Logarithmic parameters map 0…1 onto min…max by ratio. */
export const logScale = (value: number, min: number, max: number) => Math.log(value / min) / Math.log(max / min);
/** Position of a frequency on every 20 Hz…20 kHz cutoff. */
export const hz = (frequency: number) => logScale(frequency, 20, 20000);
export const note = (pitch: number, start: number, duration = 0.2, velocity = 0.7): Hit => ({
  pitch,
  start,
  duration,
  velocity,
});
export function phrase(track: Track, index: number, bars: number, notes: Hit[], name: string): void {
  if (notes.length)
    track
      .add(new Pattern({ id: `pat_${track.id}_${index}`, name, lengthBeats: bars * 4, notes }))
      .at({ bar: index + 1 });
}

export function bar(track: Track, index: number, notes: Hit[], name: string): void {
  phrase(track, index, 1, notes, name);
}
export function sections(project: Project, markers: readonly Section[]): void {
  for (const [name, start] of markers) project.addMarker(name, start * 4);
}
