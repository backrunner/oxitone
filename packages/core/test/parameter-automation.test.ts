import { expect, it } from "vitest";
import { Project } from "../src/index.js";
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
  for (const invalid of [
    { ...edit, target: { ...edit.target, slot: 1 } },
    { ...edit, target: { ...edit.target, pluginId: "oxitone.reverb" } },
    { ...edit, target: { ...edit.target, kind: "busInsert" as const } },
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
