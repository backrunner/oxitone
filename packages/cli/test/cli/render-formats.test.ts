import { execFile } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { describe, expect, it } from "vitest";
import { Pattern, Project } from "@oxitone/core";

const cli = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
const execute = promisify(execFile);

async function runCli(cwd: string, ...args: string[]) {
  const { stdout } = await execute(process.execPath, [cli, ...args], { cwd, encoding: "utf8" });
  return JSON.parse(stdout);
}

function cliFailure(cwd: string, ...args: string[]) {
  return execute(process.execPath, [cli, ...args], { cwd, encoding: "utf8" }).then(
    () => ({ status: 0 as number | string | undefined }),
    (err: { code?: number | string }) => ({ status: err.code }),
  );
}

describe("CLI multi-format audio render", () => {
  it("exports flac/mp3/ogg (+m4a/aac on macOS), honors quality flags and stems, and rejects invalid args", async () => {
    const root = await mkdtemp(join(tmpdir(), "oxitone-cli-formats-"));
    try {
      const project = new Project({ seed: 5 });
      project.setTempo(120);
      const ch = project.addChannel({ name: "synth" });
      project
        .addTrack("lead")
        .use(ch)
        .add(new Pattern({ lengthBeats: 1, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.9 }] }))
        .at({ bar: 1 });
      const projDir = join(root, "song");
      await project.save(projDir);

      const flac = await runCli(
        root,
        "render",
        projDir,
        "out.flac",
        "--sample-rate",
        "192000",
        "--bit-depth",
        "24",
        "--compression-level",
        "4",
        "--resample-quality",
        "512-sinc",
      );
      expect(flac.files[0]).toMatchObject({ format: "flac", sampleRate: 192_000 });
      expect(readFileSync(join(root, "out.flac")).subarray(0, 4).toString("ascii")).toBe("fLaC");

      const mp3 = await runCli(root, "render", projDir, "out.mp3", "--bitrate-kbps", "192");
      expect(mp3.files[0]).toMatchObject({ format: "mp3", sampleRate: 48_000 });
      expect(existsSync(join(root, "out.mp3"))).toBe(true);

      const ogg = await runCli(root, "render", projDir, "out.ogg", "--quality", "0.6");
      expect(ogg.files[0]).toMatchObject({ format: "ogg", sampleRate: 48_000 });
      expect(readFileSync(join(root, "out.ogg")).subarray(0, 4).toString("ascii")).toBe("OggS");

      if (process.platform === "darwin") {
        const m4a = await runCli(root, "render", projDir, "out.m4a", "--bitrate-kbps", "192");
        expect(m4a.files[0]).toMatchObject({ format: "m4a", sampleRate: 48_000 });
        expect(readFileSync(join(root, "out.m4a")).subarray(4, 8).toString("ascii")).toBe("ftyp");

        const aac = await runCli(root, "render", projDir, "out.aac", "--bitrate-kbps", "160");
        expect(aac.files[0]).toMatchObject({ format: "aac", sampleRate: 48_000 });
        expect(existsSync(join(root, "out.aac"))).toBe(true);
      }

      const stems = await runCli(root, "render", projDir, "stems", "--stems", "tracks", "--format", "flac");
      expect(stems.files).toHaveLength(2);
      expect(
        stems.files.every(
          (f: { format: string; path: string }) => f.format === "flac" && existsSync(resolve(root, f.path)),
        ),
      ).toBe(true);

      const badFmt = await cliFailure(root, "render", projDir, "bad.wav", "--format", "bogus");
      expect(badFmt.status).toBe(2);
      const badQuality = await cliFailure(root, "render", projDir, "bad2.wav", "--resample-quality", "bogus");
      expect(badQuality.status).toBe(2);
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  }, 60_000);
});
