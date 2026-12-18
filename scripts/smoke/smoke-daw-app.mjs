/** Exercise a relocated app with no shell Node, checkout module path, speaker output or user projects. */
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { exportDemoKit } from "../release/daw-demo-kit.mjs";
import { editArchive } from "./daw-archive-edit.mjs";
import { captureMeters } from "./daw-meters.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));
const profile = process.argv.includes("--debug") ? "debug" : "release";
const kit = process.argv.includes("--demo-kit");
if (kit) assert.equal(profile, "release", "Capture demo media with a release build");
const source = join(root, "target", profile, "Oxitone.app");
const work = mkdtempSync(join(realpathSync(tmpdir()), "Oxitone smoke 音乐 "));
const app = join(work, "Oxitone.app");
const executable = join(app, "Contents/MacOS/Oxitone");
const report = join(root, "target/daw-review", profile);
const env = {
  HOME: process.env.HOME,
  TMPDIR: work,
  PATH: "/usr/bin:/bin:/usr/sbin:/sbin",
  OXITONE_PREVIEW_SIMULATED: "1",
  OXITONE_PREVIEW_APPEARANCE: "dark",
  OXITONE_NO_UPDATE_CHECK: "1",
};
const output = (name) => join(report, name + ".png");
const demo = join(work, "Glass Harbor.oxi");
const fresh = join(work, "夜航.oxi");
const alternate = join(work, "First take.oxi");

async function capture(name, args, overrides = {}, { testSave = false, command = executable } = {}) {
  const path = output(name);
  rmSync(path, { force: true });
  const child = spawn(command, args, {
    cwd: work,
    env: { ...env, ...overrides, OXITONE_PREVIEW_CAPTURE: path },
    stdio: ["ignore", "ignore", "pipe"],
    timeout: 120000,
    killSignal: "SIGKILL",
  });
  let log = "";
  let saved;
  let failed;
  child.stderr.setEncoding("utf8").on("data", (data) => {
    log += data;
    const address = log.match(/Oxitone document bridge · ([^\r\n]+)[\r\n]/)?.[1];
    if (testSave && !saved && address) {
      saved = editArchive(address, fresh, alternate).catch((error) => {
        failed = error;
        child.kill();
      });
    }
  });
  const code = await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("exit", resolve);
  });
  if (failed) throw failed;
  assert.equal(code, 0, log);
  assert(existsSync(path) && statSync(path).size > 10000, log);
  if (overrides.OXITONE_PREVIEW_CAPTURE_DESKTOP) {
    assert(!log.includes("Oxitone document bridge"), "No project should have run");
    assert(log.includes("Desktop " + overrides.OXITONE_PREVIEW_CAPTURE_DESKTOP + " verified"), log);
  } else assert(log.includes("Preview capture saved"), log);
  if (overrides.OXITONE_PREVIEW_CAPTURE_LAYOUT === "explore") {
    assert(log.includes("Compact clip trim and move targets verified"), log);
    assert(log.includes("Three visible oscillators and level controls verified"), log);
    assert(log.includes("Overview click, zoom, pan, instrument and archive export verified"), log);
  }
  if (overrides.OXITONE_PREVIEW_CAPTURE_LAYOUT === "performance") {
    const playback = log.match(
      /Performance capture advanced to frame \d+ xruns=\d+ faults=\d+ load=\d+\.\d+% diagnostic=\S+/,
    )?.[0];
    assert(playback, log);
    if (overrides.OXITONE_PREVIEW_CAPTURE_DEVICE === "eq") {
      const spectrum = log.match(/Channel spectrum verified · [1-9]\d* visible points on \S+/)?.[0];
      assert(spectrum, log);
      console.log(name, spectrum);
    }
    console.log(name, playback);
    assert(playback.includes(" faults=0 "), log);
    if (kit) assert(/ xruns=0 faults=0 .* diagnostic=none$/.test(playback), "Check playback before using " + name);
    if (overrides.OXITONE_PREVIEW_CAPTURE_BEATS) {
      const [, end] = overrides.OXITONE_PREVIEW_CAPTURE_BEATS.split("..").map(Number);
      const audible = Number(playback.match(/frame (\d+)/)?.[1]);
      const boundary = Math.round((end * 48000 * 60) / 108);
      assert(audible >= boundary && audible < boundary + 48000, "Expected the end of the performance take");
    }
    if (name === "wavetable") assert(log.includes("Performance device oxitone.wavetable on Felt keys"), log);
  }
  if (testSave) {
    assert(saved, log);
    const temporary = await saved;
    for (let i = 0; i < 50 && existsSync(temporary); i++) await delay(100);
    assert(!existsSync(temporary), "The app did not remove its working copy");
  }
  console.log("Verified " + name);
  return log;
}

try {
  mkdirSync(report, { recursive: true });
  execFileSync("ditto", [source, app]);
  execFileSync("codesign", ["--verify", "--strict", "--deep", app]);
  const plist = (key) =>
    execFileSync("plutil", ["-extract", key, "raw", "-o", "-", join(app, "Contents/Info.plist")], {
      encoding: "utf8",
    }).trim();
  const debug = profile === "debug";
  const declaration = debug ? "UTImportedTypeDeclarations.0" : "UTExportedTypeDeclarations.0";
  assert.equal(plist("CFBundleIdentifier"), debug ? "org.oxitone.daw.debug" : "org.oxitone.daw");
  assert.equal(plist("CFBundleDocumentTypes.0.LSHandlerRank"), debug ? "Alternate" : "Owner");
  assert.equal(plist("CFBundleDocumentTypes.0.LSItemContentTypes.0"), "org.oxitone.project");
  assert.equal(plist(declaration + ".UTTypeIdentifier"), "org.oxitone.project");
  await capture("welcome", [], { OXITONE_PREVIEW_CAPTURE_DESKTOP: "welcome" });
  await capture(
    "project",
    ["--create", fresh],
    {
      OXITONE_PREVIEW_CAPTURE_REVISION: "3",
      OXITONE_PREVIEW_CAPTURE_SAVED: "1",
      OXITONE_PREVIEW_CAPTURE_SIZE: "1060x720",
      OXITONE_PREVIEW_APPEARANCE: "light",
    },
    { testSave: true },
  );
  const unpacked = join(work, "unpacked");
  const node = join(app, "Contents/Helpers/node");
  const cli = join(app, "Contents/Resources/cli/dist/index.js");
  execFileSync(node, [cli, "unpack", fresh, "-o", unpacked], { cwd: work, env });
  const take = join(work, "alternate");
  execFileSync(node, [cli, "unpack", alternate, "-o", take], { cwd: work, env });
  const cliEnv = {
    ...env,
    OXITONE_NATIVE_PATH: join(app, "Contents/Resources/oxitone-native.node"),
    OXITONE_VST3_HOST_PATH: join(app, "Contents/Helpers/oxitone-vst3-host"),
  };
  // Read the SMF tempo event, independent of whether the editor rewrites a literal or emits configure().
  for (const [project, bpm] of [
    [take, 127],
    [unpacked, 131],
  ]) {
    const midi = join(work, bpm + ".mid");
    execFileSync(node, [cli, "export-midi", join(project, "src/song.ts"), midi], { cwd: work, env: cliEnv });
    const data = readFileSync(midi);
    assert.equal(data.subarray(0, 4).toString(), "MThd");
    const marker = data.indexOf(Buffer.from([0xff, 0x51, 3]));
    assert(marker > 0, "Expected a tempo event");
    assert(Math.abs(60_000_000 / data.readUIntBE(marker + 3, 3) - bpm) < 0.001, "Unexpected tempo after unpack");
  }
  console.log("Verified independent saves and MIDI tempos at 127 and 131 BPM");
  await capture("folder", ["--create", join(work, "Folder")]);
  assert(existsSync(join(work, "Folder/src/song.ts")));
  // The graph may arrive before the document's channel order. Wait for both
  // so the first wavetable in the demo is always the same instrument.
  const performance = { OXITONE_PREVIEW_CAPTURE_LAYOUT: "performance", OXITONE_PREVIEW_CAPTURE_SAVED: "1" };
  await capture("studio", ["--demo", demo], { ...performance, OXITONE_PREVIEW_CAPTURE_BEATS: "32..35" });
  for (const [name, appearance, device] of [
    ["studio-light", "light"],
    ["wavetable", "dark", "wavetable"],
    ["eq", "light", "eq"],
    ["tape", "dark", "tape"],
    ["reverb", "dark", "reverb"],
    ["delay", "light", "delay"],
  ]) {
    const path = join(work, name, "Glass Harbor.oxi");
    mkdirSync(join(work, name));
    await capture(name, ["--demo", path], {
      ...performance,
      OXITONE_PREVIEW_APPEARANCE: appearance,
      ...(device ? { OXITONE_PREVIEW_CAPTURE_DEVICE: device } : {}),
    });
  }
  await capture("explore", ["--demo", join(work, "Navigation.oxi")], {
    OXITONE_PREVIEW_CAPTURE_LAYOUT: "explore",
    OXITONE_PREVIEW_CAPTURE_SIZE: "1060x720",
    OXITONE_PREVIEW_APPEARANCE: "light",
  });
  const original = readFileSync(demo);
  const preview = output("read-only");
  rmSync(preview, { force: true });
  execFileSync(node, [cli, "preview", demo, "--viewer", app], {
    cwd: work,
    env: { ...cliEnv, OXITONE_PREVIEW_CAPTURE: preview },
    timeout: 120_000,
    stdio: ["ignore", "pipe", "pipe"],
  });
  assert(statSync(preview).size > 10000);
  assert.deepEqual(readFileSync(demo), original);
  console.log("Verified read-only .oxi through --viewer Oxitone.app");
  await capture("duplicate", ["--demo", demo], { OXITONE_PREVIEW_CAPTURE_DESKTOP: "error" });
  assert.deepEqual(readFileSync(demo), original);
  await capture("trust", ["--open", demo], {
    OXITONE_PREVIEW_CAPTURE_DESKTOP: "trust",
    OXITONE_PREVIEW_APPEARANCE: "light",
  });
  await capture("drop", [], {
    OXITONE_PREVIEW_CAPTURE_DESKTOP: "drop",
    OXITONE_PREVIEW_CAPTURE_DROP: demo,
    OXITONE_PREVIEW_CAPTURE_SIZE: "1060x720",
  });
  assert.deepEqual(readFileSync(demo), original);
  const finder = join(work, "finder.log");
  writeFileSync(finder, "");
  execFileSync(
    "/usr/bin/open",
    [
      "-n",
      "-W",
      "-a",
      app,
      "--stderr",
      finder,
      "--env",
      "OXITONE_PREVIEW_SIMULATED=1",
      "--env",
      "OXITONE_PREVIEW_CAPTURE=" + finder,
      "--env",
      "OXITONE_PREVIEW_CAPTURE_DESKTOP=finder",
      "--env",
      "OXITONE_PREVIEW_APPEARANCE=dark",
      demo,
    ],
    { timeout: 90000 },
  );
  const log = readFileSync(finder, "utf8").normalize();
  assert(log.includes("Finder confirmation presented for " + demo.normalize()), log);
  assert(!log.includes("Oxitone document bridge"), log);
  assert.deepEqual(readFileSync(demo), original);
  console.log("Verified Launch Services and .oxi association. Screenshots in " + report);
  if (kit) {
    const meters = await captureMeters({ work, demo, node, cli, app, env: cliEnv, capture });
    exportDemoKit({ node, cli, env: cliEnv, report, demo, meters });
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
