import { expect, it } from "vitest";
import { Project } from "../../src/index.js";
import type { ParameterAutomationEdit } from "@oxitone/protocol";

const delay = { pluginId: "oxitone.delay", pluginVersion: "1.0.0", parameters: {}, mix: 0.35 };
function fixture() {
  const project = new Project();
  const channel = project.addChannel({ effectChain: [delay] });
  const edit: ParameterAutomationEdit = {
    target: { kind: "channelInsert", index: 0, slot: 0, pluginId: delay.pluginId, pluginVersion: "1.0.0" },
    scope: "effectHost",
    parameter: "mix",
    value: 0.35,
    startBeat: 0,
    durationBeats: 8,
    trackName: "Delay mix",
  };
  return { project, channel, edit };
}

it("binds the insert's host mix to one flat Playlist clip on a new Track", () => {
  const { project, channel, edit } = fixture();
  const before = project.snapshot();
  expect(project.automateParameter(edit)).toBe(project);
  const snapshot = project.snapshot();
  expect(snapshot.channels).toEqual(before.channels);
  expect(snapshot.tracks.map((track) => track.name)).toEqual(["Delay mix"]);
  const lane = snapshot.automation[0]!;
  expect(lane.target).toEqual({ entityId: channel.effectInstances[0]!.id, parameterId: "mix", scope: "effectHost" });
  expect(lane).toMatchObject({ playback: "playlist", combine: "replace", priority: 1 });
  expect(lane.source).toMatchObject({
    kind: "curve",
    points: [
      { beat: { numerator: 0, denominator: 1 }, value: 0.35 },
      { beat: { numerator: 8, denominator: 1 }, value: 0.35 },
    ],
  });
  expect(snapshot.automationClips).toMatchObject([
    { laneId: lane.id, trackId: snapshot.tracks[0]!.id, durationBeats: { numerator: 8, denominator: 1 } },
  ]);
  expect(Project.fromSnapshot(snapshot).snapshot()).toEqual(snapshot);
});

it("rejects stale targets and unrepresentable clips before mutation", () => {
  const { project, edit } = fixture();
  const before = project.snapshot();
  const insertTarget = {
    kind: "channelInsert" as const,
    index: 0,
    slot: 0,
    pluginId: delay.pluginId,
    pluginVersion: "1.0.0",
  };
  for (const invalid of [
    { ...edit, target: { ...insertTarget, slot: 1 } },
    { ...edit, target: { ...insertTarget, pluginId: "oxitone.reverb" } },
    { ...edit, target: { ...insertTarget, kind: "busInsert" as const } },
    { ...edit, value: 1.5 },
    { ...edit, durationBeats: 0 },
    { ...edit, trackName: " " },
  ]) {
    expect(() => project.automateParameter(invalid)).toThrow();
    expect(project.snapshot()).toEqual(before);
  }
});

it("joins an existing solo group so the new clip stays audible", () => {
  const { project, edit } = fixture();
  project.addTrack("Lead").solo = true;
  project.automateParameter(edit);
  expect(project.tracks[1]!.solo).toBe(true);
});

it("automates plugin parameters, binary/discrete step enums, host bypass, and instruments uniformly", () => {
  const project = new Project();
  const channel = project.addChannel({
    effectChain: [
      { pluginId: "oxitone.pitch-shifter", pluginVersion: "1.0.0", parameters: {} },
      { pluginId: "oxitone.isolator", pluginVersion: "1.0.0", parameters: {} },
    ],
  });
  const bus = project.addMixerChannel({
    name: "MasterBus",
    inserts: [{ pluginId: "oxitone.bus-compressor", pluginVersion: "1.0.0", parameters: {} }],
  });

  project.automateParameter({
    target: { kind: "channelInsert", index: 0, slot: 0, pluginId: "oxitone.pitch-shifter", pluginVersion: "1.0.0" },
    scope: "plugin",
    parameter: "mode",
    value: 0.5,
    interpolation: "step",
    startBeat: 0,
    durationBeats: 8,
    trackName: "Pitch Mode",
  });
  project.automateParameter({
    target: { kind: "channelInsert", index: 0, slot: 1, pluginId: "oxitone.isolator", pluginVersion: "1.0.0" },
    scope: "effectHost",
    parameter: "bypass",
    value: 1,
    interpolation: "step",
    startBeat: 0,
    durationBeats: 4,
    trackName: "Isolator Bypass",
  });
  project.automateParameter({
    target: { kind: "busInsert", index: 1, slot: 0, pluginId: "oxitone.bus-compressor", pluginVersion: "1.0.0" },
    scope: "plugin",
    parameter: "ratio",
    value: 0.6,
    startBeat: 0,
    durationBeats: 8,
    trackName: "Bus Ratio",
  });
  project.automateParameter({
    target: { kind: "instrument", index: 0, pluginId: "oxitone.wavetable", pluginVersion: "1.0.0" },
    scope: "plugin",
    parameter: "oscA.wavetable",
    value: 0.25,
    interpolation: "step",
    startBeat: 0,
    durationBeats: 8,
    trackName: "Osc A Wave",
  });

  const snapshot = project.snapshot();
  expect(snapshot.automation).toHaveLength(4);
  expect(snapshot.automation[0]!.target).toEqual({
    entityId: channel.effectInstances[0]!.id,
    parameterId: "mode",
    scope: "plugin",
  });
  expect(snapshot.automation[0]!.source).toMatchObject({ kind: "curve", interpolation: "step" });
  expect(snapshot.automation[1]!.target).toEqual({
    entityId: channel.effectInstances[1]!.id,
    parameterId: "bypass",
    scope: "effectHost",
  });
  expect(snapshot.automation[2]!.target).toEqual({
    entityId: bus.effectInstances[0]!.id,
    parameterId: "ratio",
    scope: "plugin",
  });
  expect(snapshot.automation[3]!.target).toEqual({
    entityId: channel.instrumentInstance.id,
    parameterId: "oscA.wavetable",
    scope: "plugin",
  });
  expect(Project.fromSnapshot(snapshot).snapshot()).toEqual(snapshot);

  // Instrument does not accept effectHost scope, and effectHost accepts only mix/bypass.
  expect(() =>
    project.automateParameter({
      target: { kind: "instrument", index: 0, pluginId: "oxitone.wavetable", pluginVersion: "1.0.0" },
      scope: "effectHost",
      parameter: "mix",
      value: 0.5,
      startBeat: 0,
      durationBeats: 4,
      trackName: "Bad",
    }),
  ).toThrow();
  expect(() =>
    project.automateParameter({
      target: { kind: "channelInsert", index: 0, slot: 0, pluginId: "oxitone.pitch-shifter", pluginVersion: "1.0.0" },
      scope: "effectHost",
      parameter: "semitones",
      value: 0.5,
      startBeat: 0,
      durationBeats: 4,
      trackName: "Bad",
    }),
  ).toThrow();
});
