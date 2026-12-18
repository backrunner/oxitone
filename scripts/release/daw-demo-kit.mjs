/** Collect only the native demo windows. Never package test paths, logs or user documents. */
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync } from "node:fs";
import { join } from "node:path";

const workspace = [
  ["welcome", "Welcome"],
  ["studio", "Workspace - Dark"],
  ["studio-light", "Workspace - Light"],
  ["wavetable", "Wavetable"],
  ["eq", "EQ"],
  ["tape", "Tape"],
  ["delay", "Delay"],
  ["reverb", "Reverb"],
];

export function exportDemoKit({ node, cli, env, report, demo, meters }) {
  const stage = mkdtempSync(join(report, ".media-"));
  const song = "Glass Harbor";
  const directory = join(stage, song);
  try {
    mkdirSync(join(directory, "Audio"), { recursive: true });
    mkdirSync(join(directory, "Screenshots"));
    const project = song + ".oxi";
    copyFileSync(demo, join(directory, project));
    const run = (...args) =>
      JSON.parse(execFileSync(node, [cli, ...args], { cwd: directory, env, encoding: "utf8", timeout: 180000 }));
    const audio = run("render", project, "Audio/Glass Harbor.wav").files[0];
    const midi = run("export-midi", project, "Audio/Glass Harbor.mid");
    assert(audio.durationSeconds > 0 && Number.isFinite(audio.peakDbfs), "Missing demo audio");
    assert.equal(midi.diagnostics.noteTrackCount, 8);
    const metered = "Glass Harbor - Meters.oxi";
    copyFileSync(meters.project, join(directory, metered));
    const renders = { wav: "render", mid: "export-midi" };
    for (const [suffix, command] of Object.entries(renders)) {
      const reference = readFileSync(join(directory, "Audio", song + "." + suffix));
      const target = join(stage, "meters." + suffix);
      run(command, metered, target);
      assert(reference.equals(readFileSync(target)), "Meter inserts changed the " + suffix + " output");
    }
    console.log("Verified Master analyzer project · WAV and MIDI match the original");
    const images = [...workspace, ...meters.images];
    for (const [name, label] of images) {
      const file = join(report, name + ".png");
      assert.equal(readFileSync(file).subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
      copyFileSync(file, join(directory, "Screenshots", label + ".png"));
    }
    const zip = join(stage, "media.zip");
    execFileSync("/usr/bin/ditto", ["-c", "-k", "--norsrc", "--noextattr", "--keepParent", directory, zip]);
    execFileSync("/usr/bin/unzip", ["-tq", zip]);
    const target = join(report, song + " Demo.zip");
    renameSync(zip, target);
    console.log(`Demo bundle · ${audio.durationSeconds.toFixed(2)} s · ${images.length} native windows · ${target}`);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}
