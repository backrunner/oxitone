import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import type { PluginUiManifest, Project } from "@oxitone/core";
import { pluginManifestSchema, registerPluginOptionsSchema, type RegisterPluginOptions } from "@oxitone/protocol";
import { outputRoot } from "./paths.js";

const repoRoot = fileURLToPath(new URL("../../../", import.meta.url));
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

/** Build the local Circuit drum cdylib and return its hash-pinned registration options. */
export async function buildCircuitDrumPlugin(): Promise<RegisterPluginOptions> {
  await execute("cargo", ["build", "--locked", "--release", "-p", "oxitone-example-drums"], { cwd: repoRoot });
  const suffix = process.platform === "darwin" ? ".dylib" : ".so";
  const libraryPath = join(repoRoot, `target/release/liboxitone_example_drums${suffix}`);
  const manifestPath = join(repoRoot, "crates/example-drums/manifest.json");
  return {
    libraryPath,
    expectedHash: createHash("sha256").update(readFileSync(libraryPath)).digest("hex"),
    manifest: pluginManifestSchema.parse(JSON.parse(readFileSync(manifestPath, "utf8"))),
  };
}

/** Trust only the hash-pinned local drum library produced by the explicit prepare command. */
export function drumRegistration(): RegisterPluginOptions {
  const manifestPath = join(outputRoot, "drums.json");
  if (!existsSync(manifestPath)) {
    throw new Error(
      `After the Horizon is not prepared yet (missing ${manifestPath}). Run \`pnpm example:horizon:prepare\` from the repository root first.`,
    );
  }
  const registration = registerPluginOptionsSchema.parse(JSON.parse(readFileSync(manifestPath, "utf8")));
  if (!existsSync(registration.libraryPath)) {
    throw new Error(
      `Prepared Circuit drum plugin is missing (${registration.libraryPath}). Run \`pnpm example:horizon:prepare\` from the repository root.`,
    );
  }
  return registration;
}

export function preview(project: Project): Project {
  project.registerPlugin(drumRegistration(), { allowPlugins: "any" });
  return project.registerPluginUi(drumPanel);
}
