import { execFile as execFileCb } from "node:child_process";
import { join } from "node:path";
import { promisify } from "node:util";
import { defaultBinaryFilename, packOxp } from "../../packages/oxp/dist/index.js";
import { cargoDylibPath } from "../oxp-builtin-fixtures.mjs";
import { presets } from "./bitwave-presets.mjs";

const execFile = promisify(execFileCb);
export const BITWAVE_ID = "oxitone.bitwave";

const knobs = (...ids) => ids.map((parameter) => ({ kind: "knob", parameter }));
const choice = (parameter, labels) => ({
  kind: "choice",
  parameter,
  options: labels.map((label, value) => ({ label, value })),
});

function panel({ pluginId, pluginVersion }) {
  const duties = ["12.5%", "25%", "50%", "75%"];
  return {
    uiVersion: "1.0",
    pluginId,
    pluginVersion,
    title: "Bitwave",
    size: { width: 640, height: 620 },
    pages: [
      {
        id: "chip",
        title: "Chip",
        groups: [
          {
            id: "mix",
            title: "Mixer",
            columns: 4,
            controls: knobs("pulseA", "pulseB", "triangle", "noise"),
          },
          {
            id: "tone",
            title: "Oscillators",
            columns: 3,
            controls: [
              choice("dutyA", duties),
              choice("dutyB", duties),
              choice("octave", ["−1", "Unison", "+1"]),
              ...knobs("interval", "width", "volume"),
            ],
          },
          {
            id: "noise",
            title: "Noise",
            columns: 2,
            controls: [choice("noiseMode", ["Long", "Short"]), ...knobs("noiseHz", "noiseDecay")],
          },
        ],
      },
      {
        id: "motion",
        title: "Motion",
        groups: [
          {
            id: "amp",
            title: "Amplifier",
            columns: 4,
            controls: [
              { kind: "envelope", attack: "attack", decay: "decay", sustain: "sustain", release: "release" },
              ...knobs("attack", "decay", "sustain", "release"),
            ],
          },
          {
            id: "pitch",
            title: "Pitch sweep",
            columns: 2,
            controls: [choice("clock", ["Smooth", "60 Hz"]), ...knobs("sweep", "sweepTime")],
          },
          {
            id: "tracker",
            title: "Arpeggio & vibrato",
            columns: 3,
            controls: [
              choice("arp", ["Off", "Octave", "Major", "Minor", "Sus4", "Fifths"]),
              { kind: "knob", parameter: "arpRate", label: "Step Rate" },
              ...knobs("vibrato", "vibratoRate"),
            ],
          },
        ],
      },
      {
        id: "color",
        title: "Color",
        groups: [
          {
            id: "analog",
            title: "Analog",
            columns: 3,
            controls: knobs("warmth", "driveDb", "toneHz"),
          },
          {
            id: "crush",
            title: "Bitcrush",
            columns: 2,
            controls: [
              {
                kind: "choice",
                parameter: "bits",
                options: Array.from({ length: 10 }, (_, index) => ({ label: String(index + 3), value: index + 3 })),
              },
              ...knobs("crush", "crushHz"),
            ],
          },
        ],
      },
    ],
  };
}

export async function packBitwave(repoRoot, outputPath, { format, compression, align4k, profile, target }) {
  const args = ["--locked", ...(profile === "release" ? ["--release"] : []), "-p", "oxitone-bitwave"];
  await execFile("cargo", ["build", ...args, "--lib", "--bin", "bitwave-manifest"], { cwd: repoRoot });
  const binary = process.platform === "win32" ? "bitwave-manifest.exe" : "bitwave-manifest";
  const { stdout } = await execFile(join(repoRoot, "target", profile, binary));
  const manifest = JSON.parse(stdout);
  if (manifest.pluginId !== BITWAVE_ID) throw new Error("Unexpected Bitwave descriptor");
  await packOxp({
    outputPath,
    format,
    compression,
    align4k,
    plugin: { ...manifest, displayName: "Bitwave", vendor: "Oxitone", category: "instrument", license: "MPL-2.0" },
    targets: [
      {
        target,
        filePath: cargoDylibPath(repoRoot, profile, "oxitone_bitwave"),
        filename: defaultBinaryFilename(BITWAVE_ID, target),
      },
    ],
    ui: { declarative: panel(manifest) },
    presets: presets(manifest.parameters),
  });
}
