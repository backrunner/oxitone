/** Pure Oxitone TypeScript authoring completion & diagnostic mapping (host-independent). */
import type { EditorSessionView } from "@oxitone/cli/editor";

export interface CompletionEntry {
  label: string;
  detail: string;
  insertText?: string;
  kind: "method" | "property" | "function" | "class";
}

export interface DiagnosticLocation {
  filePath: string;
  line: number; // 0-based
  column: number; // 0-based
  message: string;
  code: string;
}

const PROJECT_MEMBERS: readonly CompletionEntry[] = [
  {
    label: "addChannel",
    detail: "Create an instrument/audio channel",
    insertText: "addChannel({ name: '$1' })",
    kind: "method",
  },
  { label: "addTrack", detail: "Create an arrangement track", insertText: "addTrack('$1')", kind: "method" },
  {
    label: "addMixerChannel",
    detail: "Create a mixer bus",
    insertText: "addMixerChannel({ name: '$1' })",
    kind: "method",
  },
  {
    label: "addSample",
    detail: "Register a sample asset",
    insertText: "addSample({ assetUri: '$1' })",
    kind: "method",
  },
  {
    label: "addPattern",
    detail: "Create a project-owned leaf pattern",
    insertText: "addPattern({ lengthBeats: $1 })",
    kind: "method",
  },
  { label: "createAutomationClip", detail: "Place an automation clip on a track", kind: "method" },
  { label: "setTempo", detail: "Set global tempo (BPM)", insertText: "setTempo($1)", kind: "method" },
  { label: "setTimeSignature", detail: "Set time signature", insertText: "setTimeSignature(4, 4)", kind: "method" },
  { label: "addMarker", detail: "Add timeline marker", insertText: "addMarker({ bar: $1 }, '$2')", kind: "method" },
  { label: "master", detail: "Master mixer bus", kind: "property" },
  { label: "tracks", detail: "Project tracks in creation order", kind: "property" },
  { label: "channels", detail: "Project channels in creation order", kind: "property" },
  { label: "mixerChannels", detail: "Master followed by user buses", kind: "property" },
];

const TRACK_MEMBERS: readonly CompletionEntry[] = [
  { label: "use", detail: "Assign channel(s) to this track", insertText: "use($1)", kind: "method" },
  {
    label: "pattern",
    detail: "Place a pattern clip on this track",
    insertText: "pattern($1).at({ bar: $2 })",
    kind: "method",
  },
  {
    label: "sample",
    detail: "Place a sample clip on this track",
    insertText: "sample($1, { bar: $2 })",
    kind: "method",
  },
  { label: "setTempo", detail: "Set track-local tempo (BPM)", insertText: "setTempo($1)", kind: "method" },
  { label: "mute", detail: "Track mute state", kind: "property" },
  { label: "solo", detail: "Track solo state", kind: "property" },
];

const CHANNEL_MEMBERS: readonly CompletionEntry[] = [
  {
    label: "automate",
    detail: "Create an automation lane for a channel parameter",
    insertText: "automate('$1', $2)",
    kind: "method",
  },
  {
    label: "addEffect",
    detail: "Append an effect insert to this channel",
    insertText: "addEffect($1)",
    kind: "method",
  },
  { label: "routeTo", detail: "Route this channel to a mixer bus", insertText: "routeTo($1)", kind: "method" },
  { label: "level", detail: "Channel level (0..2)", kind: "property" },
  { label: "pan", detail: "Channel stereo pan (-1..1)", kind: "property" },
  { label: "mute", detail: "Channel mute state", kind: "property" },
  { label: "solo", detail: "Channel solo state", kind: "property" },
];

const BUS_MEMBERS: readonly CompletionEntry[] = [
  { label: "addEffect", detail: "Append an insert effect to this bus", insertText: "addEffect($1)", kind: "method" },
  { label: "sendTo", detail: "Send audio from this bus to another bus", insertText: "sendTo($1, $2)", kind: "method" },
  { label: "level", detail: "Bus fader level (0..2)", kind: "property" },
  { label: "balance", detail: "Bus stereo balance (-1..1)", kind: "property" },
  { label: "masterSend", detail: "Master send ratio (0..1)", kind: "property" },
  { label: "mute", detail: "Bus mute state", kind: "property" },
  { label: "solo", detail: "Bus solo state", kind: "property" },
];

const AUTOMATION_MEMBERS: readonly CompletionEntry[] = [
  { label: "constant", detail: "Constant automation value", insertText: "constant($1)", kind: "function" },
  { label: "line", detail: "Linear ramp between two values", insertText: "line($1, $2, $3)", kind: "function" },
  { label: "curve", detail: "Multi-point automation curve", insertText: "curve([$1])", kind: "function" },
  { label: "sine", detail: "Sine wave LFO source", insertText: "sine($1)", kind: "function" },
  { label: "triangle", detail: "Triangle wave LFO source", insertText: "triangle($1)", kind: "function" },
  { label: "saw", detail: "Sawtooth wave LFO source", insertText: "saw($1)", kind: "function" },
  { label: "square", detail: "Square wave LFO source", insertText: "square($1)", kind: "function" },
  { label: "gate", detail: "Periodic rhythmic gate source", insertText: "gate($1)", kind: "function" },
  {
    label: "chance",
    detail: "Deterministic probabilistic automation source",
    insertText: "chance({ probability: $1, rate: $2 })",
    kind: "function",
  },
];

const TOP_LEVEL_ENTRIES: readonly CompletionEntry[] = [
  { label: "Project", detail: "Oxitone Project authoring root", kind: "class" },
  { label: "Pattern", detail: "Note pattern builder", kind: "class" },
  { label: "createAutomationNamespace", detail: "Create automation curve/LFO builder namespace", kind: "function" },
  { label: "wavetable", detail: "Built-in Wavetable synth descriptor", kind: "function" },
  { label: "additive", detail: "Built-in Additive synth descriptor", kind: "function" },
  { label: "noise", detail: "Built-in Noise synth descriptor", kind: "function" },
  { label: "sampler", detail: "Built-in Sampler instrument descriptor", kind: "function" },
  { label: "slicer", detail: "Built-in Slicer instrument descriptor", kind: "function" },
  { label: "drumkit", detail: "Built-in Drumkit instrument descriptor", kind: "function" },
  { label: "multisampler", detail: "Built-in Multisampler instrument descriptor", kind: "function" },
  { label: "eq", detail: "Built-in Parametric EQ effect", kind: "function" },
  { label: "filter", detail: "Built-in Multimode Filter effect", kind: "function" },
  { label: "compressor", detail: "Built-in Compressor effect", kind: "function" },
  { label: "reverb", detail: "Built-in Reverb effect", kind: "function" },
  { label: "delay", detail: "Built-in Delay effect", kind: "function" },
  { label: "convolver", detail: "Built-in Convolution Reverb effect", kind: "function" },
  { label: "limiter", detail: "Built-in True-Peak Limiter effect", kind: "function" },
  { label: "saturator", detail: "Built-in Saturator effect", kind: "function" },
  { label: "chorus", detail: "Built-in Chorus effect", kind: "function" },
  { label: "phaser", detail: "Built-in Phaser effect", kind: "function" },
  { label: "flanger", detail: "Built-in Flanger effect", kind: "function" },
];

/** Resolve contextual Oxitone completions from the current line prefix before cursor. */
export function completionsForLinePrefix(prefix: string): readonly CompletionEntry[] {
  const member = prefix.match(/([A-Za-z_$][A-Za-z0-9_$]*)\.\s*[A-Za-z0-9_$]*$/);
  if (member) {
    const receiver = member[1]!.toLowerCase();
    if (receiver === "project" || receiver === "p" || receiver === "song") return PROJECT_MEMBERS;
    if (receiver.includes("track") || receiver === "trk") return TRACK_MEMBERS;
    if (receiver.includes("bus") || receiver === "master") return BUS_MEMBERS;
    if (receiver.includes("channel") || receiver === "ch" || receiver === "chn") return CHANNEL_MEMBERS;
    if (receiver === "a" || receiver.startsWith("auto")) return AUTOMATION_MEMBERS;
    return [...PROJECT_MEMBERS, ...CHANNEL_MEMBERS, ...TRACK_MEMBERS, ...BUS_MEMBERS];
  }
  return TOP_LEVEL_ENTRIES;
}

/** Map a Document Service diagnostic payload onto a concrete project file + 0-based position. */
export function mapDocumentDiagnostic(
  diagnostic: NonNullable<EditorSessionView["document"]>["diagnostic"],
  entryPath: string,
  knownFiles: readonly string[],
): DiagnosticLocation | undefined {
  if (!diagnostic) return undefined;
  const location = diagnostic.location;
  let filePath = entryPath,
    line = 0,
    column = 0;
  if (location && knownFiles.includes(location.file)) {
    filePath = location.file;
    line = location.line - 1;
    column = location.column - 1;
  } else if (!location) {
    const match = diagnostic.message.match(/([^\s:(]+\.[cm]?tsx?):(\d+)(?::(\d+))?/);
    if (match) {
      const candidates = knownFiles.filter((f) => f === match[1] || f.endsWith(`/${match[1]}`));
      if (candidates.length === 1) {
        filePath = candidates[0]!;
        line = Math.max(0, Number(match[2]) - 1);
        if (match[3]) column = Math.max(0, Number(match[3]) - 1);
      }
    }
  }
  return {
    filePath,
    line,
    column,
    message: diagnostic.message,
    code: diagnostic.code,
  };
}
