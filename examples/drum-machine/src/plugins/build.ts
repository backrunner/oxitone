import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { oxpPluginSpecSchema, pluginManifestSchema, type RegisterOxpOptions } from "@oxitone/protocol";
import { currentTargetId, defaultBinaryFilename, inspectOxp, packOxp } from "oxitone/oxp";
import { drumPanel, gainPanel } from "./panels.js";

const root = fileURLToPath(new URL("../../../../", import.meta.url));
const execute = promisify(execFile);

const DRUM_SONG_BUILTIN_PLUGINS = ["oxitone.wavetable", "oxitone.delay", "oxitone.limiter"] as const;

interface BuiltOxpIndex {
  plugins: Record<
    string,
    {
      path: string;
      oxpSha256: string;
      binarySha256: string;
    }
  >;
}

/** Build and pack `example.drums.oxp` and `fixture.gain.oxp` with bundled declarative UIs. */
export async function buildExternalOxpPlugins(output: string): Promise<RegisterOxpOptions[]> {
  await mkdir(output, { recursive: true });
  const target = currentTargetId();
  await execute("cargo", ["build", "--locked", "--release", "-p", "oxitone-example-drums"], { cwd: root });
  const suffix = process.platform === "darwin" ? ".dylib" : process.platform === "win32" ? ".dll" : ".so";
  const drumDylib = join(
    root,
    `target/release/${process.platform === "win32" ? "" : "lib"}oxitone_example_drums${suffix}`,
  );
  const drumManifest = pluginManifestSchema.parse(
    JSON.parse(await readFile(join(root, "crates/example-drums/manifest.json"), "utf8")),
  );
  const drumOxpPath = join(output, "example.drums.oxp");
  await packOxp({
    outputPath: drumOxpPath,
    format: "solid",
    plugin: oxpPluginSpecSchema.parse({
      ...drumManifest,
      displayName: "Circuit Drums",
      vendor: "Oxitone",
      category: "instrument",
      license: "MPL-2.0",
    }),
    targets: [{ target, filePath: drumDylib, filename: defaultBinaryFilename("example.drums", target) }],
    ui: { declarative: drumPanel as unknown as Record<string, unknown> },
  });

  const tempDir = await mkdtemp(join(tmpdir(), "oxitone-gain-c-"));
  const gainOxpPath = join(output, "fixture.gain.oxp");
  try {
    const gainDylib = join(tempDir, `reference-gain${suffix}`);
    await execute("cc", [
      "-std=c11",
      "-shared",
      "-fPIC",
      "-O2",
      "-Wall",
      "-Wextra",
      "-Werror",
      "-I",
      join(root, "include"),
      join(root, "crates/render/tests/fixtures/gain.c"),
      "-o",
      gainDylib,
    ]);
    const gainManifest = pluginManifestSchema.parse(
      JSON.parse(await readFile(join(root, "crates/render/tests/fixtures/gain.json"), "utf8")),
    );
    await packOxp({
      outputPath: gainOxpPath,
      format: "solid",
      plugin: oxpPluginSpecSchema.parse({
        ...gainManifest,
        displayName: "Reference Gain",
        vendor: "Oxitone",
        category: "effect",
        license: "MPL-2.0",
      }),
      targets: [{ target, filePath: gainDylib, filename: defaultBinaryFilename("fixture.gain", target) }],
      ui: { declarative: gainPanel as unknown as Record<string, unknown> },
    });
  } finally {
    await rm(tempDir, { recursive: true, force: true });
  }

  const registrations: RegisterOxpOptions[] = [];
  for (const oxpPath of [drumOxpPath, gainOxpPath]) {
    const info = await inspectOxp(oxpPath);
    registrations.push({
      path: oxpPath,
      expectedOxpHash: info.oxpSha256,
      expectedBinaryHash: info.manifest.targets[target]!.sha256,
    });
  }
  return registrations;
}

/**
 * Build and pack every `.oxp` plugin used by Midnight Circuit (external + first-party built-ins)
 * for pure `loadBuiltins: false` execution, and record hash-pinned registrations for Preview.
 */
export async function buildPlugins(output: string): Promise<RegisterOxpOptions[]> {
  const external = await buildExternalOxpPlugins(output);
  const sharedOut = join(root, "target", "oxp-plugins");
  await execute(
    process.execPath,
    [
      join(root, "scripts", "build-oxp-plugins.mjs"),
      "--plugins",
      DRUM_SONG_BUILTIN_PLUGINS.join(","),
      "--out",
      sharedOut,
      "--json",
    ],
    { cwd: root, maxBuffer: 16 * 1024 * 1024 },
  );
  const index = JSON.parse(await readFile(join(sharedOut, "index.json"), "utf8")) as BuiltOxpIndex;
  const builtins: RegisterOxpOptions[] = DRUM_SONG_BUILTIN_PLUGINS.map((id) => {
    const rec = index.plugins[id];
    if (!rec) throw new Error(`Missing built OXP package for ${id}`);
    return {
      path: rec.path,
      expectedOxpHash: rec.oxpSha256,
      expectedBinaryHash: rec.binarySha256,
    };
  });
  const all = [...external, ...builtins];
  await writeFile(join(output, "oxp-manifest.json"), `${JSON.stringify({ plugins: all }, null, 2)}\n`);
  return all;
}
