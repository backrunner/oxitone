import { describe, expect, it } from "vitest";
import { ErrorCode } from "@oxitone/protocol";
import { createAutomationNamespace, Pattern, Project } from "../../src/index.js";

const value = (bpm: number) => Math.log(bpm / 20) / Math.log(999 / 20);

describe("Rust effective clock authoring queries", () => {
  it("converts seconds across a tempo step at a nonzero starting beat", () => {
    const project = new Project();
    project.addTempoSegment({ startBeat: 4, bpm: 240 });
    const revision = project.revision;
    expect(project.beatsForSeconds(3, 1)).toBeCloseTo(3, 8);
    expect(project.beatsForSeconds(4, 0)).toBe(0);
    expect(project.revision).toBe(revision);
    for (const seconds of [-1, NaN, Infinity])
      expect(() => project.beatsForSeconds(0, seconds)).toThrowError(
        expect.objectContaining({ code: ErrorCode.InvalidProject }),
      );
  });

  it("fits through tempo lane loops and holds their final value", () => {
    const project = new Project();
    const source = createAutomationNamespace().curve(
      [
        { beat: 0, value: value(120) },
        { beat: 0.5, value: value(240) },
        { beat: 1, value: value(60) },
      ],
      "step",
    );
    project.addAutomationLane({ entityId: project.id, parameterId: "tempo" }, source, {
      loop: { lengthBeats: 1, count: 2 },
    });
    expect(project.beatsForSeconds(0, 0.75)).toBeCloseTo(2, 4);
    expect(project.beatsForSeconds(0, 1.75)).toBeCloseTo(3, 4);
    const sample = project.addSample({
      assetUri: "unread.wav",
      sha256: "00".repeat(32),
      format: "wav",
      sampleRate: 48000,
      channels: 1,
      frames: 84000n,
    });
    const clip = project.addTrack().sample(sample).at({ bar: 1 });
    expect(clip.fitToContent().durationBeats).toBeCloseTo(3, 4);
  });

  it("rejects excessive bake horizons before allocating the grid", () => {
    const project = new Project();
    const a = createAutomationNamespace();
    project.addAutomationLane({ entityId: project.id, parameterId: "tempo" }, a.constant(value(120)));
    expect(() => project.beatsForSeconds(0, 1e20)).toThrowError(
      expect.objectContaining({ code: ErrorCode.TempoMapComplexity }),
    );
  });
});

describe("Project clock helpers under a changing tempo", () => {
  const automated = (...points: [beat: number, bpm: number][]) => {
    const project = new Project();
    const source = createAutomationNamespace().curve(
      points.map(([beat, bpm]) => ({ beat, value: value(bpm) })),
      "step",
    );
    project.addAutomationLane({ entityId: project.id, parameterId: "tempo" }, source);
    return project;
  };

  it("reads beats, seconds and BPM from the tempo lane instead of the static map", () => {
    const project = automated([0, 120], [4, 240]);
    expect(project.beatToSeconds(4)).toBeCloseTo(2, 4);
    expect(project.beatToSeconds(8)).toBeCloseTo(3, 4);
    expect(project.secondsToBeat(3)).toBeCloseTo(8, 3);
    expect(project.tempoAt(2)).toBeCloseTo(120, 6);
    expect(project.tempoAt(4)).toBeCloseTo(240, 6);
    const span = project.tempoSpan(2, 6);
    expect(span.endSeconds - span.startSeconds).toBeCloseTo(1.5, 4);
    expect([span.minBpm, span.maxBpm].map(Math.round)).toEqual([120, 240]);
    expect(() => project.tempoSpan(4, 2)).toThrowError(expect.objectContaining({ code: ErrorCode.InvalidProject }));
  });

  it("follows a Playlist tempo clip and returns to the static map without one", () => {
    const project = new Project();
    project.setTempo(120);
    project.automateParameter({
      target: { kind: "project" },
      scope: "project",
      parameter: "tempo",
      value: value(240),
      interpolation: "step",
      startBeat: 4,
      durationBeats: 4,
      trackName: "Tempo",
    });
    expect(project.beatToSeconds(8)).toBeCloseTo(3, 4);
    for (const clip of project.automationClips) clip.enabled = false;
    expect(project.beatToSeconds(8)).toBeCloseTo(4, 8);
  });

  it("evaluates BPM inside static ramps like the engine", () => {
    for (const [curve, middle] of [
      ["linear", 120],
      ["exponential", Math.sqrt(60 * 180)],
      ["step", 60],
    ] as const) {
      const project = new Project();
      project.setTempoMap([
        { startBeat: 0, bpm: 60, curve },
        { startBeat: 8, bpm: 180 },
      ]);
      expect(project.tempoAt(4)).toBeCloseTo(middle, 9);
      expect(project.tempoAt(8)).toBe(180);
      expect(project.tempoAt(20)).toBe(180);
      const span = project.tempoSpan(4, 8);
      expect(span.startBpm).toBeCloseTo(middle, 9);
      expect(span.startSeconds).toBeCloseTo(project.beatToSeconds(4), 9);
      expect(span.endSeconds).toBeCloseTo(project.beatToSeconds(8), 9);
    }
  });

  it("places clips on a Track with its own tempo at the edited Project beat", () => {
    const project = automated([0, 120], [4, 240]);
    const track = project.addTrack("Own tempo");
    track.tempo = 60;
    const pattern = new Pattern({ name: "p", lengthBeats: 1 });
    track.use(project.addChannel());
    const clip = track.pattern(pattern).at({ bar: 1 });
    // Project beat 8 is three seconds in: local beat 3 at 60 BPM.
    project.arrange({ action: "move", kind: "pattern", resource: 0, clip: 0, track: 0, startBeat: 8 });
    expect(clip.startBeat).toBeCloseTo(3, 3);
  });
});
