import { beatFromWire, type ProjectSnapshot } from "@oxitone/protocol";

/** Clips of one track in bar order. Note times are beats from the start of the clip. */
export function score(s: ProjectSnapshot, name: string) {
  const track = s.tracks.find((t) => t.name === name);
  if (!track) throw new Error(`No track named ${name}`);
  return s.patternClips
    .filter((c) => c.trackId === track.id)
    .map((c) => ({
      bar: beatFromWire(c.startBeat) / 4,
      notes: s.patterns
        .find((p) => p.id === c.patternId)!
        .notes.map((n) => ({
          pitch: n.pitch,
          start: beatFromWire(n.start),
          duration: beatFromWire(n.duration),
          velocity: n.velocity,
        })),
    }))
    .sort((a, b) => a.bar - b.bar);
}

/** Every note of one track on the song timeline. `t` is the absolute beat of the onset. */
export function events(s: ProjectSnapshot, name: string) {
  return score(s, name)
    .flatMap((c) => c.notes.map((n) => ({ ...n, t: c.bar * 4 + n.start })))
    .sort((a, b) => a.t - b.t);
}

type Point = { beat: number; value: number };
type Curve = { interpolation: string; points: Point[] };

/**
 * Every curve inside the automation lane bound to one parameter of a named mixer bus or instrument channel, in beats.
 * A lane written as `scale(multiply(a, b), 0.5)` returns `a` and `b` with their unscaled values.
 */
export function laneCurves(s: ProjectSnapshot, busName: string, parameterId: string): Curve[] {
  const bus = s.mixerChannels.find((m) => m.name === busName) ?? s.channels.find((c) => c.name === busName);
  if (!bus) throw new Error(`No bus or channel named ${busName}`);
  const lane = s.automation.find((a) => a.target.entityId === bus.id && a.target.parameterId === parameterId);
  if (!lane) throw new Error(`${busName} has no ${parameterId} lane`);
  const curves: Curve[] = [];
  const visit = (node: unknown) => {
    if (typeof node !== "object" || node === null) return;
    const source = node as Record<string, unknown>;
    if (source.kind === "curve") {
      const points = source.points as { beat: Parameters<typeof beatFromWire>[0]; value: number }[];
      curves.push({
        interpolation: String(source.interpolation),
        points: points.map((p) => ({ beat: beatFromWire(p.beat), value: p.value })),
      });
    } else for (const key of ["input", "left", "right"]) visit(source[key]);
  };
  visit(lane.source);
  return curves;
}

/** Read a straight-line curve at any beat. */
export function at(points: readonly Point[], beat: number): number {
  // Automation points are ordered. Seek to the first point strictly after
  // the hit so an onset exactly on a breakpoint retains its written value.
  let next = 0,
    end = points.length;
  while (next < end) {
    const mid = Math.floor((next + end) / 2);
    if (points[mid]!.beat <= beat) next = mid + 1;
    else end = mid;
  }
  if (next === 0) return points[0]!.value;
  if (next === points.length) return points.at(-1)!.value;
  const a = points[next - 1]!,
    b = points[next]!;
  return a.value + ((b.value - a.value) * (beat - a.beat)) / (b.beat - a.beat);
}

/** The single straight-line curve of a lane as a function of the beat, without any outer scaling. */
export function lane(s: ProjectSnapshot, busName: string, parameterId: string) {
  const curves = laneCurves(s, busName, parameterId).filter((c) => c.interpolation === "linear");
  if (curves.length !== 1) throw new Error(`${busName} ${parameterId} has ${curves.length} straight-line curves`);
  return (beat: number) => at(curves[0]!.points, beat);
}
