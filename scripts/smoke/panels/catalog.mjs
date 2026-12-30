/** Capture identifiers shared by native panel checks and the offline screenshot viewer. */
import assert from "node:assert/strict";

export const effects = [
  "eq",
  "filter",
  "nonlinear-filter",
  "compressor",
  "gate",
  "limiter",
  "clipper",
  "saturator",
  "distortion",
  "multiband",
  "multiband-dynamics",
  "compactor",
  "delay",
  "reverb",
  "convolver",
  "resonator",
  "chorus",
  "flanger",
  "phaser",
  "tape",
  "frequency-shifter",
  "pitch-shifter",
  "bitcrush",
  "spreader",
  "utility",
  "transient-shaper",
  "maximizer",
  "balance",
  "de-esser",
  "auto-pan",
  "exciter",
  "stereo-imager",
  "dynamic-eq",
  "multiband-transient",
  "spectral-balancer",
  "bus-compressor",
  "warmth",
  "bass-enhancer",
  "bass-contour",
  "isolator",
];
export const instruments = ["wavetable", "additive", "noise", "sampler", "multisampler", "drumkit", "slicer"];
export const visualizers = ["spectrum", "oscilloscope", "vectorscope", "spectrogram", "loudness"];

/** Compare against the shipping CLI so an additional device cannot silently skip review. */
export function checkDevices(plugins) {
  const expected = { instrument: instruments, effect: effects, visualizer: visualizers };
  const identifiers = (kind, devices) => devices.map((id) => `${kind}:oxitone.${id}`);
  assert.deepEqual(
    Object.entries(expected)
      .flatMap(([kind, ids]) => identifiers(kind, ids))
      .sort(),
    plugins.map(({ entry }) => `${entry.kind}:${entry.pluginId}`).sort(),
    "Panel coverage must include the entire bundled plugin catalog",
  );
}

// Parameters that must differ between the edited and untouched instance on reopen.
export const graphParameters = {
  oscilloscope: ["triggerLevel"],
  loudness: ["targetLufs"],
  sampler: ["start", "rootKey", "amp.decay", "amp.sustain"],
  drumkit: ["kick.level", "tone"],
  eq: ["band2.freqHz", "band2.gainDb", "band2.q"],
  "dynamic-eq": ["band2.freqHz", "band2.gainDb", "band2.q"],
  noise: ["filter.cutoff", "filter.resonance"],
  filter: ["cutoffHz", "resonance"],
  wavetable: ["amp.decay", "amp.sustain", "amp.release"],
  compressor: ["thresholdDb", "makeupDb", "kneeDb", "attackMs", "releaseMs"],
  delay: ["stereoOffset", "feedback"],
  tape: ["wow", "flutter", "speed"],
  reverb: ["decaySeconds", "damping"],
};
export const panelChanges = {
  wavetable: ["filter2.routing", "filter2.cutoff", "filter2.resonance", "lfo3.point1", "mod.0.source", "mod.0.target"],
  saturator: ["curve", "oversample"],
  clipper: ["mode"],
  "pitch-shifter": ["mode", "targetHz", "shiftHz"],
};

// First entry is the default page. The other entries are checked separately,
// including the number of groups that must be reachable at compact sizes.
export const instrumentPages = {
  wavetable: { sound: 0, shaping: 5, modulation: 7, curves: 2, matrix: 0 },
  additive: { spectrum: 0, modulation: 3 },
  noise: { generator: 0, motion: 2, modulation: 3 },
  drumkit: { kit: 0, tops: 3 },
};

// Independent expectations for actual pointer-driven group selection. One-card
// layouts have no extra navigation. Six taller devices also need it on laptops.
const sections = new Map(
  [
    [
      2,
      [
        "auto-pan",
        "bass-contour",
        "bass-enhancer",
        "bitcrush",
        "compactor",
        "convolver",
        "de-esser",
        "distortion",
        "flanger",
        "maximizer",
        "nonlinear-filter",
        "oscilloscope",
        "phaser",
        "resonator",
        "reverb",
        "spectral-balancer",
        "spectrogram",
        "spectrum",
        "transient-shaper",
        "warmth",
      ],
    ],
    [
      3,
      [
        "additive",
        "balance",
        "bus-compressor",
        "chorus",
        "compressor",
        "delay",
        "exciter",
        "gate",
        "limiter",
        "multiband-dynamics",
        "multisampler",
        "noise",
        "sampler",
        "stereo-imager",
        "tape",
        "wavetable",
      ],
    ],
    [4, ["drumkit", "eq", "isolator", "multiband"]],
    [5, ["dynamic-eq", "multiband-transient"]],
  ].flatMap(([count, ids]) => ids.map((id) => [id, count])),
);
const laptopSections = ["noise", "drumkit", "additive", "dynamic-eq", "multiband-transient", "isolator"];

export function checkedSections(id, log, laptop = false, page) {
  // The laptop fits both LFO curves alongside one another.
  const count = page
    ? laptop && id === "wavetable" && page === "curves"
      ? 0
      : instrumentPages[id]?.[page]
    : laptop && !laptopSections.includes(id)
      ? 0
      : (sections.get(id) ?? 0);
  const check = /^Compact sections verified · (\d+) groups · max scroll ([\d.]+) pt$/m.exec(log);
  if (!count) return !check;
  if (Number(check?.[1]) !== count) return false;
  return Number(check[2]) === 0;
}

export function cleanPlayback(log) {
  return (
    log.includes("Live analyzer signal verified") &&
    /Performance capture advanced to frame \d+ xruns=0 faults=0 load=[\d.]+% diagnostic=none/.test(log)
  );
}

export const groups = [
  ["乐器", instruments],
  ["效果器", effects],
  ["分析器", visualizers],
];

const titles = {
  eq: "EQ",
  "dynamic-eq": "Dynamic EQ",
  "de-esser": "De-Esser",
};

export function title(id) {
  return (
    titles[id] ??
    id
      .split("-")
      .map((word) => word[0].toUpperCase() + word.slice(1))
      .join(" ")
  );
}
