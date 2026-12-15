import {
  modulationSources,
  modulationTargets,
  wavetableBanks,
  wavetableOptionsSchema,
  type InstrumentRef,
  type WavetableOptions,
} from "@oxitone/protocol";
import { parseAuthoring } from "../../authoring-validation.js";
import { copyNumbers, FILTER_TYPES, instrumentRef, LFO_SHAPES, VOICE_MODES } from "../parameters.js";

/** Built-in WavetableSynth. Omitted options retain native descriptor defaults. */
export function wavetable(options: WavetableOptions = {}): InstrumentRef {
  const value = parseAuthoring(wavetableOptionsSchema, options, "wavetable");
  const parameters: Record<string, number> = {};
  const waves = ["sine", "saw", "square", "triangle", "organ", "glass"];
  const frames: Record<string, number[][]> = {};
  const layers: Record<string, object> = {};
  for (const key of ["oscA", "oscB", "oscC"] as const) {
    const { source, warp2, spectralWarp } = value[key] ?? {};
    if (source || warp2 || spectralWarp)
      layers[key] = {
        ...(source && { source }),
        ...(warp2 && { warp2 }),
        ...(spectralWarp && { spectralWarp }),
      };
    const cycles = value[key]?.frames;
    if (cycles) frames[key] = cycles;
    copyNumbers(parameters, key, value[key]);
    const wave = value[key]?.wave;
    if (wave !== undefined) parameters[`${key}.wavetable`] = waves.indexOf(wave);
    if (value[key]?.morphTo !== undefined) parameters[`${key}.morphTo`] = waves.indexOf(value[key]!.morphTo!);
    if (value[key]?.bank !== undefined) parameters[`${key}.bank`] = wavetableBanks.indexOf(value[key]!.bank!);
    if (value[key]?.warpMode !== undefined)
      parameters[`${key}.warpMode`] = ["off", "bend", "asymmetric", "sync"].indexOf(value[key]!.warpMode!);
  }
  copyNumbers(parameters, "amp", value.amp);
  copyNumbers(parameters, "filterEnv", value.filterEnvelope);
  copyNumbers(parameters, "filter", value.filter);
  copyNumbers(parameters, "filter2", value.filter2);
  if (value.filter2?.type !== undefined)
    parameters["filter2.type"] = ["lowpass", "highpass", "bandpass"].indexOf(value.filter2.type);
  if (value.filter2?.routing !== undefined)
    parameters["filter2.routing"] = ["off", "serial", "parallel", "split"].indexOf(value.filter2.routing);
  copyNumbers(parameters, "sub", value.sub);
  if (value.sub?.wave !== undefined)
    parameters["sub.wave"] = ["sine", "triangle", "saw", "square", "pulse", "rounded"].indexOf(value.sub.wave);
  copyNumbers(parameters, "noise", value.noise);
  copyNumbers(parameters, "lfo", value.lfo);
  copyNumbers(parameters, "lfo2", value.lfo2);
  for (const key of ["lfo3", "lfo4"] as const) {
    const curve = value[key];
    if (!curve) continue;
    copyNumbers(parameters, key, curve);
    parameters[`${key}.count`] = curve.points.length;
    parameters[`${key}.mode`] = Number(curve.mode === "oneShot");
    parameters[`${key}.interpolation`] = Number(curve.interpolation === "linear");
    curve.points.forEach((point, index) => {
      parameters[`${key}.point${index + 1}`] = point;
    });
  }
  copyNumbers(parameters, "modEnv", value.modEnvelope);
  if (value.lfo2?.shape !== undefined) parameters["lfo2.shape"] = LFO_SHAPES.indexOf(value.lfo2.shape);
  for (const key of ["fm", "ring"] as const) if (value[key] !== undefined) parameters[key] = value[key];
  value.macros?.forEach((v, i) => {
    parameters[`macro${i + 1}`] = v;
  });
  value.modulation?.forEach((route, i) => {
    parameters[`mod.${i}.source`] = modulationSources.indexOf(route.source);
    parameters[`mod.${i}.target`] = modulationTargets.indexOf(route.target);
    parameters[`mod.${i}.amount`] = route.amount;
    if (route.curve !== undefined) parameters[`mod.${i}.curve`] = route.curve;
  });
  if (value.lfo?.shape !== undefined) parameters["lfo.shape"] = LFO_SHAPES.indexOf(value.lfo.shape);
  if (value.filter?.type !== undefined) parameters["filter.type"] = FILTER_TYPES.indexOf(value.filter.type);
  if (value.mix !== undefined) parameters["osc.mix"] = value.mix;
  if (value.voiceMode !== undefined) parameters.voiceMode = VOICE_MODES.indexOf(value.voiceMode);
  for (const key of ["glide", "level", "pan"] as const) if (value[key] !== undefined) parameters[key] = value[key];
  const instrument = instrumentRef("wavetable", parameters);
  const hasLayers = Object.keys(layers).length > 0;
  if (!Object.keys(frames).length && !value.oversampling && !hasLayers && !value.performance) return instrument;
  return {
    ...instrument,
    state: {
      version: 1,
      oversampling: value.oversampling ?? 1,
      ...frames,
      ...(hasLayers && { layers }),
      ...(value.performance && { performance: value.performance }),
    },
  };
}
