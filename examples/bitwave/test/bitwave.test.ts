import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFile, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";
import { afterAll, beforeAll, expect, it } from "vitest";
import {
  createEngine,
  dispose,
  getPluginDiagnostics,
  getPluginInfo,
  instrumentPlugin,
  Pattern,
  Project,
  registerOxp,
  renderWav,
} from "oxitone";
import { listOxpPresets, openOxp, readOxpPreset, readOxpTypes, resolveProjectOxp } from "oxitone/oxp";

const root = resolve(import.meta.dirname, "..");
const workspace = resolve(root, "../..");
const id = "oxitone.bitwave";
let projectRoot: string;

beforeAll(async () => {
  projectRoot = await mkdtemp(join(tmpdir(), "oxitone-bitwave-"));
  await copyFile(join(root, "oxitone.json"), join(projectRoot, "oxitone.json"));
  await promisify(execFile)(
    process.execPath,
    ["scripts/build-oxp-plugins.mjs", "--plugins", id, "--profile", "debug", "--out", join(projectRoot, "target")],
    { cwd: workspace },
  );
}, 120_000);

afterAll(async () => {
  if (projectRoot) await rm(projectRoot, { force: true, recursive: true });
});

it("resolves a standalone instrument with type declarations and controls for every parameter", async () => {
  const resolved = await resolveProjectOxp(projectRoot);
  expect(resolved.loadBuiltins).toBe(false);
  expect(resolved.dependencies).toHaveLength(1);
  const pkg = await openOxp(resolved.dependencies[0]!.path);
  const plugin = pkg.manifest.plugin;
  expect(plugin).toMatchObject({
    pluginId: id,
    kind: "instrument",
    inputLayout: "none",
    outputLayout: "stereo",
    maxPolyphony: 8,
  });
  const panel = resolved.pluginUis[0]!;
  expect(panel.pages.map((page) => page.id)).toEqual(["chip", "motion", "color"]);
  const params = plugin.parameters.map((p) => p.id);
  const bindings = panel.pages.flatMap((page) =>
    page.groups.flatMap((group) => group.controls.flatMap((c) => ("parameter" in c ? [c.parameter] : []))),
  );
  expect(bindings.sort()).toEqual(params.sort());
  const types = await readOxpTypes(pkg);
  expect(types).toContain('"oxitone.bitwave"');
  for (const param of params) expect(types).toContain(`"${param}"?: number`);
});

it("renders all sixteen distinct factory patches through the native OXP host without a device", async () => {
  const resolved = await resolveProjectOxp(projectRoot);
  const registration = resolved.registerOptions[0]!;
  const pkg = await openOxp(registration.path);
  const engine = createEngine({ allowPlugins: "any", loadBuiltins: false, audioBackend: "simulated" });
  try {
    const registered = registerOxp(engine, registration);
    expect(registered.oxpSha256).toEqual(resolved.dependencies[0]!.oxpSha256);
    expect(getPluginInfo(engine, id, registered.pluginVersion).format).toEqual("oxp");
    const hashes = new Set<string>();
    for (const preset of listOxpPresets(pkg)) {
      const data = await readOxpPreset(pkg, preset.id);
      const params = data!.parameters as Record<string, number>;
      expect(Object.keys(params).length).toBe(pkg.manifest.plugin.parameters.length);
      const project = new Project({ seed: 42, sampleRate: 48000, blockSize: 128 });
      const channel = project.addChannel({
        instrument: instrumentPlugin({ id, version: registered.pluginVersion }, params),
      });
      const phrase = new Pattern({ lengthBeats: 1, notes: [{ start: 0, pitch: 60, velocity: 0.85, duration: 0.6 }] });
      project.addTrack(preset.name).use(channel).add(phrase).at({ bar: 1 });
      const path = join(projectRoot, preset.id + ".wav");
      const report = renderWav(engine, project.snapshot(), {
        path,
        bitDepth: "float32",
        dither: "none",
        tailSeconds: 0.3,
      });
      expect(Number(report.graphLatencyFrames)).toBe(36);
      expect(report.files[0]!.peakDbfs).toBeGreaterThan(-36);
      expect(report.files[0]!.truePeakDbfs).toBeLessThan(-3);
      const file = await readFile(path);
      expect(file.subarray(-1024).every((b) => b === 0)).toBe(true);
      hashes.add(createHash("sha256").update(file).digest("hex"));
    }
    expect(hashes.size).toBe(16);
    expect(getPluginDiagnostics(engine)).toEqual([
      { pluginId: id, pluginVersion: registered.pluginVersion, faults: 0 },
    ]);
  } finally {
    dispose(engine);
  }
}, 30_000);

// In a coherent 50 ms window, 7040 Hz completes 352 periods. Only the first
// three harmonics fit below Nyquist at either rate, so no FFT window is needed.
function residualDb(samples: number[], rate: number) {
  const total = samples.reduce((sum, x) => sum + x * x, 0);
  let harmonics = 0;
  for (const multiple of [1, 2, 3]) {
    let real = 0;
    let imag = 0;
    for (const [i, x] of samples.entries()) {
      const phase = (2 * Math.PI * 7040 * multiple * i) / rate;
      real += x * Math.cos(phase);
      imag += x * Math.sin(phase);
    }
    harmonics += (2 * (real * real + imag * imag)) / samples.length;
  }
  expect(total / samples.length).toBeGreaterThan(1e-5);
  return 10 * Math.log10(Math.max(1 - harmonics / total, 1e-15));
}

it.each([44100, 48000])(
  "keeps clean harmonics, analog drive and intentional rate reduction distinct at %i Hz",
  async (sampleRate) => {
    const [registration] = (await resolveProjectOxp(projectRoot)).registerOptions;
    const engine = createEngine({
      sampleRate,
      blockSize: 128,
      allowPlugins: "any",
      loadBuiltins: false,
      audioBackend: "simulated",
    });
    try {
      const registered = registerOxp(engine, registration!);
      const render = async (settings: Record<string, number>) => {
        const project = new Project({ sampleRate, blockSize: 128 });
        project.setTempo(120);
        const instrument = instrumentPlugin(
          { id, version: registered.pluginVersion },
          {
            pulseA: 1,
            dutyA: 0,
            pulseB: 0,
            triangle: 0,
            width: 0,
            sustain: 1,
            vibrato: 0,
            ...settings,
          },
        );
        const phrase = new Pattern({ lengthBeats: 1, notes: [{ start: 0, pitch: 117, duration: 0.8, velocity: 0.8 }] });
        project.addTrack("A8").use(project.addChannel({ instrument })).add(phrase).at({ bar: 1 });
        const path = join(projectRoot, "color.wav");
        renderWav(engine, project.snapshot(), { path, bitDepth: "float32", dither: "none" });
        const bytes = await readFile(path);
        return Array.from({ length: sampleRate / 20 }, (_, i) => bytes.readFloatLE(44 + (sampleRate / 4 + i) * 8));
      };
      const narrow = await render({});
      expect(residualDb(narrow, sampleRate)).toBeLessThan(-52);
      expect(await render({ driveDb: 17, toneHz: 800, bits: 3, crushHz: 1800 })).toEqual(narrow);
      const analog = await render({ warmth: 1, driveDb: 12 });
      expect(residualDb(analog, sampleRate)).toBeLessThan(-52);
      expect(Math.max(...analog)).toBeLessThan(Math.max(...narrow) * 0.7);
      const triangle = { pulseA: 0, triangle: 1, octave: 1 };
      expect(residualDb(await render(triangle), sampleRate)).toBeLessThan(-52);
      const reduced = { ...triangle, crush: 1, crushHz: 8200 };
      const crushed = await render({ ...reduced, bits: 4 });
      expect(residualDb(crushed, sampleRate)).toBeGreaterThan(-3);
      expect(await render({ ...reduced, bits: 10 })).not.toEqual(crushed);
      expect(getPluginDiagnostics(engine)[0]!.faults).toBe(0);
    } finally {
      dispose(engine);
    }
  },
  30_000,
);

it.each([44100, 48000, 96000])(
  "leaves peak headroom for eight aligned full-level voices at %i Hz",
  async (sampleRate) => {
    const [registration] = (await resolveProjectOxp(projectRoot)).registerOptions;
    const engine = createEngine({
      sampleRate,
      blockSize: 128,
      allowPlugins: "any",
      loadBuiltins: false,
      audioBackend: "simulated",
    });
    try {
      const registered = registerOxp(engine, registration!);
      const project = new Project({ sampleRate, blockSize: 128 });
      project.setTempo(120);
      const instrument = instrumentPlugin(
        { id, version: registered.pluginVersion },
        {
          pulseA: 1,
          pulseB: 1,
          triangle: 1,
          noise: 1,
          width: 1,
          volume: 1,
          attack: 0,
          sustain: 1,
          vibrato: 0,
        },
      );
      const notes = [33, 69, 93, 117, 127].flatMap((pitch, i) =>
        Array.from({ length: 8 }, () => ({ pitch, start: i * 0.25, duration: 0.23, velocity: 1 })),
      );
      const phrase = new Pattern({ lengthBeats: 1.5, notes });
      project.addTrack("Stack").use(project.addChannel({ instrument })).add(phrase).at({ bar: 1 });
      const path = join(projectRoot, "stack.wav");
      const peak = renderWav(engine, project.snapshot(), { path, bitDepth: "float32", dither: "none" }).files[0]!
        .truePeakDbfs;
      expect(peak).toBeGreaterThan(-9);
      expect(peak).toBeLessThan(-1);
      expect(getPluginDiagnostics(engine)[0]!.faults).toBe(0);
    } finally {
      dispose(engine);
    }
  },
  30_000,
);

it.each([44100, 48000])("tracks A4 and its octave at %i Hz through the 60 Hz pitch clock", async (sampleRate) => {
  const [registration] = (await resolveProjectOxp(projectRoot)).registerOptions;
  const engine = createEngine({
    sampleRate,
    blockSize: 128,
    allowPlugins: "any",
    loadBuiltins: false,
    audioBackend: "simulated",
  });
  try {
    const registered = registerOxp(engine, registration!);
    const project = new Project({ sampleRate, blockSize: 128 });
    project.setTempo(120);
    const instrument = instrumentPlugin(
      { id, version: registered.pluginVersion },
      {
        pulseA: 1,
        dutyA: 2,
        pulseB: 0,
        triangle: 0,
        width: 0,
        attack: 0,
        sustain: 1,
        vibrato: 0,
        arp: 1,
        arpRate: 5,
        clock: 1,
      },
    );
    const phrase = new Pattern({ lengthBeats: 2, notes: [{ start: 0, pitch: 69, duration: 1.8, velocity: 0.8 }] });
    project.addTrack("A4").use(project.addChannel({ instrument })).add(phrase).at({ bar: 1 });
    const path = join(projectRoot, `pitch-${sampleRate}.wav`);
    renderWav(engine, project.snapshot(), { path, bitDepth: "float32", dither: "none" });
    const wav = await readFile(path);
    expect(wav.toString("ascii", 36, 40)).toBe("data");
    // Count rising crossings in a 100 ms window centered on each 200 ms step.
    for (let step = 0; step < 4; step++) {
      const start = (step * sampleRate) / 5 + sampleRate / 20;
      let crossings = 0;
      for (let frame = start; frame < start + sampleRate / 10; frame++) {
        const pos = 44 + frame * 8;
        if (wav.readFloatLE(pos - 8) <= 0 && wav.readFloatLE(pos) > 0) crossings++;
      }
      expect(Math.abs(crossings - (step % 2 ? 88 : 44))).toBeLessThanOrEqual(1);
    }
  } finally {
    dispose(engine);
  }
});
