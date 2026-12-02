import { execFile } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { describe, expect, it } from "vitest";

const cli = fileURLToPath(new URL("../dist/index.js", import.meta.url));
const execute = promisify(execFile);

describe("CLI soundpacks commands", () => {
  it("lists soundpacks and reports missing cache cleanly on verify", async () => {
    const emptyCache = await mkdtemp(join(tmpdir(), "oxitone-cli-sp-"));
    try {
      const listed = JSON.parse(
        (
          await execute(
            process.execPath,
            [cli, "soundpacks", "list", "--category", "piano", "--cache-dir", emptyCache],
            {
              encoding: "utf8",
            },
          )
        ).stdout,
      ) as Array<{ id: string; installed: boolean }>;
      expect(listed).toHaveLength(8);
      expect(listed.map((s) => s.id)).toContain("felt-piano");
      expect(listed.every((s) => !s.installed)).toBe(true);

      const guitars = JSON.parse(
        (
          await execute(
            process.execPath,
            [cli, "soundpacks", "list", "--category", "guitar", "--cache-dir", emptyCache],
            { encoding: "utf8" },
          )
        ).stdout,
      ) as Array<{ id: string }>;
      expect(guitars.map((g) => g.id)).toEqual(["classical-guitar", "clean-electric-guitar", "jazz-electric-guitar"]);

      const drums = JSON.parse(
        (
          await execute(
            process.execPath,
            [cli, "soundpacks", "list", "--category", "drums", "--cache-dir", emptyCache],
            { encoding: "utf8" },
          )
        ).stdout,
      ) as Array<{ id: string }>;
      expect(drums.map((d) => d.id)).toEqual([
        "studio-jazz-kit",
        "lofi-acoustic-kit",
        "vintage-rock-kit",
        "brush-indie-kit",
        "analog-808-kit",
        "synth-electro-kit",
        "world-percussion-kit",
      ]);

      const failed = await execute(
        process.execPath,
        [cli, "soundpacks", "verify", "felt-piano", "--cache-dir", emptyCache],
        { encoding: "utf8" },
      ).then(
        () => ({ code: 0, stdout: "" }),
        (err: { code?: number; stdout: string }) => ({ code: err.code ?? 1, stdout: err.stdout }),
      );
      expect(failed.code).toBe(1);
      const parsed = JSON.parse(failed.stdout) as { ok: boolean; results: Array<{ id: string; ok: boolean }> };
      expect(parsed.ok).toBe(false);
      expect(parsed.results[0]!.id).toBe("felt-piano");
      expect(parsed.results[0]!.ok).toBe(false);
    } finally {
      await rm(emptyCache, { recursive: true, force: true });
    }
  });
});
