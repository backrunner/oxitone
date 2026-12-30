/** Start from zero tracks, exercise the actual GPUI window and render the saved source anew. */
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const profile = process.argv.includes("--release") ? "release" : "debug";
const desktop = process.argv.includes("--desktop");
const executable = join(root, "target", profile, "Oxitone.app", "Contents/MacOS/Oxitone");
const viewer = join(root, "target", profile, "Oxitone Preview.app");
const cli = join(root, "packages/cli/dist/index.js");
const review = join(root, "target/daw-review", profile);
const work = mkdtempSync(join(realpathSync(tmpdir()), "oxitone-new-"));
const env = {
  HOME: work,
  PATH: process.env.PATH,
  TMPDIR: work,
  OXITONE_PREVIEW_SIMULATED: "1",
  OXITONE_PREVIEW_CAPTURE_BACKGROUND: process.env.OXITONE_PREVIEW_CAPTURE_BACKGROUND,
  OXITONE_NO_UPDATE_CHECK: "1",
};

function run(cwd, args, overrides) {
  return execFileSync(process.execPath, [cli, ...args], {
    cwd,
    env: { ...env, ...overrides },
    encoding: "utf8",
    timeout: 90000,
  });
}

function exercise(kind) {
  const packed = kind === "oxi";
  const project = join(work, packed ? "Quiet Room.oxi" : "Quiet Room");
  const screenshot = join(review, (desktop ? "desktop-empty-" : "empty-") + kind + ".png");
  rmSync(screenshot, { force: true });
  const capture = {
    OXITONE_PREVIEW_CAPTURE: screenshot,
    OXITONE_PREVIEW_CAPTURE_REVISION: "1",
    OXITONE_PREVIEW_CAPTURE_EMPTY: "1",
    OXITONE_PREVIEW_CAPTURE_SIZE: packed ? "1060x720" : "1440x920",
    OXITONE_PREVIEW_APPEARANCE: packed ? "light" : "dark",
  };
  if (desktop) {
    execFileSync(executable, [], {
      cwd: work,
      env: { ...env, ...capture, PATH: "/usr/bin:/bin:/usr/sbin:/sbin", OXITONE_PREVIEW_CAPTURE_NEW: project },
      timeout: 90000,
    });
  } else {
    const summary = JSON.parse(run(work, ["create", project, "--template", "empty", "--bpm", "93", "--json"]));
    assert.equal(summary.kind, kind);
    assert.equal(summary.entry, "src/song.ts");
    run(work, ["daw", project, "--viewer", viewer], capture);
  }
  assert(statSync(screenshot).size > 10000);
  const folder = packed ? join(work, "unpacked") : project;
  if (packed) run(work, ["unpack", project, "-o", folder]);
  const source = readFileSync(join(folder, "src/song.ts"), "utf8");
  assert(source.includes(desktop ? "setTempo(120)" : "setTempo(93)"));
  assert.match(source, /placeOnNewTrack: "Keys"/);
  assert.match(source, /pitch: 63/);
  assert.doesNotMatch(source, /pitch: 65|patternNotes/);
  const { files } = JSON.parse(packed ? run(work, ["render", project]) : run(folder, ["render"]));
  assert.equal(files.length, 1);
  const [file] = files;
  assert.equal(file.format, "wav");
  assert.equal(file.path, packed ? join(work, "Quiet Room.wav") : join(project, "song.wav"));
  assert.equal(file.sampleRate, 48000);
  assert(Number.isFinite(file.peakDbfs) && file.peakDbfs > -50);
  const audio = readFileSync(file.path);
  assert.equal(audio.toString("ascii", 0, 4), "RIFF");
  assert.equal(audio.toString("ascii", 8, 12), "WAVE");
  assert.equal(audio.readUInt16LE(22), 2);
  return audio;
}

try {
  mkdirSync(review, { recursive: true });
  const folder = exercise("folder");
  const archive = exercise("oxi");
  assert(folder.equals(archive), "the same edits should produce identical WAVs after reopening");
  assert(!readdirSync(work, { recursive: true }).some((path) => path.endsWith(".wasm")));
  console.log(
    desktop ? "Welcome screen" : "CLI",
    "· Empty folder and .oxi passed. Identical saved-source WAVs, stereo 48 kHz. Simulated audio only.",
  );
} finally {
  rmSync(work, { recursive: true, force: true });
}
