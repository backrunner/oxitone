import { execFile as execFileCb } from "node:child_process";
import { join } from "node:path";
import { promisify } from "node:util";
import { defaultBinaryFilename, packOxp } from "../../packages/oxp/dist/index.js";
import { cargoDylibPath } from "../oxp-builtin-fixtures.mjs";
import { presets } from "./patina-presets.mjs";

const execFile = promisify(execFileCb);
export const PATINA_ID = "oxitone.patina";

const labels = {
  driveMix: "Mix",
  digitalMix: "Mix",
  rateHz: "Clock",
  jitter: "Jitter",
  driftRate: "Speed ×",
  width: "Width ×",
  noiseLevel: "Level",
  noiseFollow: "Follow",
  noiseTone: "Tone",
};
const knobs = (...ids) => ids.map((parameter) => ({ kind: "knob", parameter, label: labels[parameter] }));
const choice = (parameter, labels) => ({
  kind: "choice",
  parameter,
  options: labels.map((label, value) => ({ label, value })),
});

function panel({ pluginId, pluginVersion }) {
  return {
    uiVersion: "1.0",
    pluginId,
    pluginVersion,
    title: "Patina",
    size: { width: 644, height: 474 },
    pages: [
      {
        id: "color",
        title: "Color",
        groups: [
          {
            id: "drive",
            title: "Analog saturation",
            columns: 4,
            controls: [
              choice("driveMode", ["Tube", "Tape", "Transistor", "Transformer"]),
              ...knobs("driveDb", "driveBias", "driveColor", "driveMix"),
            ],
          },
          {
            id: "digital",
            title: "Digital sampler",
            columns: 4,
            controls: [
              choice("digitalMode", ["Vintage DAC", "Hard Crush", "Wavefold"]),
              ...knobs("bits", "rateHz", "jitter", "digitalMix"),
            ],
          },
        ],
      },
      {
        id: "timbre",
        title: "Tone",
        groups: [
          {
            id: "contour",
            title: "Medium & cabinet",
            columns: 4,
            controls: [
              choice("timbreProfile", [
                "Flat",
                "Vinyl",
                "Cassette",
                "Tube Radio",
                "Telephone",
                "Small Speaker",
                "Dark Felt",
              ]),
              ...knobs("timbreAmount", "lowCutHz", "highCutHz", "timbreResonance"),
            ],
          },
          {
            id: "master",
            title: "Stereo & output",
            columns: 4,
            controls: knobs("inputDb", "monoLowHz", "width", "outputDb"),
          },
        ],
      },
      {
        id: "motion",
        title: "Motion",
        groups: [
          {
            id: "drift",
            title: "Pitch drift & wear",
            columns: 4,
            controls: knobs("wow", "flutter", "driftRate", "dropout"),
          },
          {
            id: "texture",
            title: "Surface texture",
            columns: 3,
            controls: [
              choice("noiseType", ["Vinyl", "Tape Hiss", "Tube Hum", "Radio Static"]),
              ...knobs("noiseLevel", "noiseFollow", "noiseTone"),
            ],
          },
        ],
      },
    ],
  };
}

export async function packPatina(repoRoot, outputPath, { format, compression, align4k, profile, target }) {
  const args = ["--locked", ...(profile === "release" ? ["--release"] : []), "-p", "oxitone-patina"];
  await execFile("cargo", ["build", ...args, "--lib", "--bin", "patina-manifest"], { cwd: repoRoot });
  const binary = process.platform === "win32" ? "patina-manifest.exe" : "patina-manifest";
  const { stdout } = await execFile(join(repoRoot, "target", profile, binary));
  const manifest = JSON.parse(stdout);
  if (manifest.pluginId !== PATINA_ID) throw new Error("Unexpected Patina descriptor");
  await packOxp({
    outputPath,
    format,
    compression,
    align4k,
    plugin: { ...manifest, displayName: "Patina", vendor: "Oxitone", category: "effect", license: "MPL-2.0" },
    targets: [
      {
        target,
        filePath: cargoDylibPath(repoRoot, profile, "oxitone_patina"),
        filename: defaultBinaryFilename(PATINA_ID, target),
      },
    ],
    ui: { declarative: panel(manifest) },
    presets: presets(manifest.parameters),
  });
}
