import { existsSync, readFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { registerOxpOptionsSchema } from "@oxitone/protocol";
import { createDrumSong } from "../score/song.js";
import { drumPanel, gainPanel } from "../plugins/panels.js";

/** Build `.oxp` packages once with `pnpm example:drums`, then watch this authoring entry. */
export default function createProject() {
  return createPreviewProject("standalone");
}

export function createPreviewProject(mode: "standalone" | "routed") {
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
  // The routed preview also uses Compressor and Reverb, outside the song's OXP set.
  // Load the embedded first-party catalog there, keeping the two external packages pinned.
  project.withLoadBuiltins(mode === "routed").withPluginPolicy("any");
  for (const entry of raw.plugins) {
    const registration = registerOxpOptionsSchema.parse(entry);
    if (mode === "routed" && basename(registration.path).startsWith("oxitone.")) continue;
    project.withOxpRegistration(registration);
  }
  return project.registerPluginUi(drumPanel).registerPluginUi(gainPanel);
}
