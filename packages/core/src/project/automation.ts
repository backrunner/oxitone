//! Project-owned automation builders; mutations remain on the authoring thread.
import { beatToWire, ErrorCode, ID_PREFIXES, OxitoneError } from "@oxitone/protocol";
import { AutomationLane, type AutomationLaneTarget, type AutomationLaneOptions } from "../automation/lane.js";
import { AutomationClip } from "../automation/clip.js";
import type { AutomationSource } from "../automation/source.js";
import { validateLaneTarget } from "../automation/target.js";
import type { Project } from "./project.js";
import type { Track } from "../arrangement/track.js";

export interface TempoClipCandidate {
  laneId: string;
  exclude?: AutomationClip;
  track?: Track;
  startBeat: number;
  durationBeats: number;
  enabled: boolean;
}
export class ProjectAutomation {
  readonly lanes: AutomationLane[] = [];
  readonly clips: AutomationClip[] = [];
  constructor(
    private readonly project: Project,
    private readonly claimId: (prefix: string) => string,
    private readonly entityIds: () => Set<string>,
  ) {}
  /**
   * Bind an automation source to a target parameter (04-api-contracts.md
   * `AutomationLaneSpec`). The target entity must exist in this project; the
   * project entity itself only exposes `tempo`, and at most one tempo lane is
   * allowed (`TempoAutomationConflict`).
   */
  addAutomationLane(
    target: AutomationLaneTarget,
    source: AutomationSource,
    options: AutomationLaneOptions = {},
  ): AutomationLane {
    this.project.assertMutable();
    const instances = target.scope
      ? [
          ...this.project.channels.flatMap((channel) =>
            target.scope === "effectHost"
              ? [...channel.effectInstances]
              : [channel.instrumentInstance, ...channel.effectInstances],
          ),
          ...this.project.mixerChannels.flatMap((bus) => [...bus.effectInstances]),
        ]
      : [];
    validateLaneTarget(
      this.project.id,
      target.scope ? new Set(instances.map((instance) => instance.id)) : this.entityIds(),
      this.lanes,
      target,
      source,
    );
    const lane = new AutomationLane(this.claimId(ID_PREFIXES.automation), target, source, options);
    if (target.entityId === this.project.masterMixerChannelId) this.project.materializeMaster();
    this.lanes.push(lane);
    this.project.touch();
    return lane;
  }

  /** Automation lanes in creation order. */
  get automationLanes(): readonly AutomationLane[] {
    return [...this.lanes];
  }
  get automationClips(): readonly AutomationClip[] {
    return [...this.clips];
  }
  /** The lane driving Project tempo, if any. */
  get tempoLane(): AutomationLane | undefined {
    return this.lanes.find((l) => l.target.entityId === this.project.id && l.target.parameterId === "tempo");
  }
  /** Reject overlapping enabled Playlist tempo clips on audible tracks (`TempoAutomationConflict`). */
  assertNoTempoClipOverlap(
    candidate?: TempoClipCandidate,
    trackAudibleOverride?: { trackId: string; audible: boolean },
  ): void {
    const lane = this.tempoLane;
    if (!lane || (lane.playback !== "playlist" && candidate?.laneId !== lane.id)) return;
    if (candidate && candidate.laneId !== lane.id) return;
    const isTrackAudible = (trackId: string): boolean => {
      if (trackAudibleOverride && trackAudibleOverride.trackId === trackId) {
        return trackAudibleOverride.audible;
      }
      const track = this.project.tracks.find((t) => t.id === trackId);
      return Boolean(track && track.enabled && !track.mute);
    };
    const spans: Array<[number, number]> = [];
    for (const clip of this.clips) {
      if (clip === candidate?.exclude || clip.laneId !== lane.id || !clip.enabled) continue;
      if (!isTrackAudible(clip.trackId)) continue;
      spans.push([clip.startBeat, clip.startBeat + clip.durationBeats]);
    }
    const candidateAudible = candidate?.track
      ? candidate.track.tempo === undefined && isTrackAudible(candidate.track.id)
      : true;
    if (candidate && candidate.enabled && candidateAudible) {
      spans.push([candidate.startBeat, candidate.startBeat + candidate.durationBeats]);
    }
    spans.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
    for (let i = 1; i < spans.length; i++) {
      if (spans[i - 1]![1] > spans[i]![0]) {
        throw new OxitoneError(
          ErrorCode.TempoAutomationConflict,
          "overlapping Playlist tempo automation clips are not allowed on audible tracks",
        );
      }
    }
  }
  createAutomationClip(lane: AutomationLane, track: Track, startBeat: number, durationBeats?: number): AutomationClip {
    this.project.assertMutable();
    if (!this.lanes.includes(lane) || !this.project.tracks.includes(track)) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip lane and track must belong to this project");
    }
    const duration = durationBeats ?? lane.lastBeat ?? lane.loop?.lengthBeats ?? 4;
    if (
      (lane.target.entityId === this.project.id && lane.target.parameterId !== "tempo") ||
      track.tempo !== undefined ||
      !Number.isFinite(startBeat) ||
      startBeat < 0 ||
      !Number.isFinite(duration) ||
      duration <= 0
    ) {
      throw new OxitoneError(
        ErrorCode.InvalidProject,
        "Automation clips require a valid Playlist lane, project-time Track and positive duration",
      );
    }
    this.assertNoTempoClipOverlap({
      laneId: lane.id,
      track,
      startBeat,
      durationBeats: duration,
      enabled: true,
    });
    const clip = new AutomationClip(this.project, {
      id: this.claimId("acl_"),
      laneId: lane.id,
      trackId: track.id,
      startBeat: beatToWire(startBeat),
      durationBeats: beatToWire(duration),
    });
    lane.usePlaylist();
    this.clips.push(clip);
    this.project.touch();
    return clip;
  }
  removeAutomationClip(clip: AutomationClip): void {
    this.project.assertMutable();
    const index = this.clips.indexOf(clip);
    if (index < 0) throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip belongs to another project");
    this.clips.splice(index, 1);
    this.project.touch();
  }
  removeAutomationLane(lane: AutomationLane): void {
    this.project.assertMutable();
    const index = this.lanes.indexOf(lane);
    if (index < 0)
      throw new OxitoneError(
        ErrorCode.EditTargetMissing,
        "automation lane belongs to another project or has been removed",
      );
    if (this.clips.some((clip) => clip.laneId === lane.id))
      throw new OxitoneError(ErrorCode.InvalidProject, "remove placements before their automation lane");
    this.lanes.splice(index, 1);
    this.project.touch();
  }
  /** Detach a shared clip onto a fresh lane with the edited source without mutating sibling clips. */
  detachAutomationClip(clip: AutomationClip, source: AutomationSource): AutomationLane {
    this.project.assertMutable();
    if (!this.clips.includes(clip)) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip belongs to another project");
    }
    const base = this.lanes.find((lane) => lane.id === clip.laneId);
    if (!base) throw new OxitoneError(ErrorCode.EditTargetMissing, "automation lane no longer exists");
    if (base.target.entityId === this.project.id && base.target.parameterId === "tempo") {
      throw new OxitoneError(
        ErrorCode.EditScopeConflict,
        "tempo automation clips share the project's single tempo lane",
      );
    }
    const spec = base.toSpec();
    const sameTarget = this.lanes.filter(
      (lane) =>
        lane.target.entityId === base.target.entityId &&
        lane.target.parameterId === base.target.parameterId &&
        lane.target.scope === base.target.scope,
    );
    const maxPriority = sameTarget.reduce((max, lane) => Math.max(max, lane.toSpec().priority ?? 0), 0);
    const options: AutomationLaneOptions = {
      playback: "playlist",
      ...(spec.combine !== undefined ? { combine: spec.combine } : {}),
      priority: spec.combine === undefined ? maxPriority + 1 : (spec.priority ?? 0),
      ...(spec.lastBeat === undefined ? {} : { lastBeat: spec.lastBeat.numerator / spec.lastBeat.denominator }),
      ...(spec.loop === undefined
        ? {}
        : {
            loop: {
              lengthBeats: spec.loop.lengthBeats.numerator / spec.loop.lengthBeats.denominator,
              ...(spec.loop.startBeat === undefined
                ? {}
                : { startBeat: spec.loop.startBeat.numerator / spec.loop.startBeat.denominator }),
              ...(spec.loop.count === undefined ? {} : { count: spec.loop.count }),
              ...(spec.loop.lastBeat === undefined
                ? {}
                : { lastBeat: spec.loop.lastBeat.numerator / spec.loop.lastBeat.denominator }),
            },
          }),
    };
    const detached = this.addAutomationLane(base.target, source, options);
    clip.replaceLane(detached.id);
    this.project.touch();
    return detached;
  }
  /** Remove every automation clip placed on a removed track. */
  removeClipsForTrack(trackId: string): void {
    for (let i = this.clips.length - 1; i >= 0; i--) {
      if (this.clips[i]!.trackId === trackId) this.clips.splice(i, 1);
    }
  }
  /** Remove every automation lane (and its clips) targeting any entity in `entityIds`. */
  removeLanesForEntities(entityIds: ReadonlySet<string>): void {
    const removedLaneIds = new Set<string>();
    for (let i = this.lanes.length - 1; i >= 0; i--) {
      const lane = this.lanes[i]!;
      if (entityIds.has(lane.target.entityId)) {
        removedLaneIds.add(lane.id);
        this.lanes.splice(i, 1);
      }
    }
    if (removedLaneIds.size === 0) return;
    for (let i = this.clips.length - 1; i >= 0; i--) {
      if (removedLaneIds.has(this.clips[i]!.laneId)) this.clips.splice(i, 1);
    }
  }
}
