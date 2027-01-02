import { describe, expect, it } from "vitest";
import { createAutomationNamespace, Pattern, Project } from "../../src/index.js";

describe("Musical-origin seeding and phase-preserving split / trimStart", () => {
  it("emits originKey/sourceSeed for probabilistic notes and preserves sourceOffsetBeats across split and trimStart", () => {
    const p = new Project({ sampleRate: 48_000, blockSize: 128, seed: 42 });
    const ch = p.addChannel({ name: "Synth" });
    const track = p.addTrack("Main").use(ch);
    const pat = new Pattern({
      lengthBeats: 4,
      notes: [
        { pitch: 60, start: 0, duration: 0.5, velocity: 0.8, chance: 0.5 },
        { pitch: 64, start: 1, duration: 0.5, velocity: 0.8, chance: 0.5 },
        { pitch: 67, start: 2, duration: 0.5, velocity: 0.8, chance: 1 },
        { pitch: 72, start: 3, duration: 0.5, velocity: 0.8, chance: 0.5 },
      ],
    });
    track.pattern(pat).at({ bar: 1 }).loop(2).probability(0.8);

    const before = p.snapshot();
    const beforeNotes = before.patterns[0]!.notes;
    expect(beforeNotes[0]!.originKey).toBeTypeOf("string");
    expect(beforeNotes[1]!.originKey).toBeTypeOf("string");
    expect(beforeNotes[2]!.originKey).toBeUndefined();
    expect(beforeNotes[3]!.originKey).toBeTypeOf("string");
    expect(before.patternClips[0]!.sourceSeed).toBe(0);

    // Split at beat 3 -> left [0, 3], right [3, 8] with sourceOffsetBeats = 3 and same sourceSeed.
    p.arrange({ action: "split", kind: "pattern", resource: 0, clip: 0, beat: 3 });
    expect(track.clips).toHaveLength(2);
    expect(track.clips[0]!.durationBeats).toBe(3);
    expect(track.clips[1]!.startBeat).toBe(3);
    expect(track.clips[1]!.durationBeats).toBe(5);
    expect(track.clips[1]!.sourceOffsetBeats).toBe(3);

    const afterSplit = p.snapshot();
    expect(afterSplit.patternClips[0]!.sourceSeed).toBe(0);
    expect(afterSplit.patternClips[1]!.sourceSeed).toBe(0);
    expect(afterSplit.patternClips[1]!.sourceOffsetBeats).toEqual({ numerator: 3, denominator: 1 });

    // trimStart advances sourceOffsetBeats and keeps the right edge fixed.
    p.arrange({ action: "trimStart", kind: "pattern", resource: 0, clip: 1, startBeat: 5, durationBeats: 3 });
    expect(track.clips[1]!.startBeat).toBe(5);
    expect(track.clips[1]!.durationBeats).toBe(3);
    expect(track.clips[1]!.sourceOffsetBeats).toBe(5);

    // Split automation clip preserves curve phase via sourceOffsetBeats.
    const a = createAutomationNamespace();
    const lane = ch.automate("level", a.line(0.1, 0.9, 8));
    p.createAutomationClip(lane, track, 0, 8);
    p.arrange({ action: "split", kind: "automation", resource: 0, clip: 0, beat: 4 });
    expect(p.automationClips).toHaveLength(2);
    expect(p.automationClips[1]!.startBeat).toBe(4);
    expect(p.automationClips[1]!.durationBeats).toBe(4);
    expect(p.automationClips[1]!.sourceOffsetBeats).toBe(4);
    const snapAuto = p.snapshot();
    expect(snapAuto.automationClips?.[1]?.sourceOffsetBeats).toEqual({ numerator: 4, denominator: 1 });
  });

  it("omits originKey and sourceSeed on deterministic clips so deterministic snapshots stay identical", () => {
    const p = new Project({ sampleRate: 48_000, blockSize: 128, seed: 7 });
    const ch = p.addChannel({ name: "Lead" });
    const track = p.addTrack("Main").use(ch);
    const pat = new Pattern({
      lengthBeats: 4,
      notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }],
    });
    track.pattern(pat).at({ bar: 1 });
    const snap = p.snapshot();
    expect(snap.patterns[0]!.notes[0]!.originKey).toBeUndefined();
    expect(snap.patternClips[0]!.sourceSeed).toBeUndefined();
    expect(snap.patternClips[0]!.sourceOffsetBeats).toBeUndefined();
  });

  it("keeps a stretched window at its speed when its left edge returns to the sample start", () => {
    const p = new Project();
    const sample = p.addSample({
      assetUri: "assets/loop.wav",
      sha256: "00".repeat(32),
      format: "wav",
      sampleRate: 48_000,
      channels: 2,
      frames: 96_000,
      musicalLengthBeats: 4,
    });
    const track = p.addTrack("Audio").use(p.addChannel());
    const zero = { numerator: 0, denominator: 1 };
    const window = track
      .sample(sample)
      .at({ bar: 1 }, { durationBeats: 2, tempoSync: "stretch", sourceOffsetBeats: 0 });
    expect(window.toSpec().sourceOffsetBeats).toEqual(zero);
    const trim = { action: "trimStart", kind: "sample", resource: 0 } as const;
    p.arrange({ ...trim, clip: 0, startBeat: 1, durationBeats: 1 });
    expect(window.sourceOffsetBeats).toBe(1);
    p.arrange({ ...trim, clip: 0, startBeat: 0, durationBeats: 2 });
    expect(window.toSpec()).toMatchObject({ sourceOffsetBeats: zero, durationBeats: { numerator: 2 } });
    p.arrange({ action: "duplicate", kind: "sample", resource: 0, clip: 0, track: 0, startBeat: 4 });
    expect(track.sampleClips.at(-1)!.toSpec().sourceOffsetBeats).toEqual(zero);

    // A clip fitted to its duration stays fitted when its edge does not move.
    const fitted = track.sample(sample).at({ bar: 3 }, { durationBeats: 2, tempoSync: "stretch" });
    p.arrange({ ...trim, clip: 2, startBeat: 8, durationBeats: 2 });
    expect(fitted.toSpec().sourceOffsetBeats).toBeUndefined();
    for (const sourceOffsetBeats of [-1, Number.NaN]) {
      expect(() => track.sample(sample).at({ bar: 4 }, { sourceOffsetBeats })).toThrowError(/sourceOffsetBeats/);
    }
  });
});
