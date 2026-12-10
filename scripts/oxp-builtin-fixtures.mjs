import { execFile as execFileCb } from "node:child_process";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import process from "node:process";
import { promisify } from "node:util";
import { defaultBinaryFilename, packOxp } from "../packages/oxp/dist/index.js";

const execFile = promisify(execFileCb);

export const EXAMPLE_DRUMS_UI = {
  uiVersion: "1.0",
  pluginId: "example.drums",
  pluginVersion: "1.0.0",
  title: "Circuit Drums",
  size: { width: 620, height: 460 },
  pages: [
    {
      id: "kit",
      title: "Kit",
      groups: [
        {
          id: "kit",
          title: "Kit shaping",
          columns: 4,
          controls: [
            { kind: "knob", parameter: "decay", label: "Decay" },
            { kind: "knob", parameter: "volume", label: "Output" },
            ...[
              "kickTune",
              "kickSweep",
              "kickClick",
              "kickDecay",
              "snareTune",
              "snareSnap",
              "snareDecay",
              "hatTone",
              "closedDecay",
              "openDecay",
            ].map((parameter) => ({ kind: "knob", parameter })),
          ],
        },
      ],
    },
  ],
};

export const FIXTURE_GAIN_UI = {
  uiVersion: "1.0",
  pluginId: "fixture.gain",
  pluginVersion: "1.0.0",
  title: "Reference Gain",
  size: { width: 440, height: 320 },
  pages: [
    {
      id: "gain",
      title: "Gain",
      groups: [
        { id: "output", title: "Output", columns: 1, controls: [{ kind: "fader", parameter: "gain", label: "Gain" }] },
      ],
    },
  ],
};

export function cargoDylibPath(repoRoot, profile, libName) {
  const dir = join(repoRoot, "target", profile);
  if (process.platform === "darwin") return join(dir, `lib${libName}.dylib`);
  if (process.platform === "win32") return join(dir, `${libName}.dll`);
  return join(dir, `lib${libName}.so`);
}

export async function packExampleDrums(repoRoot, outPath, { format, compression, align4k, profile, target }) {
  await execFile(
    "cargo",
    ["build", "--locked", ...(profile === "release" ? ["--release"] : []), "-p", "oxitone-example-drums"],
    { cwd: repoRoot },
  );
  const manifest = JSON.parse(await readFile(join(repoRoot, "crates/example-drums/manifest.json"), "utf8"));
  const dylibPath = cargoDylibPath(repoRoot, profile, "oxitone_example_drums");
  await packOxp({
    outputPath: outPath,
    format,
    compression,
    align4k,
    plugin: {
      ...manifest,
      displayName: "Circuit Drums",
      vendor: "Oxitone",
      category: "instrument",
      license: "MPL-2.0",
    },
    targets: [{ target, filePath: dylibPath, filename: defaultBinaryFilename("example.drums", target) }],
    ui: { declarative: EXAMPLE_DRUMS_UI },
  });
}

export async function packFixtureGain(repoRoot, outPath, { format, compression, align4k, target }) {
  const tempDir = await mkdtemp(join(tmpdir(), "oxitone-fixture-gain-"));
  try {
    const suffix = process.platform === "darwin" ? ".dylib" : ".so";
    const cDylib = join(tempDir, `reference-gain${suffix}`);
    await execFile("cc", [
      "-std=c11",
      "-shared",
      "-fPIC",
      "-O2",
      "-Wall",
      "-Wextra",
      "-Werror",
      "-I",
      join(repoRoot, "include"),
      join(repoRoot, "crates/render/tests/fixtures/gain.c"),
      "-o",
      cDylib,
    ]);
    const manifest = JSON.parse(await readFile(join(repoRoot, "crates/render/tests/fixtures/gain.json"), "utf8"));
    await packOxp({
      outputPath: outPath,
      format,
      compression,
      align4k,
      plugin: {
        ...manifest,
        displayName: "Reference Gain",
        vendor: "Oxitone",
        category: "effect",
        license: "MPL-2.0",
      },
      targets: [{ target, filePath: cDylib, filename: defaultBinaryFilename("fixture.gain", target) }],
      ui: { declarative: FIXTURE_GAIN_UI },
    });
  } finally {
    await rm(tempDir, { recursive: true, force: true });
  }
}
