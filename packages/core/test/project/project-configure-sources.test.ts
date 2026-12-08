import { describe, expect, it } from "vitest";
import { chord, createAutomationNamespace, effect, Pattern, Project, wavetable } from "../../src/index.js";

describe("Project.configure source fallback operations", () => {
  it("updates instrument and effect parameters/host in place while preserving instanceId and automation", () => {
    const project = new Project({ seed: 7 });
    const channel = project.addChannel({
      name: "Lead",
      instrument: wavetable({ level: 0.5 }),
      effectChain: [effect("delay", { feedback: 0.3 }, { mix: 0.4 })],
    });
    const instId = channel.instrumentInstance.id;
    const fx = channel.effectInstances[0]!;
    const automation = createAutomationNamespace();
    const lane = fx.param("feedback").automate(automation.constant(0.5));
    project.master.inserts = [effect("eq", { "band2.freqHz": 300, "band2.gainDb": -1.5 })];
    const masterFxId = project.master.effectInstances[0]!.id;

    project
      .configure({ kind: "pluginParameters", owner: "channel", index: 0, parameters: { level: 0.8 } })
      .configure({
        kind: "pluginParameters",
        owner: "channel",
        index: 0,
        slot: 0,
        parameters: { feedback: 0.6 },
        host: { mix: 0.25, bypass: true },
      })
      .configure({
        kind: "pluginParameters",
        owner: "bus",
        index: 0,
        slot: 0,
        parameters: { "band2.gainDb": 2 },
      });

    const snapshot = project.snapshot();
    expect(snapshot.channels[0]!.instrument).toMatchObject({ instanceId: instId, parameters: { level: 0.8 } });
    expect(snapshot.channels[0]!.effectChain[0]).toMatchObject({
      instanceId: fx.id,
      parameters: { feedback: 0.6 },
      mix: 0.25,
      bypass: true,
    });
    expect(snapshot.automation.find((item) => item.id === lane.id)?.target.entityId).toBe(fx.id);
    expect(snapshot.mixerChannels[0]!.inserts[0]).toMatchObject({
      instanceId: masterFxId,
      parameters: { "band2.freqHz": 300, "band2.gainDb": 2 },
    });

    expect(() =>
      project.configure({ kind: "pluginParameters", owner: "channel", index: 0, host: { mix: 0.5 } }),
    ).toThrow();
    expect(() =>
      project.configure({ kind: "pluginParameters", owner: "bus", index: 0, parameters: { cutoffHz: 500 } }),
    ).toThrow();
  });

  it("edits leaf patterns in place, extends composite containers, and isolates a single clip on shared patterns", () => {
    const project = new Project({ seed: 9 });
    const lead = project.addChannel({ name: "Lead" });
    const track = project.addTrack("Main").use(lead);
    const shared = chord(60, "major");
    const clipA = track.pattern(shared).at({ bar: 1 });
    const clipB = track.pattern(shared).at({ bar: 2 });

    project.configure({
      kind: "patternNotes",
      index: 0,
      clip: 0,
      operations: [{ select: { degree: 1 }, set: { pitch: 61 } }],
    });
    expect(clipA.pattern.id).not.toBe(clipB.pattern.id);
    expect(clipA.pattern.notes[0]!.pitch).toBe(61);
    expect(clipB.pattern.notes[0]!.pitch).toBe(60);

    project.configure({
      kind: "patternLiteral",
      index: 0,
      lengthBeats: 8,
      notes: [{ pitch: 72, start: 0, duration: 4, velocity: 0.8 }],
    });
    expect(clipB.pattern.lengthBeats).toBe(8);
    expect(clipB.pattern.notes.map((n) => n.pitch)).toEqual([72]);

    const partLead = new Pattern({ lengthBeats: 4, notes: [{ pitch: 64, start: 0, duration: 1, velocity: 0.7 }] });
    const composite = new Pattern({ lengthBeats: 4, parts: [{ channelId: lead.id, pattern: partLead }] });
    track.pattern(composite).at({ bar: 4 });
    const leafIdx = project.patterns.findIndex((p) => p.id === partLead.id);
    project.configure({
      kind: "patternNotes",
      index: leafIdx,
      operations: [{ insert: { pitch: 67, start: 5, duration: 1, velocity: 0.7 } }],
      lengthBeats: 6,
    });
    const updatedComposite = project.patterns.find((p) => p.id === composite.id)!;
    expect(updatedComposite.lengthBeats).toBe(6);
  });

  it("preserves musical origins on probabilistic note edits and updates automation ranges in place", () => {
    const project = new Project({ seed: 11 });
    const channel = project.addChannel({ name: "Synth" });
    const track = project.addTrack("Prob").use(channel);
    const probPattern = new Pattern({
      lengthBeats: 4,
      notes: [
        { pitch: 60, start: 0, duration: 1, velocity: 0.7, chance: 0.5 },
        { pitch: 64, start: 2, duration: 1, velocity: 0.7, chance: 0.5 },
      ],
    });
    track.pattern(probPattern).at({ bar: 1 });
    const beforeOrigin = project.snapshot().patterns[0]!.notes[1]!.originKey;
    expect(beforeOrigin).toBeTruthy();

    project.configure({
      kind: "patternNotes",
      index: 0,
      operations: [{ select: { at: { start: 0, pitch: 60 } }, set: { pitch: 62 } }],
    });
    const afterNotes = project.snapshot().patterns[0]!.notes;
    expect(afterNotes[0]!.pitch).toBe(62);
    // Sibling probabilistic note keeps its exact musical origin key.
    expect(afterNotes[1]!.originKey).toBe(beforeOrigin);

    const automation = createAutomationNamespace();
    const lane = channel.automate("level", automation.line(0.2, 0.8, 8));
    project.configure({
      kind: "automationRange",
      index: 0,
      edit: {
        start: 2,
        end: 4,
        points: [
          { beat: 0, value: 0.1 },
          { beat: 2, value: 0.9 },
        ],
      },
    });
    const updated = project.snapshot().automation.find((item) => item.id === lane.id)!;
    expect(updated.source.kind).toBe("replaceRange");
  });
});
