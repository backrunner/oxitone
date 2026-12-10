import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { registerOxpOptionsSchema } from "@oxitone/protocol";
import { createDrumSong } from "../score/song.js";
import { drumPanel, gainPanel } from "../plugins/panels.js";

/** Build `.oxp` packages once with `pnpm example:drums`, then watch this authoring entry. */
export default function createProject() {
  const project = createDrumSong();
  const manifestPath = fileURLToPath(
    new URL("../../../../target/examples/drum-machine/plugins/oxp-manifest.json", import.meta.url),
  );
  if (!existsSync(manifestPath)) {
    throw new Error(
      `Midnight Circuit OXP plugins are not built yet (missing ${manifestPath}). Run \`pnpm example:drums\` first.`,
    );
  }
  const raw = JSON.parse(readFileSync(manifestPath, "utf8")) as { plugins: unknown[] };
  project.withLoadBuiltins(false).withPluginPolicy("any");
  for (const entry of raw.plugins) {
    project.withOxpRegistration(registerOxpOptionsSchema.parse(entry));
  }
  return project.registerPluginUi(drumPanel).registerPluginUi(gainPanel);
}
