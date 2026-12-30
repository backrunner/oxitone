/** Observe the Release window's Tape repaint cadence with simulated output.
 * Run on an unlocked desktop. The normal probe never synthesizes display frames.
 */
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, realpathSync, rmSync, statSync } from "node:fs";
import { cpus, release, tmpdir } from "node:os";
import { join, resolve } from "node:path";

const app = resolve("target/release/Oxitone.app/Contents");
const options = process.argv.slice(2);
const sustained = options.includes("--sustained");
const mode = options.find((arg) => arg !== "--sustained") ?? "--display";
assert(
  ["--display", "--forced", "--uncapped", "--passive"].includes(mode) &&
    options.length === Number(sustained) + Number(options.includes(mode)),
  "usage: node benchmarks/tape-motion.mjs [--display | --forced | --uncapped | --passive] [--sustained]",
);
const original = readFileSync(join(app, "Resources/Glass Harbor.oxi"));
const work = mkdtempSync(join(realpathSync(tmpdir()), "oxitone-tape-"));
const rounds = sustained ? 2 : 6;
const beats = sustained ? "16..88" : "32..44";
// Glass Harbor has a constant tempo. The observation window skips the first 500 ms.
const sampleRate = 48_000;
const bpm = 108;

function playbackRate(range, frame, observedMs) {
  const start = Math.round((Number(range.split("..")[0]) * sampleRate * 60) / bpm);
  return ((frame - start) * 1000) / sampleRate / (observedMs + 500);
}

function capture(round) {
  const path = join(work, `Take ${round}.oxi`);
  const image = join(work, `Tape ${round}.png`);
  const range = round === 0 ? "32..44" : beats;
  const result = spawnSync(join(app, "MacOS/Oxitone"), ["--demo", path], {
    cwd: work,
    env: {
      HOME: work,
      TMPDIR: work,
      PATH: "/usr/bin:/bin:/usr/sbin:/sbin",
      OXITONE_PREVIEW_SIMULATED: "1",
      ...(mode === "--forced" || mode === "--passive" ? { OXITONE_PREVIEW_CAPTURE_BACKGROUND: "1" } : {}),
      OXITONE_NO_UPDATE_CHECK: "1",
      OXITONE_PREVIEW_CAPTURE: image,
      OXITONE_PREVIEW_CAPTURE_LAYOUT: "performance",
      OXITONE_PREVIEW_CAPTURE_DEVICE: "tape",
      OXITONE_PREVIEW_CAPTURE_SAVED: "1",
      OXITONE_PREVIEW_CAPTURE_BEATS: range,
      OXITONE_PREVIEW_CAPTURE_TAPE_FRAMES: mode === "--display" ? "1" : mode.slice(2),
      OXITONE_PREVIEW_APPEARANCE: "dark",
      OXITONE_PREVIEW_CAPTURE_SIZE: "1440x920",
    },
    timeout: sustained && round > 0 ? 180_000 : 90_000,
    maxBuffer: 8 * 1024 * 1024,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  });
  const log = result.stderr ?? "";
  assert.equal(result.status, 0, result.error?.message ?? log);
  assert.match(log, /Performance device oxitone\.tape on Velvet bass/);
  assert.match(log, /Preview capture saved/);
  assert(statSync(image).size > 10_000);
  assert.deepEqual(readFileSync(path), original);
  const timing = log.match(/^Tape frame timing (.+)$/m);
  assert(timing, log);
  const data = JSON.parse(timing[1]);
  const playback = log.match(/advanced to frame (\d+) xruns=(\d+) faults=(\d+) load=([.\d]+)% diagnostic=(\S+)/);
  assert(playback, log);
  const [, frame, xruns, faults, load, diagnostic] = playback;
  return {
    round,
    beats: range,
    ...data,
    frame: Number(frame),
    playbackRate: playbackRate(range, Number(frame), data.observedMs),
    xruns: Number(xruns),
    faults: Number(faults),
    failedDrawables: log.match(/failed to retrieve next drawable/gu)?.length ?? 0,
    engineLoadPercent: Number(load),
    diagnostic,
  };
}

function validate(data) {
  assert.equal(data.forcedRedraw, mode === "--forced");
  assert.equal(data.inactiveLimitRemovedForProbe, mode === "--uncapped" || mode === "--passive");
  if (mode === "--passive") {
    assert.equal(data.passive, true);
    assert.equal(data.activeWindowPaints, 0, "Passive window became active");
  }
  if (sustained && data.round > 0) assert(data.observedMs >= 39_000, "Truncated sustained playback");
  assert(
    data.observedMs > 5000 && data.poseIntervalMs.count > 0,
    "No motion samples. Use a visible window with a live display link and motion enabled.",
  );
  assert(data.uiPoll.wakeDelayMs.count > 0);
  assert.equal(data.uiPoll.displayLayerMs.count > 0, mode === "--forced");
  assert.equal(data.poseGaps.length, data.poseIntervalsOver50Ms);
  assert.equal(data.deckPaintUs.count, data.paintIntervalMs.count + 1);
  assert.equal(data.paintIntervalMs.count, data.poseIntervalMs.count + data.repeatedPaints);
  assert.equal(data.xruns + data.faults, 0, "Simulated output reported an xrun or fault");
  assert.equal(data.diagnostic, "none");
  assert.equal(data.failedDrawables, 0, "GPUI could not acquire every Metal drawable");
  assert(Math.abs(data.playbackRate - 1) <= 0.1, "Simulated playback drifted over 10% from wall time");
}

try {
  const runs = [];
  let failure = null;
  for (let round = 0; round <= rounds; round++) {
    let sample;
    try {
      sample = capture(round);
      validate(sample);
      runs.push(sample);
    } catch (error) {
      const reason = error.message.split("\n")[0].slice(0, 256);
      failure = { round, reason, sample };
      console.error(`Tape round ${round} failed: ${reason}`);
      process.exitCode = 1;
      break;
    }
  }
  const longest = (r) => Math.max(r.poseIntervalMs.max, r.untilFirstPaintMs, r.sinceLastPoseMs);
  console.log(
    JSON.stringify(
      {
        benchmark: "tape-motion",
        mode: mode.slice(2),
        cpu: cpus()[0].model,
        os: process.platform + " " + release(),
        device: "simulated",
        sampleRate,
        bpm,
        blockSize: 128,
        callbackP95: null,
        callbackP99: null,
        cpuUtilization: null,
        beats,
        warmup: 1,
        rounds,
        maxGapMs: failure ? null : Math.max(...runs.slice(1).map(longest)),
        failure,
        runs,
      },
      null,
      2,
    ),
  );
} finally {
  rmSync(work, { recursive: true, force: true });
}
