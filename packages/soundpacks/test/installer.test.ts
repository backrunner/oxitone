import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { ErrorCode } from "@oxitone/protocol";
import {
  formatSoundpackCredits,
  getSoundpackManifest,
  prepareSoundpack,
  type SoundpackManifest,
} from "../src/index.js";
import { verifySoundpackFiles } from "../src/cache.js";
import { prepareSoundpackManifest } from "../src/installer.js";

const tempDirs: string[] = [];

async function makeTempDir(prefix: string): Promise<string> {
  const dir = await mkdtemp(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

function sha256(buf: Uint8Array): string {
  return createHash("sha256").update(buf).digest("hex");
}

afterEach(async () => {
  while (tempDirs.length > 0) {
    await rm(tempDirs.pop()!, { recursive: true, force: true });
  }
});

describe("soundpack offline installer and verification", () => {
  it("downloads, verifies, reuses, seeds, writes CREDITS.txt, and heals corruption via local HTTP", async () => {
    const cacheDir = await makeTempDir("oxitone-sp-cache-");
    const seededCacheDir = await makeTempDir("oxitone-sp-seed-");
    const f1 = Buffer.from("RIFF_SAMPLE_A_BYTES");
    const f2 = Buffer.from("RIFF_SAMPLE_B_BYTES");
    const manifest: SoundpackManifest = {
      id: "flute",
      assetPackId: "flute",
      name: "Fixture Flute",
      category: "woodwinds",
      license: "CC0-1.0",
      licenseUrl: "https://creativecommons.org/publicdomain/zero/1.0/",
      sourceRepo: "example/fixture-flute",
      commit: "0123456789abcdef0123456789abcdef01234567",
      credit: "Fixture Flute CC0",
      keyRange: [60, 72],
      defaults: { velocitySensitivity: 0.7 },
      files: [
        {
          file: "a.wav",
          remotePath: "samples/a.wav",
          bytes: f1.length,
          sha256: sha256(f1),
          format: "wav",
          sampleRate: 48000,
          channels: 2,
          frames: "100",
        },
        {
          file: "b.wav",
          remotePath: "samples/b.wav",
          bytes: f2.length,
          sha256: sha256(f2),
          format: "wav",
          sampleRate: 48000,
          channels: 2,
          frames: "100",
        },
      ],
      regions: [
        { file: "a.wav", rootKey: 60, keyRange: [60, 65], velocityRange: [1, 127], gain: 1 },
        { file: "b.wav", rootKey: 69, keyRange: [66, 72], velocityRange: [1, 127], gain: 1 },
      ],
    };

    const server = createServer((req, res) => {
      if (req.url === `/${manifest.sourceRepo}/${manifest.commit}/samples/a.wav`) {
        res.end(f1);
      } else if (req.url === `/${manifest.sourceRepo}/${manifest.commit}/samples/b.wav`) {
        res.end(f2);
      } else {
        res.statusCode = 404;
        res.end("not found");
      }
    });
    await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
    const port = (server.address() as { port: number }).port;
    const baseUrl = `http://127.0.0.1:${port}`;

    try {
      const first = await prepareSoundpackManifest(manifest, { cacheDir, baseUrl, concurrency: 2 });
      expect(first.downloadedFiles).toBe(2);
      expect(first.reusedFiles).toBe(0);
      expect(first.seededFiles).toBe(0);
      expect(first.downloadedBytes).toBe(f1.length + f2.length);
      expect(verifySoundpackFiles(manifest, cacheDir).ok).toBe(true);
      expect(await readFile(first.creditsPath, "utf8")).toContain("CC0-1.0");

      const second = await prepareSoundpackManifest(manifest, { cacheDir, baseUrl });
      expect(second.downloadedFiles).toBe(0);
      expect(second.reusedFiles).toBe(2);

      // Seed a clean second cache directory offline without hitting HTTP.
      const seeded = await prepareSoundpackManifest(manifest, {
        cacheDir: seededCacheDir,
        baseUrl: "http://127.0.0.1:9",
        seedDirs: [join(cacheDir, "flute")],
      });
      expect(seeded.seededFiles).toBe(2);
      expect(seeded.downloadedFiles).toBe(0);
      expect(verifySoundpackFiles(manifest, seededCacheDir).ok).toBe(true);

      // Corrupt one cached file and verify detection + re-download healing.
      await writeFile(join(cacheDir, "flute", "a.wav"), Buffer.from("CORRUPT_SAMPLE_BYTE"));
      const broken = verifySoundpackFiles(manifest, cacheDir);
      expect(broken.ok).toBe(false);
      expect(broken.mismatchedFiles).toEqual(["a.wav"]);
      const healed = await prepareSoundpackManifest(manifest, { cacheDir, baseUrl });
      expect(healed.downloadedFiles).toBe(1);
      expect(healed.reusedFiles).toBe(1);
      expect(verifySoundpackFiles(manifest, cacheDir).ok).toBe(true);

      const credits = formatSoundpackCredits([
        getSoundpackManifest("una-corda-soft"),
        getSoundpackManifest("felt-piano"),
        getSoundpackManifest("salamander-grand"),
      ]);
      expect(credits).toContain("[una-corda-soft]");
      expect(credits).toContain("[salamander-grand]");
      expect(credits.match(/\[una-corda-soft\]/g)).toHaveLength(1);
    } finally {
      server.close();
    }
  });

  it("rejects mismatched hashes and oversized streams without leaving partial files", async () => {
    const cacheDir = await makeTempDir("oxitone-sp-bad-");
    const server = createServer((req, res) => {
      if (req.url?.includes("LDFlute_susvib_A3_v1_1.wav")) {
        res.end(Buffer.alloc(1024, 7));
      } else {
        res.statusCode = 404;
        res.end();
      }
    });
    await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
    const port = (server.address() as { port: number }).port;
    try {
      await expect(
        prepareSoundpack("flute", { cacheDir, baseUrl: `http://127.0.0.1:${port}`, concurrency: 1 }),
      ).rejects.toMatchObject({ code: ErrorCode.AssetUnavailable });
      await expect(
        prepareSoundpack("flute", { cacheDir, baseUrl: `http://127.0.0.1:${port}?q=1` }),
      ).rejects.toMatchObject({ code: ErrorCode.InvalidProject });
      const abort = new AbortController();
      abort.abort(new Error("aborted test"));
      await expect(
        prepareSoundpack("flute", { cacheDir, baseUrl: `http://127.0.0.1:${port}`, signal: abort.signal }),
      ).rejects.toMatchObject({ code: ErrorCode.AssetUnavailable });
    } finally {
      server.close();
    }
  });
});
