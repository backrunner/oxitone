import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFile, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";
import { afterAll, beforeAll, expect, it } from "vitest";
import {
  additive,
  createEngine,
  dispose,
  effectPlugin,
  getPluginDiagnostics,
  getPluginInfo,
  Pattern,
  Project,
  registerOxp,
  renderWav,
} from "oxitone";
import { listOxpPresets, openOxp, readOxpPreset, readOxpTypes, resolveProjectOxp } from "oxitone/oxp";

const root = resolve(import.meta.dirname, "..");
const workspace = resolve(root, "../..");
const id = "oxitone.patina";
let projectRoot: string;

beforeAll(async () => {
  projectRoot = await mkdtemp(join(tmpdir(), "oxitone-patina-"));
  await copyFile(join(root, "oxitone.json"), join(projectRoot, "oxitone.json"));
  await promisify(execFile)(
    process.execPath,
    [
      "scripts/build-oxp-plugins.mjs",
      "--plugins",
      `${id},oxitone.additive,example.drums`,
      "--profile",
      "debug",
      "--out",
      join(projectRoot, "target"),
    ],
    { cwd: workspace },
  );
}, 180_000);

afterAll(async () => {
  if (projectRoot) await rm(projectRoot, { force: true, recursive: true });
});

function dftMagnitude(samples: readonly number[], freqHz: number, sampleRate: number): number {
  let re = 0;
  let im = 0;
  for (let n = 0; n < samples.length; n++) {
    const angle = (2 * Math.PI * freqHz * n) / sampleRate;
    const s = samples[n]!;
    re += s * Math.cos(angle);
    im -= s * Math.sin(angle);
  }
  return (2 * Math.hypot(re, im)) / samples.length;
}

function readStereoFloatWav(wav: Buffer): { left: number[]; right: number[] } {
  let offset = 12;
  while (offset + 8 <= wav.length) {
    const tag = wav.toString("ascii", offset, offset + 4);
    const len = wav.readUInt32LE(offset + 4);
    if (tag === "data") {
      const start = offset + 8;
      const frames = Math.floor(len / 8);
      const left = new Array<number>(frames);
      const right = new Array<number>(frames);
      for (let i = 0; i < frames; i++) {
        left[i] = wav.readFloatLE(start + i * 8);
        right[i] = wav.readFloatLE(start + i * 8 + 4);
      }
      return { left, right };
    }
    offset += 8 + len + (len % 2);
  }
  throw new Error("WAV data chunk not found");
}

it("resolves a standalone stereo effect OXP with generated types and UI controls for all 27 parameters", async () => {
  const resolved = await resolveProjectOxp(projectRoot);
  expect(resolved.loadBuiltins).toBe(false);
  const dep = resolved.dependencies.find((d) => d.pluginId === id);
  expect(dep).toBeDefined();
  const pkg = await openOxp(dep!.path);
  const plugin = pkg.manifest.plugin;
  expect(plugin).toMatchObject({
    pluginId: id,
    kind: "effect",
    inputLayout: "stereo",
    outputLayout: "stereo",
    reportsTail: true,
    sidechainInput: false,
  });
  expect(plugin.parameters).toHaveLength(27);

  const panel = resolved.pluginUis.find((ui) => ui.pluginId === id);
  expect(panel).toBeDefined();
  expect(panel!.pages.map((page) => page.id)).toEqual(["color", "timbre", "motion"]);
  const params = plugin.parameters.map((p) => p.id);
  const bindings = panel!.pages.flatMap((page) =>
    page.groups.flatMap((group) => group.controls.flatMap((c) => ("parameter" in c ? [c.parameter] : []))),
  );
  expect(bindings.sort()).toEqual([...params].sort());

  const types = await readOxpTypes(pkg);
  expect(types).toContain('"oxitone.patina"');
  expect(types).toContain('kind: "effect"');
  for (const param of params) expect(types).toContain(`"${param}"?: number`);
});

it("renders all 14 factory presets with distinct character, clean headroom and silent tails", async () => {
  const resolved = await resolveProjectOxp(projectRoot);
  const patinaReg = resolved.registerOptions.find((r) => r.path.includes(id))!;
  const additiveReg = resolved.registerOptions.find((r) => r.path.includes("oxitone.additive"))!;
  const pkg = await openOxp(patinaReg.path);

  const engine = createEngine({ allowPlugins: "any", loadBuiltins: false, audioBackend: "simulated" });
  try {
    const registered = registerOxp(engine, patinaReg);
    const keys = registerOxp(engine, additiveReg);
    expect(getPluginInfo(engine, id, registered.pluginVersion).format).toEqual("oxp");

    const hashes = new Set<string>();
    const presets = listOxpPresets(pkg);
    expect(presets).toHaveLength(14);

    for (const preset of presets) {
      const data = await readOxpPreset(pkg, preset.id);
      const params = data!.parameters as Record<string, number>;
      expect(Object.keys(params)).toHaveLength(pkg.manifest.plugin.parameters.length);

      const project = new Project({ seed: 77, sampleRate: 48000, blockSize: 128 });
      const channel = project.addChannel({
        instrument: {
          ...additive({
            partials: 8,
            rolloff: 1.4,
            amp: { attack: 0.005, decay: 0.2, sustain: 0.6, release: 0.04 },
          }),
          pluginVersion: keys.pluginVersion,
        },
        effectChain: [effectPlugin(id, params, { version: registered.pluginVersion })],
      });
      const phrase = new Pattern({
        lengthBeats: 1.5,
        notes: [
          { start: 0, pitch: 57, velocity: 0.82, duration: 0.7 },
          { start: 0, pitch: 64, velocity: 0.74, duration: 0.7 },
        ],
      });
      project.addTrack(preset.name).use(channel).add(phrase).at({ bar: 1 });

      const outWav = join(projectRoot, `${preset.id}.wav`);
      const report = renderWav(engine, project.snapshot(), {
        path: outWav,
        bitDepth: "float32",
        dither: "none",
        tailSeconds: 0.45,
      });
      expect(report.files[0]!.peakDbfs).toBeGreaterThan(-34);
      expect(report.files[0]!.truePeakDbfs).toBeLessThan(-0.5);

      const bytes = await readFile(outWav);
      expect(bytes.subarray(-1024).every((b) => b === 0)).toBe(true);
      hashes.add(createHash("sha256").update(bytes).digest("hex"));
    }

    expect(hashes.size).toBe(14);
    expect(getPluginDiagnostics(engine)).toContainEqual({
      pluginId: id,
      pluginVersion: registered.pluginVersion,
      faults: 0,
    });
  } finally {
    dispose(engine);
  }
}, 45_000);

it("adds asymmetric tube harmonics, bitcrush aliasing and mono radio band-limiting on a pure sine source", async () => {
  const resolved = await resolveProjectOxp(projectRoot);
  const engine = createEngine({ allowPlugins: "any", loadBuiltins: false, audioBackend: "simulated" });
  try {
    const registered = resolved.registerOptions.map((reg) => registerOxp(engine, reg));
    const version = registered.find((r) => r.pluginId === id)!.pluginVersion;
    const additiveVersion = registered.find((r) => r.pluginId === "oxitone.additive")!.pluginVersion;

    const renderTone = async (name: string, patinaParams?: Record<string, number>) => {
      const project = new Project({ sampleRate: 48000, blockSize: 128, seed: 12 });
      project.setTempo(120);
      const channel = project.addChannel({
        pan: -0.45,
        instrument: {
          ...additive({ partials: 1, amp: { attack: 0.002, decay: 0.1, sustain: 1, release: 0.02 } }),
          pluginVersion: additiveVersion,
        },
      });
      if (patinaParams) {
        project.master.inserts = [effectPlugin(id, patinaParams, { version })];
      }
      project
        .addTrack(name)
        .use(channel)
        .add(new Pattern({ lengthBeats: 2, notes: [{ start: 0, pitch: 57, duration: 1.8, velocity: 0.85 }] }))
        .at({ bar: 1 });
      const path = join(projectRoot, `${name}.wav`);
      renderWav(engine, project.snapshot(), { path, bitDepth: "float32", dither: "none" });
      return readStereoFloatWav(await readFile(path));
    };

    const dry = await renderTone("dry-sine");
    const dryWin = dry.left.slice(4800, 14400);
    const dryWinRight = dry.right.slice(4800, 14400);
    expect(dftMagnitude(dryWin, 220, 48000)).toBeGreaterThan(dftMagnitude(dryWinRight, 220, 48000) * 1.4);
    expect(dftMagnitude(dryWin, 440, 48000)).toBeLessThan(0.002);

    const tube = await renderTone("tube-sine", {
      driveMode: 0,
      driveDb: 16,
      driveBias: 0.45,
      driveMix: 1,
      digitalMix: 0,
      wow: 0,
      flutter: 0,
      timbreProfile: 0,
      lowCutHz: 20,
      highCutHz: 20000,
      noiseLevel: 0,
    });
    const tubeWin = tube.left.slice(4800, 14400);
    expect(dftMagnitude(tubeWin, 220, 48000)).toBeGreaterThan(0.15);
    expect(dftMagnitude(tubeWin, 440, 48000)).toBeGreaterThan(0.015);
    expect(dftMagnitude(tubeWin, 660, 48000)).toBeGreaterThan(0.015);

    const radioCrush = await renderTone("radio-crush", {
      driveMode: 2,
      driveDb: 10,
      driveMix: 0.8,
      digitalMode: 1,
      bits: 5,
      rateHz: 2000,
      digitalMix: 1,
      wow: 0,
      flutter: 0,
      timbreProfile: 3,
      timbreAmount: 1,
      lowCutHz: 250,
      highCutHz: 3800,
      noiseLevel: 0,
      width: 0,
    });
    // Width 0 collapses the panned input into identical L/R mono channels.
    for (let i = 2000; i < 16000; i++) {
      expect(Math.abs(radioCrush.left[i]! - radioCrush.right[i]!)).toBeLessThan(1e-6);
    }
    // 2 kHz sample-and-hold on 220 Hz creates a primary alias image at 2000 - 220 = 1780 Hz inside the radio band.
    const crushWin = radioCrush.left.slice(4800, 14400);
    expect(dftMagnitude(dryWin, 1780, 48000)).toBeLessThan(0.0005);
    expect(dftMagnitude(crushWin, 1780, 48000)).toBeGreaterThan(0.015);
  } finally {
    dispose(engine);
  }
}, 30_000);
