import {
  beatToWire,
  beatFromWire,
  automationLaneSpecSchema,
  ErrorCode,
  OxitoneError,
  type AutomationLaneSpec,
  type EntityId,
  type LoopSpec,
} from "@oxitone/protocol";
import { AutomationSource } from "./source.js";
import { parseAuthoring } from "../authoring-validation.js";

/** Lane target: an automatable entity plus a stable parameter ID. */
export interface AutomationLaneTarget {
  entityId: EntityId;
  parameterId: string;
  scope?: "plugin" | "effectHost" | undefined;
}

export type AutomationCombine = "replace" | "add" | "multiply" | "max";

/** Authoring loop options for an automation lane. */
export interface AutomationLoopInput {
  startBeat?: number;
  lengthBeats: number;
  count?: number;
  lastBeat?: number;
}

/** Options for `project.addAutomationLane(...)`. */
export interface AutomationLaneOptions {
  priority?: number;
  combine?: AutomationCombine;
  playback?: "global" | "playlist";
  loop?: AutomationLoopInput;
  lastBeat?: number;
}

function loopToWire(loop: AutomationLoopInput): LoopSpec {
  if (!Number.isFinite(loop.lengthBeats) || loop.lengthBeats <= 0) {
    throw new OxitoneError(ErrorCode.InvalidProject, `loop lengthBeats must be > 0, got ${loop.lengthBeats}`, {
      details: { path: "automation.loop.lengthBeats" },
    });
  }
  if (loop.count !== undefined && (!Number.isInteger(loop.count) || loop.count < 1)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `loop count must be an integer >= 1`, {
      details: { path: "automation.loop.count" },
    });
  }
  if (loop.count !== undefined && loop.lastBeat !== undefined) {
    throw new OxitoneError(ErrorCode.InvalidProject, "loop count and lastBeat are mutually exclusive", {
      details: { path: "automation.loop" },
    });
  }
  return {
    ...(loop.startBeat !== undefined ? { startBeat: beatToWire(loop.startBeat) } : {}),
    lengthBeats: beatToWire(loop.lengthBeats),
    ...(loop.count !== undefined ? { count: loop.count } : {}),
    ...(loop.lastBeat !== undefined ? { lastBeat: beatToWire(loop.lastBeat) } : {}),
  };
}

/**
 * A bound automation lane: source + target + combine/loop metadata. Created
 * through `project.addAutomationLane(...)` or `channel.automate(...)`.
 */
export class AutomationLane {
  readonly id: EntityId;
  readonly target: AutomationLaneTarget;
  private sourceValue: AutomationSource;
  readonly combine?: AutomationCombine;
  readonly priority?: number;
  readonly loop?: AutomationLoopInput;
  readonly lastBeat?: number;
  private readonly loopSpec?: LoopSpec;
  private restoredSpec?: AutomationLaneSpec;
  private playbackMode: "global" | "playlist" | undefined;
  get source(): AutomationSource {
    return this.sourceValue;
  }
  /** @internal Update lane source via Project.configure without losing lane identity. */
  replaceSource(source: AutomationSource): void {
    this.sourceValue = source;
    delete this.restoredSpec;
  }
  get playback(): "global" | "playlist" {
    return this.playbackMode ?? "global";
  }
  /** @internal Project placement permanently changes the lane timeline. */
  usePlaylist(): void {
    this.playbackMode = "playlist";
  }

  /** @internal Use `project.addAutomationLane(...)` instead. */
  constructor(
    id: EntityId,
    target: AutomationLaneTarget,
    source: AutomationSource,
    options: AutomationLaneOptions = {},
  ) {
    this.id = id;
    this.playbackMode = options.playback;
    this.target = Object.freeze({ ...target });
    this.sourceValue = source;
    if (options.priority !== undefined) {
      if (!Number.isInteger(options.priority) || options.priority < 0 || options.priority > 0xffffffff)
        throw new OxitoneError(ErrorCode.AutomationRange, "automation priority must be a u32");
      this.priority = options.priority;
    }
    if (options.combine !== undefined) {
      this.combine = options.combine;
    }
    if (options.loop !== undefined) {
      this.loopSpec = loopToWire(options.loop);
      this.loop = Object.freeze({ ...options.loop });
    }
    if (options.lastBeat !== undefined) {
      if (!Number.isFinite(options.lastBeat) || options.lastBeat < 0) {
        throw new OxitoneError(ErrorCode.InvalidProject, `lane lastBeat must be >= 0, got ${options.lastBeat}`, {
          details: { path: "automation.lastBeat" },
        });
      }
      this.lastBeat = options.lastBeat;
    }
  }

  /** @internal Retain source trees and rational loop/hold boundaries without evaluation. */
  static fromSpec(input: AutomationLaneSpec): AutomationLane {
    const spec = parseAuthoring(automationLaneSpecSchema, input, "automation");
    const loop = spec.loop;
    const options: AutomationLaneOptions = { ...(spec.playback ? { playback: spec.playback } : {}) };
    if (spec.combine !== undefined) options.combine = spec.combine;
    if (spec.priority !== undefined) options.priority = spec.priority;
    if (spec.lastBeat !== undefined) options.lastBeat = beatFromWire(spec.lastBeat);
    if (loop !== undefined) {
      options.loop = {
        lengthBeats: beatFromWire(loop.lengthBeats),
        ...(loop.startBeat === undefined ? {} : { startBeat: beatFromWire(loop.startBeat) }),
        ...(loop.count === undefined ? {} : { count: loop.count }),
        ...(loop.lastBeat === undefined ? {} : { lastBeat: beatFromWire(loop.lastBeat) }),
      };
    }
    const lane = new AutomationLane(spec.id, spec.target, new AutomationSource(spec.source), options);
    lane.restoredSpec = spec;
    return lane;
  }

  /** Wire form for `ProjectSnapshot.automation`. */
  toSpec(): AutomationLaneSpec {
    if (this.restoredSpec !== undefined)
      return { ...structuredClone(this.restoredSpec), ...(this.playbackMode ? { playback: this.playbackMode } : {}) };
    return {
      id: this.id,
      ...(this.playbackMode ? { playback: this.playbackMode } : {}),
      target: { ...this.target },
      source: this.source.toSpec(),
      ...(this.combine !== undefined ? { combine: this.combine } : {}),
      ...(this.priority !== undefined ? { priority: this.priority } : {}),
      ...(this.loopSpec !== undefined ? { loop: structuredClone(this.loopSpec) } : {}),
      ...(this.lastBeat !== undefined ? { lastBeat: beatToWire(this.lastBeat) } : {}),
    };
  }
}
