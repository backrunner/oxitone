/** Capture identifiers shared by native panel checks and the offline screenshot viewer. */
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
        "pitch-shifter",
        "resonator",
        "reverb",
        "saturator",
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

export function checkedSections(id, log, laptop = false) {
  const count = laptop && !laptopSections.includes(id) ? 0 : (sections.get(id) ?? 0);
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
