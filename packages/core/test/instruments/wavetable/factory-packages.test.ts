import { expect, it } from "vitest";
import {
  WAVETABLE_PRESET_IDS,
  WAVETABLE_ROLES,
  createWavetableChannelPreset,
  listWavetablePresetPackages,
  listWavetablePresets,
  selectWavetablePresetPackage,
  wavetable,
  wavetablePreset,
} from "../../../src/index.js";

it("indexes the whole factory once and offers at least two sounds per role and style", () => {
  const manifests = listWavetablePresetPackages();
  const counts = {
    paperRoom: 18,
    tidalGrid: 24,
    criticalMass: 18,
    ironArc: 18,
    highline: 18,
    chromeBounce: 18,
    openSky: 22,
    essentials: 16,
    nightBus: 18,
  };
  expect(manifests).toHaveLength(Object.keys(counts).length);
  const seen = new Set<string>();
  for (const info of manifests) {
    const pack = selectWavetablePresetPackage(info.id);
    expect(pack.count).toBe(counts[info.id]);
    expect(pack.list()).toEqual(listWavetablePresets({ packageId: info.id }));
    for (const role of WAVETABLE_ROLES) {
      const sounds = pack.list({ role });
      expect(sounds).toHaveLength(info.roles[role]);
      if (info.genre) expect(sounds.length).toBeGreaterThanOrEqual(2);
      for (const sound of sounds) {
        expect(sound.role).toBe(role);
        expect(sound.genre).toBe(info.genre);
        expect(sound.packageId).toBe(info.id);
        expect(seen.has(sound.id)).toBe(false);
        seen.add(sound.id);
        expect(pack.channel(sound.id)).toEqual(createWavetableChannelPreset(sound.id));
        expect(pack.instrument(sound.id)).toEqual(wavetablePreset(sound.id));
      }
    }
  }
  expect(seen.size).toBe(170);
  expect(seen).toEqual(new Set(WAVETABLE_PRESET_IDS));
});

it("allows different packages in one genre without leaking presets between them", () => {
  const dubstep = listWavetablePresets({ genre: "dubstep" });
  expect(dubstep).toHaveLength(42);
  expect(new Set(dubstep.map((p) => p.packageId))).toEqual(new Set(["tidalGrid", "criticalMass"]));
  const dark = selectWavetablePresetPackage("criticalMass");
  const club = selectWavetablePresetPackage("tidalGrid");
  expect(dark.list({ genre: "dubstep", role: "bass" })).toHaveLength(6);
  expect(() => club.instrument("coreBreach")).toThrow(/outside package/);
  expect(() => dark.channel("floorquake")).toThrow(/outside package/);
  expect(selectWavetablePresetPackage("highline").list()).toEqual(listWavetablePresets({ genre: "progressiveHouse" }));
  expect(selectWavetablePresetPackage("chromeBounce").list()).toEqual(listWavetablePresets({ genre: "futureHouse" }));
});

it("keeps package scopes independent and rejects unknown and mismatched identifiers", () => {
  const night = selectWavetablePresetPackage("nightBus");
  const sky = selectWavetablePresetPackage("openSky");
  expect(night.list({ role: "key", category: "organ" }).map((x) => x.id)).toEqual(["garageOrgan"]);
  expect(night.list({ genre: "lofi" })).toEqual([]);
  expect(sky.list({ role: "sub" }).map((s) => s.id)).toEqual(["slowOrbit", "dropShadow"]);
  expect(() => night.channel("dropShadow")).toThrow(/outside package/);
  expect(() => night.instrument("constructor" as never)).toThrow(/Unknown/);
  expect(() => selectWavetablePresetPackage("__proto__" as never)).toThrow(/Unknown/);
  const first = night.list()[0]!;
  Object.assign(first, { name: "rewritten" });
  expect(night.list()[0]!.name).not.toBe("rewritten");
});

it("preserves other performance controls when overriding wide unison and maps bypass on the primary filter", () => {
  const patch = selectWavetablePresetPackage("openSky").instrument("satelliteRun", {
    performance: { wideUnison: false },
    filter: { type: "off" },
  });
  expect(patch.state).toMatchObject({ performance: { wideUnison: false, arp: { stepBeats: 0.25 } } });
  expect(patch.parameters["filter.type"]).toBe(3);
  expect(wavetablePreset("satelliteRun").state).toMatchObject({ performance: { wideUnison: true } });
  expect(() => wavetable({ filter2: { type: "off" as never } })).toThrow();
  expect(() => wavetable({ performance: { wideUnison: 1 as never } })).toThrow();
});
