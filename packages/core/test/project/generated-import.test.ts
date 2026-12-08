import { expect, it } from "vitest";
import type { GeneratedAudioImport, GeneratedSampleDescriptor } from "@oxitone/protocol";
import { Project } from "../../src/index.js";

function makeSample(
  suffix: string,
  musicalLengthBeats?: { numerator: number; denominator: number },
): GeneratedSampleDescriptor {
  return {
    assetUri: `assets/samples/${suffix}.wav`,
    sha256: suffix.padEnd(64, "0").slice(0, 64),
    format: "wav",
    sampleRate: 48000,
    channels: 2,
    frames: "96000",
    ...(musicalLengthBeats ? { musicalLengthBeats } : {}),
  };
}

it("places single generated audio takes across stretch, repitch, and off sync modes", () => {
  const project = new Project();
  project.addTrack("Pad");

  const stretchEdit: GeneratedAudioImport = {
    kind: "audioTake",
    track: 0,
    startBeat: 4,
    durationBeats: 8,
    tempoSync: "stretch",
    sample: makeSample("a", { numerator: 8, denominator: 1 }),
  };
  expect(project.importGenerated(stretchEdit)).toBe(project);
  project.importGenerated({
    kind: "audioTake",
    name: "Lead",
    startBeat: 12,
    durationBeats: 4,
    tempoSync: "repitch",
    sample: makeSample("b"),
  });
  project.importGenerated({
    kind: "audioTake",
    name: "OneShot",
    startBeat: 16,
    tempoSync: "off",
    sample: makeSample("c"),
  });

  const snapshot = project.snapshot();
  expect(snapshot.tracks).toHaveLength(3);
  expect(snapshot.samples).toHaveLength(3);
  expect(snapshot.sampleClips).toHaveLength(3);
  const byUri = new Map(snapshot.samples.map((s) => [s.id, s.assetUri]));
  const clipsByUri = new Map(snapshot.sampleClips.map((c) => [byUri.get(c.sampleId), c]));
  expect(clipsByUri.get("assets/samples/a.wav")).toMatchObject({
    tempoSync: "stretch",
    startBeat: { numerator: 4, denominator: 1 },
    durationBeats: { numerator: 8, denominator: 1 },
  });
  expect(clipsByUri.get("assets/samples/b.wav")).toMatchObject({ tempoSync: "repitch" });
  expect(clipsByUri.get("assets/samples/c.wav")).toMatchObject({ tempoSync: "off" });
  expect(Project.fromSnapshot(snapshot).snapshot()).toEqual(snapshot);
});

it("imports aligned multi-track stems and non-destructively mutes the source clip", () => {
  const project = new Project();
  project.importGenerated({
    kind: "audioTake",
    name: "Suno Mix",
    startBeat: 8,
    durationBeats: 16,
    tempoSync: "stretch",
    sample: makeSample("1", { numerator: 16, denominator: 1 }),
  });

  project.importGenerated({
    kind: "audioStems",
    startBeat: 8,
    durationBeats: 16,
    tempoSync: "stretch",
    muteSourceClip: { sample: 0, clip: 0 },
    stems: [
      { name: "Drums", sample: makeSample("2", { numerator: 16, denominator: 1 }), gain: 0.9, pan: -0.1 },
      { name: "Bass", sample: makeSample("3", { numerator: 16, denominator: 1 }) },
      { name: "Vocals", sample: makeSample("4", { numerator: 16, denominator: 1 }), pan: 0.15 },
    ],
  });

  const snapshot = project.snapshot();
  expect(snapshot.tracks).toHaveLength(4);
  expect(snapshot.sampleClips).toHaveLength(4);
  expect(project.sampleClips[0]!.enabled).toBe(false);
  expect(project.sampleClips.slice(1).map((c) => [c.track.name, c.startBeat, c.durationBeats, c.enabled])).toEqual([
    ["Drums", 8, 16, true],
    ["Bass", 8, 16, true],
    ["Vocals", 8, 16, true],
  ]);
  expect(Project.fromSnapshot(snapshot).snapshot()).toEqual(snapshot);
});

it("rolls back completely on invalid target track, local track tempo, or mismatched muteSourceClip", () => {
  const project = new Project();
  const localTempoTrack = project.addTrack("Local");
  localTempoTrack.tempo = 105;
  project.importGenerated({
    kind: "audioTake",
    name: "Mix",
    startBeat: 0,
    tempoSync: "off",
    sample: makeSample("5"),
  });
  const before = project.snapshot();

  expect(() =>
    project.importGenerated({
      kind: "audioTake",
      track: 99,
      startBeat: 0,
      tempoSync: "off",
      sample: makeSample("6"),
    }),
  ).toThrow();
  expect(project.snapshot()).toEqual(before);

  expect(() =>
    project.importGenerated({
      kind: "audioTake",
      track: 0,
      startBeat: 0,
      tempoSync: "off",
      sample: makeSample("7"),
    }),
  ).toThrow(/project tempo/);
  expect(project.snapshot()).toEqual(before);

  expect(() =>
    project.importGenerated({
      kind: "audioStems",
      startBeat: 0,
      tempoSync: "off",
      muteSourceClip: { sample: 0, clip: 5 },
      stems: [{ name: "Drums", sample: makeSample("8") }],
    }),
  ).toThrow();
  expect(project.snapshot()).toEqual(before);
});
