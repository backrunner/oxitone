import { resolve } from "node:path";
import { additivePreset, effectPlugin, instrumentPlugin, Pattern, Project } from "oxitone";
import { openOxp, readOxpPreset, resolveProjectOxp } from "oxitone/oxp";
import { score } from "./score.js";

export default async function createProject() {
  const project = new Project({ name: "Velvet Attic", sampleRate: 48000, blockSize: 128, seed: 1974 });
  project.setTempo(88);

  const { dependencies } = await resolveProjectOxp(resolve(import.meta.dirname, ".."));
  const patinaDep = dependencies.find((plugin) => plugin.pluginId === "oxitone.patina");
  if (!patinaDep) throw new Error("Build the Patina OXP bundle with pnpm example:patina first.");
  const additiveDep = dependencies.find((plugin) => plugin.pluginId === "oxitone.additive");
  if (!additiveDep) throw new Error("Missing the standalone Additive instrument.");
  const patina = { id: patinaDep.pluginId, version: patinaDep.pluginVersion };
  const patinaPkg = await openOxp(patinaDep.path);

  async function flavor(id: string) {
    const preset = await readOxpPreset(patinaPkg, id);
    if (!preset?.parameters || typeof preset.parameters !== "object") {
      throw new Error(`Missing Patina preset ${id}`);
    }
    return preset.parameters as Record<string, number>;
  }

  const keys = project.addChannel({
    name: "Felt Keys",
    level: 0.38,
    pan: -0.14,
    instrument: { ...additivePreset("tineElectricPiano"), pluginVersion: additiveDep.pluginVersion },
    effectChain: [effectPlugin(patina, await flavor("velvet-felt"))],
  });

  const bass = project.addChannel({
    name: "Triode Bass",
    level: 0.42,
    instrument: { ...additivePreset("harmonicSubBass"), pluginVersion: additiveDep.pluginVersion },
    effectChain: [effectPlugin(patina, await flavor("warm-tube"))],
  });

  const drums = project.addChannel({
    name: "12-Bit Kit",
    level: 0.5,
    instrument: instrumentPlugin("example.drums", { volume: 0.86, decay: 0.92, snareSnap: 0.68 }),
    effectChain: [effectPlugin(patina, await flavor("sp-crunch"))],
  });

  const radio = project.addChannel({
    name: "Tube Radio",
    level: 0.26,
    pan: 0.24,
    instrument: { ...additivePreset("crystalGlassHarmonica"), pluginVersion: additiveDep.pluginVersion },
    effectChain: [effectPlugin(patina, await flavor("tube-radio"))],
  });

  const crush = project.addChannel({
    name: "Arcade Fill",
    level: 0.25,
    pan: -0.22,
    instrument: { ...additivePreset("woodenHollowMarimba"), pluginVersion: additiveDep.pluginVersion },
    effectChain: [effectPlugin(patina, await flavor("arcade-crush"))],
  });

  // Run Patina 100% wet on the master bus (scaling its internal stage blends
  // rather than host dry/wet mix) so turntable wow/flutter never comb-filters
  // against a fixed-latency dry path.
  project.master.inserts = [
    effectPlugin(patina, {
      ...(await flavor("dusty-vinyl")),
      driveMix: 0.42,
      timbreAmount: 0.48,
      lowCutHz: 28,
      highCutHz: 15800,
      dropout: 0.06,
      noiseLevel: 0.09,
      wow: 0.08,
      flutter: 0.04,
      width: 0.96,
    }),
  ];

  const parts = score();
  for (const [part, channel] of Object.entries({ keys, bass, drums, radio, crush })) {
    const notes = parts[part as keyof typeof parts];
    project
      .addTrack(channel.name!)
      .use(channel)
      .add(new Pattern({ lengthBeats: 32, notes }))
      .at({ bar: 1 });
  }

  return project;
}
