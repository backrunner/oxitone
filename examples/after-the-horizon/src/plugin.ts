import { execFile } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import type { PluginUiManifest, Project } from "@oxitone/core";
import {
  oxpPluginSpecSchema,
  pluginManifestSchema,
  registerOxpOptionsSchema,
  type ProjectSnapshot,
  type RegisterOxpOptions,
} from "@oxitone/protocol";
import { currentTargetId, defaultBinaryFilename, inspectOxp, packOxp } from "oxitone/oxp";
import { outputRoot } from "./paths.js";

export const repoRoot = fileURLToPath(new URL("../../../", import.meta.url));
const execute = promisify(execFile);

export const drumPanel: PluginUiManifest = {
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
            ...(
              [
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
              ] as const
            ).map((parameter) => ({ kind: "knob" as const, parameter })),
          ],
        },
      ],
    },
  ],
};

/** Collect every plugin ID required to compile and render a snapshot with `loadBuiltins: false`. */
export function collectSnapshotPluginIds(snapshot: ProjectSnapshot): string[] {
  const ids = new Set<string>(["oxitone.limiter"]);
  for (const channel of snapshot.channels) {
    ids.add(channel.instrument.pluginId);
    for (const effect of channel.effectChain) ids.add(effect.pluginId);
  }
  for (const bus of snapshot.mixerChannels) {
    for (const effect of bus.inserts) ids.add(effect.pluginId);
  }
  return [...ids].sort();
}

/** Build and pack the local Circuit drum `.oxp` (with bundled declarative UI) for standalone tests. */
export async function buildCircuitDrumOxp(outputDir = join(outputRoot, "plugins")): Promise<RegisterOxpOptions> {
  mkdirSync(outputDir, { recursive: true });
  const target = currentTargetId();
  await execute("cargo", ["build", "--locked", "--release", "-p", "oxitone-example-drums"], { cwd: repoRoot });
  const suffix = process.platform === "darwin" ? ".dylib" : process.platform === "win32" ? ".dll" : ".so";
  const libraryPath = join(
    repoRoot,
    `target/release/${process.platform === "win32" ? "" : "lib"}oxitone_example_drums${suffix}`,
  );
  const manifestPath = join(repoRoot, "crates/example-drums/manifest.json");
  const manifest = pluginManifestSchema.parse(JSON.parse(readFileSync(manifestPath, "utf8")));
  const oxpPath = join(outputDir, "example.drums.oxp");
  await packOxp({
    outputPath: oxpPath,
    format: "solid",
    plugin: oxpPluginSpecSchema.parse({
      ...manifest,
      displayName: "Circuit Drums",
      vendor: "Oxitone",
      category: "instrument",
      license: "MPL-2.0",
    }),
    targets: [{ target, filePath: libraryPath, filename: defaultBinaryFilename("example.drums", target) }],
    ui: { declarative: drumPanel as unknown as Record<string, unknown> },
  });
  const verified = await inspectOxp(oxpPath);
  return {
    path: oxpPath,
    expectedOxpHash: verified.oxpSha256,
    expectedBinaryHash: verified.manifest.targets[target]!.sha256,
  };
}

/** Trust only the hash-pinned `.oxp` plugins produced by the explicit prepare command. */
export function horizonOxpRegistrations(): RegisterOxpOptions[] {
  const manifestPath = join(outputRoot, "oxp-manifest.json");
  if (!existsSync(manifestPath)) {
    throw new Error(
      `After the Horizon is not prepared yet (missing ${manifestPath}). Run \`pnpm example:horizon:prepare\` from the repository root first.`,
    );
  }
  const raw = JSON.parse(readFileSync(manifestPath, "utf8")) as { plugins?: unknown[] };
  if (!Array.isArray(raw.plugins) || raw.plugins.length === 0) {
    throw new Error(
      `Prepared OXP manifest is empty (${manifestPath}). Run \`pnpm example:horizon:prepare\` from the repository root.`,
    );
  }
  const registrations = raw.plugins.map((entry) => registerOxpOptionsSchema.parse(entry));
  for (const registration of registrations) {
    if (!existsSync(registration.path)) {
      throw new Error(
        `Prepared OXP plugin is missing (${registration.path}). Run \`pnpm example:horizon:prepare\` from the repository root.`,
      );
    }
  }
  return registrations;
}

export function preview(project: Project): Project {
  project.withLoadBuiltins(false).withPluginPolicy("any");
  for (const registration of horizonOxpRegistrations()) {
    project.withOxpRegistration(registration);
  }
  return project.registerPluginUi(drumPanel);
}
