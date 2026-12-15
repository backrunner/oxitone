// Expand patches to complete settings so changing preset cannot inherit a previous voice's sound.
export function presets(specs) {
  const defaults = Object.fromEntries(specs.map((p) => [p.id, p.default]));
  const patch = (id, name, overrides) => {
    const parameters = { ...defaults, ...overrides };
    for (const [key, value] of Object.entries(parameters)) {
      const spec = specs.find((p) => p.id === key);
      if (
        !spec ||
        !Number.isFinite(value) ||
        value < spec.min ||
        value > spec.max ||
        (spec.unit === "enum" && !Number.isInteger(value))
      ) {
        throw new Error(`Invalid Bitwave preset ${id} parameter ${key}`);
      }
    }
    return { id, name, data: { parameters } };
  };
  const solo = { pulseA: 0, pulseB: 0, triangle: 0, vibrato: 0, width: 0 };
  const drum = { ...solo, attack: 0, sustain: 0, release: 0.03 };
  return [
    patch("beacon", "Beacon Lead", {}),
    patch("pin", "Pin Lead", {
      ...solo,
      pulseA: 0.94,
      dutyA: 0,
      sweep: -3,
      sweepTime: 0.045,
      sustain: 0.55,
      vibrato: 0.16,
      clock: 1,
    }),
    patch("twins", "Twin Squares", {
      dutyA: 2,
      pulseA: 0.6,
      pulseB: 0.55,
      interval: 0.09,
      width: 0.62,
      triangle: 0,
      attack: 0.012,
      release: 0.11,
    }),
    patch("deep", "Deep Triangle", {
      ...solo,
      triangle: 1,
      octave: 1,
      sustain: 0.94,
      decay: 0.08,
      release: 0.022,
      volume: 0.95,
    }),
    patch("drive", "Drive Bass", {
      ...solo,
      pulseA: 0.42,
      dutyA: 1,
      triangle: 0.9,
      octave: 0,
      sweep: 5,
      sweepTime: 0.033,
      sustain: 0.72,
    }),
    patch("glass", "Glass Keys", {
      ...solo,
      pulseA: 0.36,
      dutyA: 0,
      pulseB: 0.24,
      interval: 19,
      triangle: 0.64,
      octave: 1,
      decay: 0.53,
      sustain: 0.07,
      release: 0.22,
      width: 0.45,
    }),
    patch("orbit", "Orbit Arp", {
      ...solo,
      pulseA: 0.77,
      dutyA: 3,
      arp: 3,
      arpRate: 24,
      sustain: 0.6,
      release: 0.055,
    }),
    patch("signal", "Signal Rise", {
      ...solo,
      pulseA: 0.62,
      pulseB: 0.31,
      dutyB: 0,
      sweep: -24,
      sweepTime: 0.23,
      clock: 1,
      arp: 1,
      arpRate: 13,
      sustain: 0,
      decay: 0.42,
    }),
    patch("zap", "Laser Drop", {
      ...drum,
      pulseA: 0.76,
      dutyA: 2,
      sweep: 36,
      sweepTime: 0.21,
      noise: 0.16,
      noiseDecay: 0.045,
      decay: 0.25,
      clock: 1,
    }),
    patch("velvet", "Velvet Lead", {
      pulseA: 0.62,
      pulseB: 0.52,
      dutyA: 2,
      dutyB: 1,
      interval: -0.07,
      width: 0.38,
      attack: 0.014,
      release: 0.12,
      warmth: 0.94,
      driveDb: 9,
      toneHz: 3800,
    }),
    patch("ember", "Ember Bass", {
      ...solo,
      pulseA: 0.54,
      dutyA: 2,
      triangle: 0.92,
      sustain: 0.82,
      release: 0.035,
      warmth: 1,
      driveDb: 13,
      toneHz: 1550,
    }),
    patch("pixel", "Pixel Keys", {
      ...solo,
      pulseA: 0.35,
      triangle: 0.82,
      octave: 1,
      decay: 0.48,
      sustain: 0.18,
      release: 0.16,
      crush: 0.82,
      bits: 4,
      crushHz: 7600,
    }),
    patch("grit", "Grit Arp", {
      ...solo,
      pulseA: 0.56,
      pulseB: 0.35,
      interval: 7,
      arp: 1,
      arpRate: 16,
      clock: 1,
      warmth: 0.72,
      toneHz: 4900,
      crush: 0.78,
      bits: 5,
      crushHz: 5400,
    }),
    patch("kick", "Triangle Kick", {
      ...drum,
      triangle: 1,
      octave: 1,
      sweep: 32,
      sweepTime: 0.048,
      noise: 0.25,
      noiseDecay: 0.012,
      decay: 0.25,
      volume: 1,
    }),
    patch("snare", "Static Snare", {
      ...drum,
      noise: 0.85,
      noiseHz: 10500,
      triangle: 0.48,
      octave: 1,
      sweep: 8,
      sweepTime: 0.03,
      decay: 0.195,
    }),
    patch("hat", "Tin Hat", {
      ...drum,
      noise: 0.76,
      noiseHz: 21500,
      noiseMode: 1,
      decay: 0.066,
    }),
  ];
}
