import { execFile, execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { afterEach, beforeEach, expect, it } from "vitest";
import { ProjectDocument } from "../../src/source/index.js";

const cli = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
let root: string;
beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "oxitone-create-"));
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

function run(cwd: string, ...args: string[]) {
  return execFileSync(process.execPath, [cli, ...args], { cwd, encoding: "utf8" });
}

function fail(cwd: string, ...args: string[]) {
  const result = spawnSync(process.execPath, [cli, ...args], { cwd, encoding: "utf8", timeout: 10000 });
  expect(result.error).toBeUndefined();
  expect([1, 2]).toContain(result.status);
  return result.stderr;
}

it("provides a noninteractive path, refuses partial options and never prompts when piped", () => {
  expect(run(root, "create", "--help")).toContain("--template starter|empty");
  expect(fail(root, "create")).toContain("Supply a project path");
  for (const flags of [["--template", "broken"], ["--bpm", "1"], ["--bpm", "Infinity"], ["--force"], ["extra"]]) {
    expect(JSON.parse(fail(root, "create", "blocked", "--json", ...flags)).message).toBeTruthy();
  }
  expect(readdirSync(root)).toEqual([]);
  const summary = JSON.parse(run(root, "create", "--yes", "--json"));
  expect(summary).toMatchObject({ kind: "folder", entry: "src/song.ts", template: "starter", bpm: 120 });
  expect(summary.path.endsWith("/my-song")).toBe(true);
  const before = readFileSync(join(summary.path, summary.entry), "utf8");
  expect(fail(root, "create", "my-song", "--template", "empty")).toContain("empty directory");
  expect(readFileSync(join(summary.path, summary.entry), "utf8")).toBe(before);
});

it("opens an editable empty arrangement and explains the missing clip before export", async () => {
  const dir = join(root, "First Take");
  const result = run(root, "create", dir, "--template", "empty", "--bpm", "87.5");
  expect(result).toContain("87.5 BPM");
  expect(result).not.toContain("oxitone render");
  const doc = await ProjectDocument.open({ entry: dir });
  try {
    expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
    expect(doc.frame?.snapshot.tracks).toHaveLength(0);
    expect(doc.frame?.snapshot.name).toBe("First Take");
    expect(readFileSync(join(dir, "src/song.ts"), "utf8")).toContain("setTempo(87.5)");
  } finally {
    doc.close();
  }
  expect(JSON.parse(fail(dir, "render")).message).toContain("Place a pattern");
  expect(existsSync(join(dir, "song.wav"))).toBe(false);
  expect(readdirSync(dir).some((path) => path.startsWith(".oxitone-render-"))).toBe(false);
});

it("publishes simultaneous exports to distinct paths and never reports temporary files", async () => {
  const cwd = join(root, "Parallel");
  run(root, "create", cwd);
  const take = async (depth: number) => {
    const result = await promisify(execFile)(process.execPath, [cli, "render", "--bit-depth", String(depth)], { cwd });
    const file = JSON.parse(result.stdout).files[0];
    expect(file.bitDepth).toBe(depth);
    expect(readFileSync(file.path).readUInt16LE(34)).toBe(depth);
    return file.path;
  };
  const [first, second] = await Promise.all([take(16), take(24)]);
  expect(first).not.toBe(second);
  expect(
    readdirSync(cwd)
      .filter((name) => name.endsWith(".wav"))
      .sort(),
  ).toEqual(["song-2.wav", "song.wav"]);
  for (const folder of ["song-stems", "song-2-stems"]) {
    const { files } = JSON.parse(run(cwd, "render", "--stems", "tracks"));
    expect(files.length).toBeGreaterThan(1);
    for (const file of files) {
      expect(file.path).toContain("/" + folder + "/");
      expect(readFileSync(file.path).toString("ascii", 8, 12)).toBe("WAVE");
    }
  }
  expect(readdirSync(cwd).some((path) => path.startsWith(".oxitone-render-"))).toBe(false);
}, 60000);

it("renders one offline master by default and preserves previous takes, links and source files", () => {
  const dir = join(root, "First Take");
  run(root, "create", dir);
  const first = JSON.parse(run(dir, "render"));
  expect(first.files).toHaveLength(1);
  expect(first.files[0]).toMatchObject({ format: "wav", sampleRate: 48000 });
  expect(first.files[0].peakDbfs).toBeGreaterThan(-50);
  const wav = readFileSync(join(dir, "song.wav"));
  expect(wav.toString("ascii", 8, 12)).toBe("WAVE");
  expect(readdirSync(dir, { recursive: true }).filter((s) => /\.(wasm|m?js|wav)$/.test(String(s)))).toEqual([
    "song.wav",
  ]);
  writeFileSync(join(dir, "song.wav"), "previous");
  symlinkSync("missing.wav", join(dir, "song-2.wav"));
  run(root, "render", join(dir, "src/song.ts"));
  expect(readFileSync(join(dir, "song-3.wav")).equals(wav)).toBe(true);
  expect(readFileSync(join(dir, "song.wav"), "utf8")).toBe("previous");
  expect(existsSync(join(dir, "missing.wav"))).toBe(false);
  expect(fail(dir, "render", "src/song.ts", "song.wasm")).toContain("audio extension");
  expect(fail(dir, "render", "src/song.ts", "src/song.ts")).toContain("audio extension");
  expect(existsSync(join(dir, "song.wasm"))).toBe(false);
  writeFileSync(join(dir, "src/song.ts"), 'throw new Error("source executed")');
  expect(fail(root, "render", dir)).toContain("trusted folder");
  writeFileSync(join(dir, "oxitone.project.json"), "{}");
  expect(fail(dir, "render")).not.toContain("source executed");
}, 60000);

it("renders the archive alongside the original and honors explicit alternate formats", () => {
  const file = "Kai's 曲.oxi";
  const summary = JSON.parse(run(root, "create", file, "--bpm", "130.5", "--json"));
  expect(summary).toMatchObject({ kind: "oxi", bpm: 130.5 });
  const before = readFileSync(summary.path);
  run(root, "render", file);
  expect(readFileSync(join(root, "Kai's 曲.wav")).toString("ascii", 0, 4)).toBe("RIFF");
  run(root, "render", file, "--format", "flac");
  expect(readFileSync(join(root, "Kai's 曲.flac")).toString("ascii", 0, 4)).toBe("fLaC");
  expect(readFileSync(summary.path).equals(before)).toBe(true);
  expect(readdirSync(root)).toHaveLength(3);
}, 60000);
