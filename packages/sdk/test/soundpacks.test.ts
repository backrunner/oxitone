import { expect, it } from "vitest";
import { Project } from "../src/index.js";
import {
  SOUNDPACK_IDS,
  addDrumChannel,
  addSoundpackChannel,
  bass,
  drumKit,
  guitar,
  keys,
  mallet,
  piano,
  strings,
} from "../src/soundpacks.js";

it("exports oxitone/soundpacks subpath helpers cleanly", () => {
  expect(SOUNDPACK_IDS).toContain("felt-piano");
  expect(SOUNDPACK_IDS).toContain("living-room-upright");
  expect(SOUNDPACK_IDS).toContain("steinway-grand");
  expect(SOUNDPACK_IDS).toContain("classical-guitar");
  expect(SOUNDPACK_IDS).toContain("vibraphone");

  const project = new Project({ name: "SDK Soundpacks", seed: 7 });
  const felt = addSoundpackChannel(project, "felt-piano", { keyRange: [60, 72] });
  const upright = project.addChannel({ instrument: piano(project, "upright", { keyRange: [60, 72] }) });
  const cellos = project.addChannel({ instrument: strings(project, "cello-sustain", { keyRange: [48, 60] }) });
  const nylons = project.addChannel({ instrument: guitar(project, "classical", { keyRange: [48, 72] }) });
  const jBass = project.addChannel({ instrument: bass(project, "finger", { keyRange: [36, 48] }) });
  const organ = project.addChannel({ instrument: keys(project, "pipe-organ", { keyRange: [48, 72] }) });
  const vibes = project.addChannel({ instrument: mallet(project, "vibraphone", { keyRange: [55, 76] }) });
  const kit808 = project.addChannel({ instrument: drumKit(project, "808", { cacheDir: "/tmp/oxitone-sp-mock" }) });
  const brushDrums = addDrumChannel(project, "brush", { cacheDir: "/tmp/oxitone-sp-mock" });
  expect(felt.instrument.pluginId).toBe("oxitone.multisampler");
  expect(upright.instrument.pluginId).toBe("oxitone.multisampler");
  expect(cellos.instrument.pluginId).toBe("oxitone.multisampler");
  expect(nylons.instrument.pluginId).toBe("oxitone.multisampler");
  expect(jBass.instrument.pluginId).toBe("oxitone.multisampler");
  expect(organ.instrument.pluginId).toBe("oxitone.multisampler");
  expect(vibes.instrument.pluginId).toBe("oxitone.multisampler");
  expect(kit808.instrument.pluginId).toBe("oxitone.drumkit");
  expect(brushDrums.instrument.pluginId).toBe("oxitone.drumkit");
});
