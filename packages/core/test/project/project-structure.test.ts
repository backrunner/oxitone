import { describe, expect, it } from "vitest";
import { createAutomationNamespace, Project } from "../../src/index.js";

describe("Project.configure structural, routing, timeline and clip edits", () => {
  it("creates a literal Pattern with ordered, immutable notes and validates the full edit before registering it", () => {
    const project = new Project();
    const beat = { pitch: 42, start: 1, duration: 0.5, velocity: 0.6, tags: ["low"] };
    const root = { ...beat, start: 0, pitch: 40, voice: 2, offVelocity: 0.4 };
    const edit = { kind: "createPattern" as const, lengthBeats: 2, notes: [beat, root] };
    expect(() => project.configure({ ...edit, notes: [beat, { ...root, pitch: 128 }] })).toThrow();
    const withId = { ...root, id: "runtime" };
    expect(() => project.configure({ ...edit, notes: [withId] })).toThrow();
    expect(project.patterns).toHaveLength(0);
    project.configure(edit);
    expect(project.patterns[0]!.notes).toEqual([root, beat]);
    beat.tags[0] = "changed";
    expect(project.patterns[0]!.notes[1]!.tags).toEqual(["low"]);
    expect(project.patterns[0]!.toSource().nodes.map((node) => node.kind)).toEqual(["literal"]);
    expect(project.addPattern({ lengthBeats: 2, notes: [root] }).notes).toHaveLength(1);
    expect(project.addPattern({ lengthBeats: 2 }).notes).toEqual([]);
  });

  it("places a new pattern on an instrument track only on explicit request", () => {
    const project = new Project();
    const base = { kind: "createPattern" as const, lengthBeats: 3, name: "First" };
    const before = project.snapshot();
    expect(() => project.configure({ ...base, placeOnNewTrack: "" })).toThrow();
    expect(project.snapshot()).toEqual(before);
    project.configure(base);
    expect(project.tracks).toHaveLength(0);
    expect(project.channels).toHaveLength(0);
    project.configure({ ...base, placeOnNewTrack: "Keys" });
    const { channels, tracks, patternClips } = project.snapshot();
    expect(channels).toMatchObject([{ name: "Keys", level: 0.5, instrument: { pluginId: "oxitone.wavetable" } }]);
    expect(tracks).toMatchObject([{ name: "Keys", channelIds: [channels[0]!.id] }]);
    expect(patternClips).toMatchObject([
      { trackId: tracks[0]!.id, patternId: project.patterns[1]!.id, startBeat: { numerator: 0, denominator: 1 } },
    ]);
  });

  it("creates, renames, routes and removes tracks, channels, buses, patterns and sends", () => {
    const p = new Project({ sampleRate: 48_000, blockSize: 128 });
    p.configure({ kind: "createBus", name: "Drums" });
    p.configure({ kind: "createBus", name: "Reverb" });
    expect(p.mixerChannels.map((b) => b.name)).toEqual(["Master", "Drums", "Reverb"]);

    p.configure({ kind: "createChannel", name: "Kick", mixerChannelIndex: 1 });
    expect(p.channels[0]!.name).toBe("Kick");
    expect(p.channels[0]!.mixerChannelId).toBe(p.mixerChannels[1]!.id);

    p.configure({ kind: "busSend", index: 1, destinationIndex: 2, ratio: 0.45, preFader: true });
    p.configure({ kind: "busMasterSend", index: 1, ratio: 0.85 });
    expect(p.mixerChannels[1]!.sends).toEqual([{ destinationId: p.mixerChannels[2]!.id, ratio: 0.45, preFader: true }]);
    expect(p.mixerChannels[1]!.masterSendRatio).toBe(0.85);

    p.configure({ kind: "removeBusSend", index: 1, destinationIndex: 2 });
    expect(p.mixerChannels[1]!.sends).toEqual([]);

    p.configure({ kind: "createTrack", name: "Kit", channels: [0], tempo: 96 });
    p.configure({ kind: "createPattern", lengthBeats: 4, name: "Bar 1" });
    expect(p.tracks[0]!.name).toBe("Kit");
    expect(p.tracks[0]!.tempo).toBe(96);
    expect(p.tracks[0]!.channelIds).toEqual([p.channels[0]!.id]);
    expect(p.patterns[0]!.name).toBe("Bar 1");

    p.configure({ kind: "renameTrack", index: 0, name: "Drums Track" });
    p.configure({ kind: "renameChannel", index: 0, name: "Kick Drum" });
    p.configure({ kind: "renameBus", index: 1, name: "Drum Bus" });
    p.configure({ kind: "trackTempo", index: 0, bpm: null });
    p.configure({ kind: "channelRoute", index: 0, mixerChannelIndex: 2, swing: 0.25 });
    expect(p.tracks[0]!.name).toBe("Drums Track");
    expect(p.tracks[0]!.tempo).toBeUndefined();
    expect(p.channels[0]!.name).toBe("Kick Drum");
    expect(p.channels[0]!.mixerChannelId).toBe(p.mixerChannels[2]!.id);
    expect(p.channels[0]!.swing).toBe(0.25);
    expect(p.mixerChannels[1]!.name).toBe("Drum Bus");

    // Removing Reverb reroutes Kick Drum back to Master cleanly.
    p.configure({ kind: "removeBus", index: 2 });
    expect(p.mixerChannels).toHaveLength(2);
    expect(p.channels[0]!.mixerChannelId).toBe(p.masterMixerChannelId);

    p.configure({ kind: "trackChannels", index: 0, channels: [] });
    expect(p.tracks[0]!.channelIds).toEqual([]);
    p.configure({ kind: "removeChannel", index: 0 });
    expect(p.channels).toHaveLength(0);
    p.configure({ kind: "removeTrack", index: 0 });
    expect(p.tracks).toHaveLength(0);
  });

  it("updates tempo maps, time signatures, markers, clip properties, and detaches shared automation clips", () => {
    const p = new Project({ sampleRate: 48_000, blockSize: 128 });
    const ch = p.addChannel({ name: "Lead" });
    const tr = p.addTrack("Lead").use(ch);
    p.configure({ kind: "createPattern", lengthBeats: 4, name: "Motif" });
    p.arrange({ action: "place", kind: "pattern", resource: 0, track: 0, startBeat: 0 });
    p.configure({ kind: "patternClip", clip: 0, transpose: 7, velocityScale: 0.8, loopCount: 2 });
    expect(tr.clips[0]!.transposeSemitones).toBe(7);
    expect(tr.clips[0]!.velocityScaleFactor).toBe(0.8);
    expect(tr.clips[0]!.loopCount).toBe(2);

    p.configure({
      kind: "tempoMap",
      segments: [
        { startBeat: 0, bpm: 120, curve: "linear" },
        { startBeat: 8, bpm: 140 },
      ],
    });
    p.configure({
      kind: "timeSignatureMap",
      segments: [
        { startBar: 1, numerator: 4, denominator: 4 },
        { startBar: 5, numerator: 3, denominator: 4 },
      ],
    });
    p.configure({
      kind: "markers",
      markers: [
        { name: "Intro", startBeat: 0 },
        { name: "Chorus", startBeat: 16 },
      ],
    });
    expect(p.tempoMap).toHaveLength(2);
    expect(p.timeSignatureMap).toHaveLength(2);
    expect(p.markers.map((m) => m.name)).toEqual(["Intro", "Chorus"]);

    const a = createAutomationNamespace();
    const lane = ch.automate("level", a.constant(0.5));
    p.createAutomationClip(lane, tr, 0, 4);
    p.createAutomationClip(lane, tr, 8, 4);
    expect(p.automationLanes).toHaveLength(1);
    p.configure({
      kind: "automationRange",
      index: 0,
      clip: 1,
      edit: {
        start: 0,
        end: 4,
        points: [
          { beat: 0, value: 0.2 },
          { beat: 4, value: 0.9 },
        ],
      },
    });
    expect(p.automationLanes).toHaveLength(2);
    expect(p.automationClips[0]!.laneId).toBe(p.automationLanes[0]!.id);
    expect(p.automationClips[1]!.laneId).toBe(p.automationLanes[1]!.id);
    expect(p.snapshot().automation).toHaveLength(2);
  });
});
