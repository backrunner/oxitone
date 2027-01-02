export { Project } from "./project/project.js";
export { PluginConfig, pluginConfig } from "./plugins/plugin-config.js";
export { plugin, instrumentPlugin, effectPlugin } from "./plugins/plugin-ref.js";
export type { OxitonePluginTypes, PluginCallOptions } from "./plugins/plugin-ref.js";
export { PluginInstance, InstanceParameter } from "./plugins/plugin-instance.js";
export { orderEffects } from "./channels/effect-order.js";
export type { PluginUiManifest, PluginUiControl } from "@oxitone/protocol";
export {
  createPluginPreset,
  createChannelPreset,
  validatePreset,
  applyPreset,
  presetInstrument,
  presetEffect,
} from "./presets/preset.js";
export type {
  Preset,
  ChannelPreset,
  InstrumentPreset,
  EffectPreset,
  PresetMetadata,
  PresetRuntimeOptions,
} from "./presets/preset.js";
export { savePreset, loadPreset } from "#preset-files";
export type { LoadedPreset } from "./presets/files.js";
export type { Marker, ProjectOptions } from "./project/project.js";
export type { MixdownTrackOptions, ProjectCompileOptions } from "./engine/playback.js";
export { Session } from "./engine/session.js";
export type { TransportPosition, LoopRegion } from "./engine/session.js";
export { Track, SampleClipDraft } from "./arrangement/track.js";
export { PatternClip, PatternClipDraft } from "./arrangement/pattern-clip.js";
export { Pattern } from "./patterns/pattern.js";
export type { PatternOptions } from "./patterns/pattern.js";
export type { SourceEvent, NoteOrigin } from "./source/types.js";
export type { NoteEdit, NoteSelector, PatternSourceDocument } from "@oxitone/protocol";
export type { NoteInput } from "./notes/note.js";
export { Channel, DEFAULT_INSTRUMENT } from "./channels/channel.js";
export type { ChannelOptions } from "./channels/channel.js";
export { MixerChannel } from "./channels/mixer-channel.js";
export type { MixerChannelOptions, SendOptions } from "./channels/mixer-channel.js";
export { Sample } from "./arrangement/sample.js";
export type { SampleOptions } from "./arrangement/sample.js";
export { SampleClip } from "./arrangement/sample-clip.js";
export type { SampleClipOptions } from "./arrangement/sample-clip.js";
export { wavetable } from "./instruments/wavetable/instrument.js";
export { sampler, slicer } from "./instruments/sampling/sampler.js";
export { additive } from "./instruments/additive/instrument.js";
export type { AdditiveOptions } from "./instruments/additive/instrument.js";
export { noise, whiteNoise } from "./instruments/noise/instrument.js";
export type { NoiseColor, NoiseOptions } from "./instruments/noise/instrument.js";
export {
  WAVETABLE_PRESET_IDS,
  listWavetablePresets,
  listWavetablePresetPackages,
  selectWavetablePresetPackage,
  wavetablePreset,
  createWavetableChannelPreset,
} from "./instruments/wavetable/presets.js";
export {
  WAVETABLE_ROLES,
  type WavetableSound,
  type WavetableRole,
  type WavetablePackageId,
  type WavetablePresetPackage,
  type WavetablePresetFilter,
} from "./instruments/wavetable/packages.js";
export { wavetablePresetEffects } from "./instruments/wavetable/effects.js";
export type { WavetableGenre, SynthPresetSummary } from "./instruments/preset-summary.js";
export type { WavetablePresetId } from "./instruments/wavetable/preset-types.js";
export {
  ADDITIVE_PRESET_IDS,
  listAdditivePresets,
  additivePreset,
  additivePresetEffects,
  createAdditiveChannelPreset,
} from "./instruments/additive/presets.js";
export type { AdditivePresetId } from "./instruments/additive/presets.js";
export {
  NOISE_PRESET_IDS,
  listNoisePresets,
  noisePreset,
  noisePresetEffects,
  createNoiseChannelPreset,
} from "./instruments/noise/presets.js";
export type { NoisePresetId } from "./instruments/noise/presets.js";
export { wavetableBanks, noiseColors, drumPadRoles } from "@oxitone/protocol";
export { multisampler } from "./instruments/sampling/multisampler.js";
export type { SampleRegion, MultisamplerOptions } from "./instruments/sampling/multisampler.js";
export { drumkit } from "./instruments/sampling/drumkit.js";
export type { DrumPadRegion, DrumPadRole, DrumkitOptions } from "./instruments/sampling/drumkit.js";
export { softPiano, grandPiano } from "./instruments/sampling/piano.js";
export type { PianoBank, PianoSample } from "./instruments/sampling/piano.js";
export type {
  EnvelopeOptions,
  OscillatorOptions,
  WavetableBank,
  WavetableOptions,
  SamplerOptions,
} from "@oxitone/protocol";
export type { SlicePosition, SliceOptions, SlicerOptions } from "./instruments/sampling/sampler.js";
export { chord } from "./notes/chord.js";
export type { ChordOptions, ChordQuality, ChordVoicing } from "./notes/chord.js";
export { arp } from "./notes/arp.js";
export type { ArpOptions, ArpOrder, ArpVelocityCurve } from "./notes/arp.js";
export { IdGenerator, ID_PREFIXES } from "./ids.js";
export { TempoMap } from "./timing/tempo-map.js";
export type { TempoCurve, TempoSegmentInput } from "./timing/tempo-map.js";
export { TimeSignatureMap } from "./timing/time-signature.js";
export type { BarBeatPosition } from "./timing/time-signature.js";
export { loadProject, saveProject } from "#project-files";
export type { LoadedProject, SaveProjectOptions } from "./project/files.js";
export {
  AutomationSource,
  AUTOMATION_MAX_DEPTH,
  AUTOMATION_MAX_NODES,
  validateAutomationSpec,
} from "./automation/source.js";
export { createAutomationNamespace } from "./automation/namespace.js";
export type { AutomationNamespace, AutomationPointInput, GateOptions, WaveOptions } from "./automation/namespace.js";
export { AutomationLane } from "./automation/lane.js";
export { Vst3AutomationRecorder } from "./engine/vst3-recording.js";
export type { Vst3RecordingOptions, Vst3RecordingHost } from "./engine/vst3-recording.js";
export type { Vst3AutomationTake } from "./automation/recording-take.js";
export type { Vst3RecordedSpan } from "./automation/recording-source.js";
export { AutomationClip } from "./automation/clip.js";
export type {
  AutomationCombine,
  AutomationLaneOptions,
  AutomationLaneTarget,
  AutomationLoopInput,
} from "./automation/lane.js";
export { effect, convolver } from "./channels/effects.js";
export type { EffectOptions } from "./channels/effects.js";
export type {
  EffectKind,
  EffectParameters,
  InstrumentRef,
  EffectRef,
  InsertRouting,
  Vst3InstanceTarget,
  Vst3InstanceInventory,
  Vst3InstanceResult,
  Vst3ControlCommand,
  Vst3EditPage,
  Vst3EditPosition,
  Vst3ParameterEdit,
  ProjectEdit,
  ParameterAutomationEdit,
  ParameterAutomationTarget,
  ProjectAudioImport,
  GeneratedAudioImport,
  GeneratedSampleDescriptor,
  GeneratedStemPlacement,
  ArrangementEdit,
  ChanceOptions,
  WaveKind,
  Curve,
  CurveKind,
  AudioExportFormat,
  ResampleQuality,
  RenderFormatTarget,
  RenderFileReport,
  RenderOptions,
  TrackMixdown,
  TrackTap,
  InspectAudioOptions,
  AudioAnalysis,
  AudioInspection,
  AudioTap,
  RenderReport,
} from "@oxitone/protocol";
