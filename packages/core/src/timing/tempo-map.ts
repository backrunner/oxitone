import { beatToWire, beatFromWire, ErrorCode, OxitoneError, type TempoSegment } from "@oxitone/protocol";

/** Transition curve from one tempo segment to the next. */
export type TempoCurve = "step" | "linear" | "exponential";

/** Authoring input for a single tempo segment. */
export interface TempoSegmentInput {
  startBeat: number;
  bpm: number;
  curve?: TempoCurve;
}

export const DEFAULT_BPM = 120;
export const MIN_BPM = 20;
export const MAX_BPM = 999;

function validateBpm(bpm: number): void {
  if (!Number.isFinite(bpm) || bpm < MIN_BPM || bpm > MAX_BPM) {
    throw new OxitoneError(ErrorCode.TempoRange, `bpm must be a finite number in ${MIN_BPM}..${MAX_BPM}, got ${bpm}`, {
      details: { path: "tempoMap.bpm" },
    });
  }
}

/**
 * Ordered, validated tempo map. The first segment always sits at beat 0 and
 * later segments must have strictly increasing start beats.
 */
export class TempoMap {
  private segments: TempoSegmentInput[] = [{ startBeat: 0, bpm: DEFAULT_BPM }];
  private restoredBeats: TempoSegment["startBeat"][] = [];

  /** Replace the whole map with a single segment at beat 0. */
  set(bpm: number, curve?: TempoCurve): void {
    validateBpm(bpm);
    const segment: TempoSegmentInput = { startBeat: 0, bpm };
    if (curve !== undefined) {
      segment.curve = curve;
    }
    this.segments = [segment];
    this.restoredBeats = [];
  }

  /** Append a segment; `startBeat` must be greater than every existing one. */
  add(segment: TempoSegmentInput): void {
    validateBpm(segment.bpm);
    if (!Number.isFinite(segment.startBeat) || segment.startBeat < 0) {
      throw new OxitoneError(
        ErrorCode.TempoMapOrder,
        `tempo segment startBeat must be finite and >= 0, got ${segment.startBeat}`,
        { details: { path: "tempoMap.startBeat" } },
      );
    }
    const last = this.segments[this.segments.length - 1];
    if (last !== undefined && segment.startBeat <= last.startBeat) {
      throw new OxitoneError(
        ErrorCode.TempoMapOrder,
        `tempo segment startBeat ${segment.startBeat} must be greater than ${last.startBeat}`,
        { details: { path: "tempoMap.startBeat" } },
      );
    }
    const copy: TempoSegmentInput = { startBeat: segment.startBeat, bpm: segment.bpm };
    if (segment.curve !== undefined) {
      copy.curve = segment.curve;
    }
    this.segments.push(copy);
  }

  /** Replace the full map after validating segment order and BPM bounds. */
  replace(segments: readonly TempoSegmentInput[]): void {
    const first = segments[0];
    if (first === undefined || first.startBeat !== 0) {
      throw new OxitoneError(ErrorCode.TempoMapOrder, "tempo map must start at beat zero");
    }
    const backup = this.segments;
    const backupRestored = this.restoredBeats;
    try {
      this.set(first.bpm, first.curve);
      for (const segment of segments.slice(1)) this.add(segment);
    } catch (error) {
      this.segments = backup;
      this.restoredBeats = backupRestored;
      throw error;
    }
  }

  /** Closed-form project beat to elapsed seconds (mirrors crates/transport/src/tempo.rs). */
  beatToSeconds(beat: number): number {
    if (!Number.isFinite(beat) || beat < 0) {
      throw new OxitoneError(ErrorCode.InvalidProject, `beat must be finite and >= 0, got ${beat}`);
    }
    let elapsed = 0;
    for (let i = 0; i < this.segments.length; i++) {
      const seg = this.segments[i]!;
      const next = this.segments[i + 1];
      const end = next?.startBeat ?? Infinity;
      const target = Math.min(beat, end);
      const dx = target - seg.startBeat;
      if (dx > 0) {
        const b0 = seg.bpm;
        const b1 = next?.bpm ?? b0;
        const curve = next ? (seg.curve ?? "step") : "step";
        const length = next ? next.startBeat - seg.startBeat : Infinity;
        if (curve === "step" || b1 === b0) {
          elapsed += (60 * dx) / b0;
        } else if (curve === "linear") {
          const bpm = b0 + ((b1 - b0) * dx) / length;
          elapsed += ((60 * length) / (b1 - b0)) * Math.log(bpm / b0);
        } else {
          const lr = Math.log(b1 / b0);
          const bpm = b0 * Math.exp((dx / length) * lr);
          elapsed += ((60 * length) / (b0 * lr)) * (1 - b0 / bpm);
        }
      }
      if (beat <= end) return elapsed;
    }
    return elapsed;
  }

  /** Closed-form elapsed seconds to project beat (inverse of beatToSeconds). */
  secondsToBeat(seconds: number): number {
    if (!Number.isFinite(seconds) || seconds < 0) {
      throw new OxitoneError(ErrorCode.InvalidProject, `seconds must be finite and >= 0, got ${seconds}`);
    }
    let remaining = seconds;
    for (let i = 0; i < this.segments.length; i++) {
      const seg = this.segments[i]!;
      const next = this.segments[i + 1];
      const b0 = seg.bpm;
      const b1 = next?.bpm ?? b0;
      const curve = next ? (seg.curve ?? "step") : "step";
      const length = next ? next.startBeat - seg.startBeat : Infinity;
      let segSeconds = Infinity;
      if (next !== undefined) {
        if (curve === "step" || b1 === b0) segSeconds = (60 * length) / b0;
        else if (curve === "linear") segSeconds = ((60 * length) / (b1 - b0)) * Math.log(b1 / b0);
        else {
          const lr = Math.log(b1 / b0);
          segSeconds = ((60 * length) / (b0 * lr)) * (1 - b0 / b1);
        }
      }
      if (remaining < segSeconds || next === undefined) {
        if (curve === "step" || b1 === b0) return seg.startBeat + (remaining * b0) / 60;
        if (curve === "linear") {
          const bpm = b0 * Math.exp((remaining * (b1 - b0)) / (60 * length));
          return seg.startBeat + (length * (bpm - b0)) / (b1 - b0);
        }
        const lr = Math.log(b1 / b0);
        const bpm = b0 / (1 - (remaining * b0 * lr) / (60 * length));
        return seg.startBeat + (length * Math.log(bpm / b0)) / lr;
      }
      remaining -= segSeconds;
    }
    return 0;
  }

  /** Tempo at a beat, including positions inside a ramp. */
  bpmAt(beat: number): number {
    const after = this.segments.findIndex((segment) => segment.startBeat > beat);
    const index = after === -1 ? this.segments.length - 1 : Math.max(after - 1, 0);
    const seg = this.segments[index]!;
    const next = this.segments[index + 1];
    if (next === undefined || seg.curve === undefined || seg.curve === "step") return seg.bpm;
    const u = Math.max((beat - seg.startBeat) / (next.startBeat - seg.startBeat), 0);
    return seg.curve === "linear" ? seg.bpm + (next.bpm - seg.bpm) * u : seg.bpm * (next.bpm / seg.bpm) ** u;
  }

  /** Defensive copy of the current segments. */
  list(): TempoSegmentInput[] {
    return this.segments.map((segment) => ({ ...segment }));
  }

  /** @internal Validate the map while preserving exact restored rational positions. */
  restore(segments: TempoSegment[]): void {
    const first = segments[0];
    if (first === undefined || first.startBeat.numerator !== 0) {
      throw new OxitoneError(ErrorCode.TempoMapOrder, "tempo map must start at beat zero");
    }
    this.set(first.bpm, first.curve);
    for (const segment of segments.slice(1))
      this.add({
        startBeat: beatFromWire(segment.startBeat),
        bpm: segment.bpm,
        ...(segment.curve === undefined ? {} : { curve: segment.curve }),
      });
    this.restoredBeats = segments.map((segment) => ({ ...segment.startBeat }));
  }

  /** Wire-form segments with canonicalized beats. */
  toWire(): TempoSegment[] {
    return this.segments.map((segment, index) => {
      const wire: TempoSegment = {
        startBeat: { ...(this.restoredBeats[index] ?? beatToWire(segment.startBeat)) },
        bpm: segment.bpm,
      };
      if (segment.curve !== undefined) {
        wire.curve = segment.curve;
      }
      return wire;
    });
  }
}
