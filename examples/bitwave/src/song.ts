import { resolve } from "node:path";
import { instrumentPlugin, Pattern, Project } from "oxitone";
import { openOxp, readOxpPreset, resolveProjectOxp } from "oxitone/oxp";
import { score } from "./score.ts";

export default async function createProject() {
  return starHop({});
}

type Color = Partial<Record<"warmth" | "driveDb" | "toneHz" | "crush" | "bits" | "crushHz", number>>;

export async function bitwaveBank(color: Color = {}) {
  const { dependencies } = await resolveProjectOxp(resolve(import.meta.dirname, ".."));
  const dependency = dependencies.find((plugin) => plugin.pluginId === "oxitone.bitwave");
  if (!dependency) throw new Error("Build the Bitwave OXP with pnpm example:bitwave first.");
  const chip = await openOxp(dependency.path);
  async function patch(id: string) {
    const preset = await readOxpPreset(chip, id);
    if (!preset?.parameters || typeof preset.parameters !== "object") throw new Error(`Missing Bitwave preset ${id}`);
    return { ...(preset.parameters as Record<string, number>), ...color };
  }
  return { patch, bitwave: { id: dependency.pluginId, version: dependency.pluginVersion } };
}

export async function starHop(color: Color) {
  const project = new Project({ name: "Star Hop", sampleRate: 48000, blockSize: 128, seed: 8 });
  project.setTempo(156);
  const { patch, bitwave } = await bitwaveBank(color);

  const lead = project.addChannel({
    name: "Beacon",
    level: 0.78,
    instrument: instrumentPlugin(bitwave, await patch("beacon")),
  });
  const reply = project.addChannel({
    name: "Answer",
    level: 0.55,
    pan: 0.22,
    instrument: instrumentPlugin(bitwave, await patch("pin")),
  });
  const bass = project.addChannel({
    name: "Triangle",
    level: 0.98,
    instrument: instrumentPlugin(bitwave, await patch("deep")),
  });
  const chords = project.addChannel({
    name: "Keys",
    level: 0.58,
    pan: -0.18,
    instrument: instrumentPlugin(bitwave, await patch("glass")),
  });
  const arp = project.addChannel({
    name: "Orbit",
    level: 0.46,
    pan: -0.25,
    instrument: instrumentPlugin(bitwave, {
      ...(await patch("orbit")),
      arpRate: 20.8,
    }),
  });
  const kick = project.addChannel({
    name: "Kick",
    level: 0.94,
    instrument: instrumentPlugin(bitwave, await patch("kick")),
  });
  const snare = project.addChannel({
    name: "Snare",
    level: 0.66,
    instrument: instrumentPlugin(bitwave, await patch("snare")),
  });
  const hat = project.addChannel({
    name: "Hat",
    level: 0.36,
    pan: 0.16,
    instrument: instrumentPlugin(bitwave, await patch("hat")),
  });
  const fx = project.addChannel({
    name: "Signal",
    level: 0.57,
    instrument: instrumentPlugin(bitwave, await patch("signal")),
  });

  const parts = score();
  for (const [part, channel] of Object.entries({ lead, reply, bass, chords, arp, kick, snare, hat, fx })) {
    const notes = parts[part as keyof typeof parts];
    const phrase = new Pattern({ lengthBeats: 48, notes });
    project.addTrack(channel.name!).use(channel).add(phrase).at({ bar: 1 });
  }
  return project;
}
