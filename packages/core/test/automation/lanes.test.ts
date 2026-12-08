import { describe, expect, it } from "vitest";
import { automationSourceSchema, ErrorCode, OxitoneError, type AutomationSourceSpec } from "@oxitone/protocol";
import { createAutomationNamespace, Project } from "../../src/index.js";

const automation = createAutomationNamespace();

function codeOf(fn: () => unknown): string {
  try {
    fn();
  } catch (error) {
    expect(OxitoneError.isOxitoneError(error)).toBe(true);
    return (error as OxitoneError).code;
  }
  throw new Error("expected an OxitoneError");
}

describe("lane binding", () => {
  it("addAutomationLane writes snapshot.automation with wire shapes", () => {
    const project = new Project({ seed: 3 });
    const channel = project.addChannel();
    const lane = project.addAutomationLane(
      { entityId: channel.id, parameterId: "level" },
      automation.sine({ periodBeats: 8 }),
      { combine: "add", loop: { startBeat: 4, lengthBeats: 8, count: 2 }, lastBeat: 64 },
    );
    expect(lane.id).toMatch(/^auto_/);
    const snapshot = project.snapshot();
    expect(snapshot.automation).toHaveLength(1);
    expect(snapshot.automation[0]).toEqual({
      id: lane.id,
      target: { entityId: channel.id, parameterId: "level" },
      source: automation.sine({ periodBeats: 8 }).toSpec(),
      combine: "add",
      loop: {
        startBeat: { numerator: 4, denominator: 1 },
        lengthBeats: { numerator: 8, denominator: 1 },
        count: 2,
      },
      lastBeat: { numerator: 64, denominator: 1 },
    });
  });

  it("channel.automate binds the channel entity", () => {
    const project = new Project();
    const channel = project.addChannel();
    const lane = channel.automate("pan", automation.ramp({ periodBeats: 4 }));
    expect(lane.target).toEqual({ entityId: channel.id, parameterId: "pan" });
    expect(project.snapshot().automation[0]?.target.parameterId).toBe("pan");
  });

  it("rejects unknown entities and non-tempo project parameters", () => {
    const project = new Project();
    const source = automation.constant(0.5);
    expect(codeOf(() => project.addAutomationLane({ entityId: "chn_missing", parameterId: "x" }, source))).toBe(
      ErrorCode.AutomationTargetInvalid,
    );
    expect(codeOf(() => project.addAutomationLane({ entityId: project.id, parameterId: "level" }, source))).toBe(
      ErrorCode.AutomationTargetInvalid,
    );
  });

  it("allows exactly one project tempo lane", () => {
    const project = new Project();
    project.addAutomationLane({ entityId: project.id, parameterId: "tempo" }, automation.line(0, 1, 16));
    expect(
      codeOf(() => project.addAutomationLane({ entityId: project.id, parameterId: "tempo" }, automation.constant(0.5))),
    ).toBe(ErrorCode.TempoAutomationConflict);
  });

  it("validates loop options", () => {
    const project = new Project();
    const channel = project.addChannel();
    const source = automation.constant(0.5);
    expect(
      codeOf(() =>
        project.addAutomationLane({ entityId: channel.id, parameterId: "level" }, source, {
          loop: { lengthBeats: 0 },
        }),
      ),
    ).toBe(ErrorCode.InvalidProject);
    expect(
      codeOf(() =>
        project.addAutomationLane({ entityId: channel.id, parameterId: "level" }, source, {
          loop: { lengthBeats: 4, count: 2, lastBeat: 9 },
        }),
      ),
    ).toBe(ErrorCode.InvalidProject);
  });

  it("lane sources round-trip through the protocol schema", () => {
    const nested: AutomationSourceSpec = automation
      .mix(
        automation.map(automation.invert(automation.constant(0.8)), { min: 0.2, max: 0.9 }),
        automation.saw({ periodBeats: 4 }),
        0.25,
      )
      .toSpec();
    expect(automationSourceSchema.parse(nested)).toEqual(nested);
  });
});
