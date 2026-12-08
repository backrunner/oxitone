import { describe, expect, it } from "vitest";
import { createEngine, dispose, getPluginInfo } from "@oxitone/native";
import { effectParameterSchemas, effectPluginIds, ErrorCode, type EffectKind } from "@oxitone/protocol";
import { convolver, createAutomationNamespace, effect, Pattern, Project } from "../../src/index.js";

describe("electronic effect authoring and native contracts", () => {
  it("validates physical parameters and detaches caller options", () => {
    const parameters = { cutoffHz: 1400, driveDb: 12 };
    const ref = effect("nonlinearFilter", parameters, { mix: 0.3 });
    parameters.cutoffHz = 20;
    expect(ref).toMatchObject({ pluginId: "oxitone.nonlinear-filter", parameters: { cutoffHz: 1400 }, mix: 0.3 });
    expect(() => effect("nonlinearFilter", { mode: 1.5 })).toThrow();
    expect(() => effect("pitchShifter", { semitones: 25 })).toThrow();
    expect(() => effect("limiter", { ceilingDb: NaN })).toThrow();
    expect(() => effect("tape", {}, { mix: 2 })).toThrow();
    expect(convolver("smp_room").resources).toEqual({ impulse: "smp_room" });
    expect(effect("limiter", { ceilingDb: undefined })).toEqual({
      pluginId: "oxitone.limiter",
      pluginVersion: "1.0.0",
      parameters: {},
    });
    expect(effect("filter", { mode: 4, slope: 1, cutoffHz: 900 })).toMatchObject({
      pluginId: "oxitone.filter",
      parameters: { mode: 4, slope: 1, cutoffHz: 900 },
    });
    expect(effect("chorus", { feedback: -0.4, width: 1.5 })).toMatchObject({
      pluginId: "oxitone.chorus",
      parameters: { feedback: -0.4, width: 1.5 },
    });
    expect(effect("autoPan", { rateBeats: 0.5, stereoPhase: 0.5 })).toMatchObject({
      pluginId: "oxitone.auto-pan",
      parameters: { rateBeats: 0.5, stereoPhase: 0.5 },
    });
    expect(effect("compressor", { rateBeats: 0.5, lfoDepth: 0.8, lfoShape: 0, lfoPhase: 0.25 })).toMatchObject({
      pluginId: "oxitone.compressor",
      parameters: { rateBeats: 0.5, lfoDepth: 0.8, lfoShape: 0, lfoPhase: 0.25 },
    });
    expect(
      effect("limiter", {
        ceilingDb: -1,
        sidechainGainDb: 6,
        sidechainHighpassHz: 120,
        rateBeats: 1,
        lfoDepth: 0.6,
        lfoShape: 1,
        lfoPhase: 0,
      }),
    ).toMatchObject({
      pluginId: "oxitone.limiter",
      parameters: {
        ceilingDb: -1,
        sidechainGainDb: 6,
        sidechainHighpassHz: 120,
        rateBeats: 1,
        lfoDepth: 0.6,
        lfoShape: 1,
        lfoPhase: 0,
      },
    });
    expect(() => (effect as (kind: string, parameters: Record<string, unknown>) => unknown)("limit", {})).toThrow();
    expect(() => effect("filter", { mode: 5 })).toThrow();
    expect(() => effect("chorus", { feedback: 0.95 })).toThrow();
    expect(() => effect("balance", { channelMode: 5 })).toThrow();
    expect(effect("stereoImager", { lowHz: 140, highHz: 3200, lowWidth: 0.5, stereoize: 0.4 })).toMatchObject({
      pluginId: "oxitone.stereo-imager",
    });
    expect(effect("dynamicEq", { "band2.freqHz": 500, "band2.dynDb": -6, "band2.thresholdDb": -18 })).toMatchObject({
      pluginId: "oxitone.dynamic-eq",
    });
    expect(effect("multibandTransient", { lowAttackDb: 4, highSustainDb: -3, clip: 1 })).toMatchObject({
      pluginId: "oxitone.multiband-transient",
    });
    expect(effect("spectralBalancer", { profile: 1, mode: 1, amount: 0.6, delta: 0 })).toMatchObject({
      pluginId: "oxitone.spectral-balancer",
    });
    expect(effect("busCompressor", { ratio: 2.5, autoRelease: 1, parallelMix: 0.7 })).toMatchObject({
      pluginId: "oxitone.bus-compressor",
    });
    expect(effect("warmth", { character: 1, driveDb: 8, bodyDb: 2.5, silk: -0.3 })).toMatchObject({
      pluginId: "oxitone.warmth",
    });
    expect(effect("bassEnhancer", { frequencyHz: 110, harmonics: 0.5, subAmount: 0.3 })).toMatchObject({
      pluginId: "oxitone.bass-enhancer",
    });
    expect(effect("bassContour", { crossoverHz: 160, punch: 0.4, boostDb: 3, cutDb: 2 })).toMatchObject({
      pluginId: "oxitone.bass-contour",
    });
    expect(effect("exciter", { highHz: 3500, highDriveDb: 12, highAmount: 0.4 })).toMatchObject({
      pluginId: "oxitone.exciter",
    });
    expect(effect("tape", { speed: 0, headBumpDb: 3, bias: 0.2, hfComp: 0.3 })).toMatchObject({
      pluginId: "oxitone.tape",
    });
    expect(
      effect("isolator", { lowHz: 200, highHz: 3000, lowKill: 1, highpassHz: 40, lowpassHz: 16000 }),
    ).toMatchObject({
      pluginId: "oxitone.isolator",
    });
    expect(effect("chorus", { voices: 1, highpassHz: 120, lowpassHz: 10000 })).toMatchObject({
      pluginId: "oxitone.chorus",
    });
    expect(effect("bitcrush", { driveDb: 6, mode: 1, lowpassHz: 6000 })).toMatchObject({
      pluginId: "oxitone.bitcrush",
    });
    expect(effect("delay", { stereoOffset: 0.125, saturation: 0.4, modRateHz: 1.5, modDepth: 0.3 })).toMatchObject({
      pluginId: "oxitone.delay",
    });
    expect(effect("gate", { sidechainHpHz: 250, sidechainLpHz: 6000, flip: 1, listen: 0 })).toMatchObject({
      pluginId: "oxitone.gate",
    });
    expect(effect("pitchShifter", { mode: 1, sourceHz: 440, targetHz: 432 })).toMatchObject({
      pluginId: "oxitone.pitch-shifter",
    });
    expect(effect("pitchShifter", { mode: 2, shiftHz: -150 })).toMatchObject({
      pluginId: "oxitone.pitch-shifter",
    });
    expect(() => effect("pitchShifter", { mode: 3 })).toThrow();
    expect(() => effect("isolator", { lowKill: 2 })).toThrow();
    expect(() => effect("spectralBalancer", { profile: 3 })).toThrow();
    expect(() => effect("warmth", { character: 3 })).toThrow();
    expect(() => effect("tape", { crosstalk: 0.3 })).toThrow();
  });

  it("keeps every typed parameter and range in agreement with the native descriptor", () => {
    const engine = createEngine({ audioBackend: "simulated" });
    try {
      for (const kind of Object.keys(effectPluginIds) as EffectKind[]) {
        const descriptor = getPluginInfo(engine, effectPluginIds[kind], "1.0.0");
        const schema = effectParameterSchemas[kind];
        expect(Object.keys(schema.shape).sort()).toEqual(descriptor.parameters.map((p) => p.id).sort());
        for (const spec of descriptor.parameters) {
          for (const value of [spec.min, spec.default, spec.max])
            expect(schema.safeParse({ [spec.id]: value }).success, `${kind}.${spec.id}=${value}`).toBe(true);
          for (const value of [spec.min - 1, spec.max + 1, NaN, Infinity])
            expect(schema.safeParse({ [spec.id]: value }).success).toBe(false);
        }
        expect(schema.safeParse({ unknown: 1 }).success).toBe(false);
      }
    } finally {
      dispose(engine);
    }
  });

  it("compiles every processor with insert mix and parameter automation through the native facade", async () => {
    const project = new Project({ seed: 19 });
    const channel = project.addChannel();
    project
      .addTrack()
      .use(channel)
      .add(new Pattern({ lengthBeats: 1, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.5 }] }))
      .at({ bar: 1 });
    try {
      for (const kind of Object.keys(effectPluginIds) as EffectKind[]) {
        channel.effectChain = [effect(kind, {}, { mix: 0.5 })];
        await project.compile({ audioBackend: "simulated" });
      }
      channel.effectChain = [effect("nonlinearFilter", { cutoffHz: 400 })];
      const lane = channel.automate(
        "insert.0.parameter.cutoffHz",
        createAutomationNamespace().sine({ periodBeats: 1 }),
      );
      await project.compile({ audioBackend: "simulated" });
      expect(() => {
        channel.effectChain = [convolver("smp_missing")];
      }).toThrowError(expect.objectContaining({ code: ErrorCode.EditScopeConflict }));
      project.removeAutomationLane(lane);

      const keyBus = project.addMixerChannel({ name: "Key", masterSendRatio: 0 });
      const targetBus = project.addMixerChannel({
        name: "Target",
        inserts: [
          effect("limiter", { ceilingDb: -6, sidechainGainDb: 6, rateBeats: 0.5, lfoDepth: 0.75 }),
          effect("dynamicEq", { "band2.dynDb": -6, "band2.thresholdDb": -20 }),
          effect("busCompressor", { thresholdDb: -18, ratio: 4 }),
        ],
      });
      keyBus.send(targetBus, { sidechain: true });
      await project.compile({ audioBackend: "simulated" });

      channel.effectChain = [convolver("smp_missing")];
      await expect(project.compile({ audioBackend: "simulated" })).rejects.toMatchObject({
        code: ErrorCode.InvalidProject,
      });
    } finally {
      await project.session?.dispose();
    }
  }, 120000);
});
