import {
  beatFromWire,
  beatToWire,
  ErrorCode,
  OxitoneError,
  type EntityId,
  type MarkerSpec,
  type ProjectSnapshot,
  type TempoSpan,
  type TimeSignatureSegment,
} from "@oxitone/protocol";
import { resolveBeatDuration, resolveTempoSpan } from "@oxitone/native";
import { ProjectPlayback } from "../engine/playback.js";
import { TempoMap, type TempoCurve, type TempoSegmentInput } from "../timing/tempo-map.js";
import { TimeSignatureMap, type BarBeatPosition } from "../timing/time-signature.js";

export interface Marker {
  id: EntityId;
  name?: string;
  startBeat: number;
}

/** Authoring clocks and markers; serialization retains exact restored rational positions. */
export abstract class ProjectTimeline extends ProjectPlayback {
  private readonly tempos = new TempoMap();
  private readonly signatures = new TimeSignatureMap();
  private readonly markerList: MarkerSpec[] = [];
  abstract touch(): void;
  abstract assertMutable(): void;
  protected abstract claimId(prefix: string): EntityId;
  /** Whether an automation lane replaces the static tempo map. */
  protected abstract hasTempoAutomation(): boolean;

  setTempo(bpm: number, curve?: TempoCurve): this {
    this.assertMutable();
    this.tempos.set(bpm, curve);
    this.touch();
    return this;
  }
  addTempoSegment(segment: TempoSegmentInput): this {
    this.assertMutable();
    this.tempos.add(segment);
    this.touch();
    return this;
  }
  setTempoMap(segments: readonly TempoSegmentInput[]): this {
    this.assertMutable();
    this.tempos.replace(segments);
    this.touch();
    return this;
  }
  /** Elapsed seconds at a beat on the effective tempo, including tempo automation. */
  beatToSeconds(beat: number): number {
    return this.hasTempoAutomation() ? this.tempoSpan(0, beat).endSeconds : this.tempos.beatToSeconds(beat);
  }
  /** Inverse of `beatToSeconds`. */
  secondsToBeat(seconds: number): number {
    return this.hasTempoAutomation() ? this.beatsForSeconds(0, seconds) : this.tempos.secondsToBeat(seconds);
  }
  get tempoMap(): TempoSegmentInput[] {
    return this.tempos.list();
  }
  protected tempoSegments() {
    return this.tempos.toWire();
  }

  setTimeSignature(numerator: number, denominator: number): this {
    this.assertMutable();
    this.signatures.set(numerator, denominator);
    this.touch();
    return this;
  }
  addTimeSignature(segment: TimeSignatureSegment): this {
    this.assertMutable();
    this.signatures.add(segment);
    this.touch();
    return this;
  }
  setTimeSignatureMap(segments: readonly TimeSignatureSegment[]): this {
    this.assertMutable();
    this.signatures.replace(segments);
    this.touch();
    return this;
  }
  get timeSignatureMap(): TimeSignatureSegment[] {
    return this.signatures.list();
  }
  barBeatToBeats(position: BarBeatPosition): number {
    return this.signatures.toBeats(position);
  }
  beatsToBarBeat(beat: number): BarBeatPosition {
    return this.signatures.fromBeats(beat);
  }
  beatsPerBarAt(bar: number): number {
    return this.signatures.beatsPerBarAt(bar);
  }
  /** Effective BPM at a beat, including ramps and tempo automation. */
  tempoAt(beat: number): number {
    return this.hasTempoAutomation() ? this.tempoSpan(beat, beat).startBpm : this.tempos.bpmAt(beat);
  }
  /** Elapsed seconds and tempo range between two beats on the effective tempo. */
  tempoSpan(startBeat: number, endBeat: number): TempoSpan {
    return resolveTempoSpan(this.snapshot(), startBeat, endBeat);
  }
  beatsForSeconds(startBeat: number, seconds: number): number {
    return resolveBeatDuration(this.snapshot(), startBeat, seconds);
  }

  addMarker(name: string, beat: number): Marker {
    this.assertMutable();
    const startBeat = beatToWire(beat);
    const marker = { id: this.claimId("mrk_"), name, startBeat };
    this.markerList.push(marker);
    this.touch();
    return { ...marker, startBeat: beat };
  }
  setMarkers(markers: readonly { name?: string; startBeat: number }[]): this {
    this.assertMutable();
    const next: MarkerSpec[] = markers.map((entry) => {
      const startBeat = beatToWire(entry.startBeat);
      const existing = this.markerList.find(
        (m) =>
          m.startBeat.numerator === startBeat.numerator &&
          m.startBeat.denominator === startBeat.denominator &&
          m.name === entry.name,
      );
      return {
        id: existing ? existing.id : this.claimId("mrk_"),
        startBeat,
        ...(entry.name === undefined ? {} : { name: entry.name }),
      };
    });
    this.markerList.length = 0;
    this.markerList.push(...next);
    this.touch();
    return this;
  }
  get markers(): readonly Marker[] {
    return this.markerList.map((marker) => ({
      id: marker.id,
      startBeat: beatFromWire(marker.startBeat),
      ...(marker.name === undefined ? {} : { name: marker.name }),
    }));
  }
  /** @internal Detached exact wire markers for serialization. */
  markerSpecs(): MarkerSpec[] {
    return structuredClone(this.markerList);
  }

  protected restoreTimeline(snapshot: ProjectSnapshot): void {
    this.tempos.restore(snapshot.tempoMap);
    const first = snapshot.timeSignatureMap[0]!;
    if (first.startBar !== 1)
      throw new OxitoneError(ErrorCode.InvalidProject, "time signature map must start at bar 1");
    this.signatures.set(first.numerator, first.denominator);
    for (const segment of snapshot.timeSignatureMap.slice(1)) this.signatures.add(segment);
    this.markerList.push(...structuredClone(snapshot.markers));
  }
}
