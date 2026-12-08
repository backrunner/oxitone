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
  synth,
  woodwind,
} from "../src/soundpacks.js";

it("exports oxitone/soundpacks subpath helpers cleanly", () => {
  expect(SOUNDPACK_IDS).toContain("felt-piano");
  expect(SOUNDPACK_IDS).toContain("pop-grand");
  expect(SOUNDPACK_IDS).toContain("concert-hall-grand");
  expect(SOUNDPACK_IDS).toContain("kawai-grand");
  expect(SOUNDPACK_IDS).toContain("cp80-electric-grand");
  expect(SOUNDPACK_IDS).toContain("rhodes-stage");
  expect(SOUNDPACK_IDS).toContain("wurlitzer-ep200");
  expect(SOUNDPACK_IDS).toContain("pianet-t");
  expect(SOUNDPACK_IDS).toContain("tx81z-piano");
  expect(SOUNDPACK_IDS).toContain("living-room-upright");
  expect(SOUNDPACK_IDS).toContain("steinway-grand");
  expect(SOUNDPACK_IDS).toContain("classical-guitar");
  expect(SOUNDPACK_IDS).toContain("vibraphone");

  const project = new Project({ name: "SDK Soundpacks", seed: 7 });
  const felt = addSoundpackChannel(project, "felt-piano", { keyRange: [60, 72] });
  const pop = project.addChannel({ instrument: piano(project, "pop", { keyRange: [60, 72] }) });
  const hall = project.addChannel({ instrument: piano(project, "hall", { keyRange: [60, 72] }) });
  const kawai = project.addChannel({ instrument: piano(project, "kawai", { keyRange: [60, 72] }) });
  const cp80 = project.addChannel({ instrument: piano(project, "cp80", { keyRange: [60, 72] }) });
  const rhodes = project.addChannel({ instrument: piano(project, "rhodes", { keyRange: [60, 72] }) });
  const wurli = project.addChannel({ instrument: piano(project, "wurli", { keyRange: [60, 72] }) });
  const pianet = project.addChannel({ instrument: piano(project, "pianet", { keyRange: [60, 72] }) });
  const tx81z = project.addChannel({ instrument: piano(project, "tx81z", { keyRange: [60, 72] }) });
  const upright = project.addChannel({ instrument: piano(project, "upright", { keyRange: [60, 72] }) });
  const cellos = project.addChannel({ instrument: strings(project, "cello-sustain", { keyRange: [48, 60] }) });
  const nylons = project.addChannel({ instrument: guitar(project, "classical", { keyRange: [48, 72] }) });
  const jBass = project.addChannel({ instrument: bass(project, "finger", { keyRange: [36, 48] }) });
  const organ = project.addChannel({ instrument: keys(project, "pipe-organ", { keyRange: [48, 72] }) });
  const vibes = project.addChannel({ instrument: mallet(project, "vibraphone", { keyRange: [55, 76] }) });
  const kit808 = project.addChannel({ instrument: drumKit(project, "808", { cacheDir: "/tmp/oxitone-sp-mock" }) });
  const rockDrums = addDrumChannel(project, "modern-rock", { cacheDir: "/tmp/oxitone-sp-mock" });
  const brushDrums = addDrumChannel(project, "brush", { cacheDir: "/tmp/oxitone-sp-mock" });
  const obBrass = project.addChannel({ instrument: synth(project, "analog-brass", { keyRange: [48, 72] }) });
  const altoSax = project.addChannel({ instrument: woodwind(project, "alto-sax", { keyRange: [55, 72] }) });
  const handpanCh = project.addChannel({ instrument: mallet(project, "handpan") });
  expect(felt.instrument.pluginId).toBe("oxitone.multisampler");
  expect(pop.instrument.pluginId).toBe("oxitone.multisampler");
  expect(hall.instrument.pluginId).toBe("oxitone.multisampler");
  expect(kawai.instrument.pluginId).toBe("oxitone.multisampler");
  expect(cp80.instrument.pluginId).toBe("oxitone.multisampler");
  expect(rhodes.instrument.pluginId).toBe("oxitone.multisampler");
  expect(wurli.instrument.pluginId).toBe("oxitone.multisampler");
  expect(pianet.instrument.pluginId).toBe("oxitone.multisampler");
  expect(tx81z.instrument.pluginId).toBe("oxitone.multisampler");
  expect(upright.instrument.pluginId).toBe("oxitone.multisampler");
  expect(cellos.instrument.pluginId).toBe("oxitone.multisampler");
  expect(nylons.instrument.pluginId).toBe("oxitone.multisampler");
  expect(jBass.instrument.pluginId).toBe("oxitone.multisampler");
  expect(organ.instrument.pluginId).toBe("oxitone.multisampler");
  expect(vibes.instrument.pluginId).toBe("oxitone.multisampler");
  expect(obBrass.instrument.pluginId).toBe("oxitone.multisampler");
  expect(altoSax.instrument.pluginId).toBe("oxitone.multisampler");
  expect(handpanCh.instrument.pluginId).toBe("oxitone.multisampler");
  expect(kit808.instrument.pluginId).toBe("oxitone.drumkit");
  expect(rockDrums.instrument.pluginId).toBe("oxitone.drumkit");
  expect(brushDrums.instrument.pluginId).toBe("oxitone.drumkit");
});
