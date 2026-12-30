import { execFile as execFileCb } from "node:child_process";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import process from "node:process";
import { promisify } from "node:util";
import drums from "../examples/panels/circuit-drums.json" with { type: "json" };
import gain from "../examples/panels/reference-gain.json" with { type: "json" };
import { defaultBinaryFilename, packOxp } from "../packages/oxp/dist/index.js";

const execFile = promisify(execFileCb);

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
    ui: { declarative: drums },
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
      ui: { declarative: gain },
    });
  } finally {
    await rm(tempDir, { recursive: true, force: true });
  }
}
