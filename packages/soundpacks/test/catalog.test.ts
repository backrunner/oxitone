import { mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import {
  SOUNDPACK_IDS,
  getSoundpackManifest,
  listSoundpacks,
  resolveSoundpackCacheDir,
  soundpackAssetPath,
  verifySoundpack,
} from "../src/index.js";
import { statRegularFile } from "../src/cache.js";

const tempDirs: string[] = [];

async function makeTempDir(prefix: string): Promise<string> {
  const dir = await mkdtemp(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

afterEach(async () => {
  while (tempDirs.length > 0) {
    await rm(tempDirs.pop()!, { recursive: true, force: true });
  }
});

describe("soundpack catalog and manifest integrity", () => {
  it("exposes 81 valid manifests with pinned licenses and disjoint key/velocity regions", () => {
    expect(SOUNDPACK_IDS).toHaveLength(81);
    const list = listSoundpacks({ cacheDir: "/nonexistent-oxitone-soundpacks-test" });
    expect(list).toHaveLength(81);
    expect(list.filter((s) => s.license === "CC0-1.0")).toHaveLength(69);
    expect(list.filter((s) => s.license === "CC-BY-3.0").map((s) => s.id)).toEqual([
      "salamander-grand",
      "cp80-electric-grand",
      "wurlitzer-ep200",
      "pianet-t",
    ]);
    expect(list.filter((s) => s.license === "CC-BY-4.0").map((s) => s.id)).toEqual([
      "pop-grand",
      "concert-hall-grand",
      "rhodes-stage",
      "soprano-saxophone",
      "alto-saxophone",
      "baritone-saxophone",
      "modern-rock-kit",
    ]);
    expect(list.filter((s) => s.license === "Unlicense").map((s) => s.id)).toEqual(["modern-edm-kit"]);
    expect(list.every((s) => !s.installed)).toBe(true);
    const drums = list.filter((s) => s.category === "drums");
    expect(drums.map((s) => s.id)).toEqual([
      "studio-jazz-kit",
      "lofi-acoustic-kit",
      "vintage-rock-kit",
      "brush-indie-kit",
      "analog-808-kit",
      "synth-electro-kit",
      "world-percussion-kit",
      "modern-edm-kit",
      "modern-rock-kit",
    ]);
    expect(list.filter((s) => s.category === "synth").map((s) => s.id)).toEqual([
      "analog-brass",
      "string-machine",
      "synth-choir",
      "sweep-pad",
    ]);
    expect(drums.every((s) => s.assetPackId === s.id && s.fileCount > 0 && s.regionCount > 0)).toBe(true);
    expect(drums.find((s) => s.id === "studio-jazz-kit")?.sourceRepo).toBe("sfzinstruments/virtuosity_drums");
    expect(drums.find((s) => s.id === "lofi-acoustic-kit")?.sourceRepo).toBe("sfzinstruments/virtuosity_drums");

    for (const id of SOUNDPACK_IDS) {
      const m = getSoundpackManifest(id);
      expect(m.regions.length).toBeGreaterThanOrEqual(1);
      expect(m.regions.length).toBeLessThanOrEqual(256);
      expect(m.commit).toMatch(/^[0-9a-f]{40}$/);
      const fileSet = new Set(m.files.map((f) => f.file));
      expect(fileSet.size).toBe(m.files.length);

      const cells = new Uint8Array(128 * 128);
      for (const region of m.regions) {
        expect(fileSet.has(region.file)).toBe(true);
        const [lo, hi] = region.keyRange;
        const [soft, loud] = region.velocityRange;
        expect(lo).toBeLessThanOrEqual(hi);
        expect(soft).toBeGreaterThanOrEqual(1);
        expect(loud).toBeLessThanOrEqual(127);
        expect(soft).toBeLessThanOrEqual(loud);
        expect(region.gain).toBeGreaterThanOrEqual(0);
        expect(region.gain).toBeLessThanOrEqual(4);
        for (let k = lo; k <= hi; k++) {
          for (let v = soft; v <= loud; v++) {
            expect(cells[k * 128 + v]).toBe(0);
            cells[k * 128 + v] = 1;
          }
        }
      }
    }

    const felt = getSoundpackManifest("felt-piano");
    const soft = getSoundpackManifest("una-corda-soft");
    expect(felt.assetPackId).toBe(soft.assetPackId);
    expect(felt.license).toBe("CC0-1.0");

    expect(getSoundpackManifest("pop-grand").files).toHaveLength(150);
    expect(getSoundpackManifest("concert-hall-grand").files).toHaveLength(150);
    expect(getSoundpackManifest("kawai-grand").license).toBe("CC0-1.0");
    expect(getSoundpackManifest("cp80-electric-grand").files).toHaveLength(81);
    expect(getSoundpackManifest("rhodes-stage").files).toHaveLength(65);
    expect(getSoundpackManifest("wurlitzer-ep200").files).toHaveLength(42);
    expect(getSoundpackManifest("pianet-t").files).toHaveLength(33);
    expect(getSoundpackManifest("tx81z-piano").files).toHaveLength(66);
    expect(getSoundpackManifest("baritone-saxophone").regions).toHaveLength(102);
    expect(getSoundpackManifest("modern-rock-kit").sourceRepo).toBe("sfzinstruments/WilkinsonAudio.NakedDrums");
    expect(getSoundpackManifest("accordion").defaults.transpose).toBe(-0.25);
    expect(getSoundpackManifest("growl-bass").keyRange).toEqual([21, 67]);
    expect(getSoundpackManifest("analog-brass").sourceRepo).toBe("User1362/cc0-obxf-multisamples");
  });

  it("rejects invalid cacheDir paths and path-traversal file or assetPackId names", async () => {
    expect(() => resolveSoundpackCacheDir("")).toThrowError();
    expect(() => resolveSoundpackCacheDir("bad\0path")).toThrowError();
    expect(() => soundpackAssetPath("/tmp/cache", "flute", "../escape.wav")).toThrowError();
    expect(() => soundpackAssetPath("/tmp/cache", "../escape" as never, "a.wav")).toThrowError();
    expect(() => soundpackAssetPath("/tmp/cache", "BAD_ID" as never, "a.wav")).toThrowError();
    expect(() => soundpackAssetPath("/tmp/cache", "flute", "/abs.wav")).toThrowError();
    expect(() => soundpackAssetPath("/tmp/cache", "flute", "sub\\win.wav")).toThrowError();
    expect(() => verifySoundpack("unknown-pack" as never)).toThrowError();

    const dir = await makeTempDir("oxitone-sp-sym-");
    const target = join(dir, "real.wav");
    const link = join(dir, "link.wav");
    await writeFile(target, Buffer.from("RIFF"));
    await symlink(target, link);
    expect(statRegularFile(target)).toBeDefined();
    expect(statRegularFile(link)).toBeUndefined();
  });
});
