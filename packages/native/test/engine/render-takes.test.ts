import { mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, expect, it } from "vitest";
import { createEngine, dispose, renderAudio } from "../../src/index.js";
import { snapshot } from "./tone.js";

let directory: string;
let engine: ReturnType<typeof createEngine>;

beforeEach(() => {
  directory = mkdtempSync(join(tmpdir(), "oxitone-takes-"));
  engine = createEngine({ audioBackend: "simulated" });
});

afterEach(() => {
  dispose(engine);
  rmSync(directory, { recursive: true, force: true });
});

it("numbers one file or an entire stem directory through the native wire boundary", () => {
  const path = join(directory, "夜航.02.wav");
  const options = { path, ifExists: "number", end: { frames: "2051" } } as const;
  writeFileSync(path, "previous");
  symlinkSync("missing", join(directory, "夜航.02-2.wav"));
  const result = renderAudio(engine, snapshot(), options);
  expect(result.files[0]?.path).toBe(join(directory, "夜航.02-3.wav"));
  expect(readFileSync(path, "utf8")).toBe("previous");
  expect(readdirSync(directory).sort()).toEqual(["夜航.02-2.wav", "夜航.02-3.wav", "夜航.02.wav"]);
  const stems = { ...options, path: join(directory, "夜航.02-stems"), stems: "tracks" } as const;
  for (const suffix of ["", "-2"]) {
    const { files } = renderAudio(engine, snapshot(), stems);
    expect(files.length).toBeGreaterThan(1);
    for (const file of files) {
      expect(file.path).toContain("夜航.02" + suffix + "-stems/");
      expect(readFileSync(file.path).toString("ascii", 8, 12)).toBe("WAVE");
    }
  }
  const explicit = renderAudio(engine, snapshot(), { ...options, ifExists: "replace" });
  expect(explicit.files[0]?.path).toBe(path);
  expect(readFileSync(path).toString("ascii", 8, 12)).toBe("WAVE");
});

it("rejects independent file targets before writing a numbered take", () => {
  const path = join(directory, "test.wav");
  for (const formats of [
    [{ format: "wav" as const, path }],
    [{ format: "wav" as const }, { format: "flac" as const }],
  ]) {
    expect(() => renderAudio(engine, snapshot(), { path, ifExists: "number", formats })).toThrow(
      expect.objectContaining({ code: "InvalidProject" }),
    );
  }
  expect(readdirSync(directory)).toEqual([]);
});
