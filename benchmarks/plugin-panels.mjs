/** Packaged GPUI workspace timings, always with simulated audio. */
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { cpus, release, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { devices, verifiedImage } from "../scripts/smoke/panels/captures.mjs";
import { instrumentPages } from "../scripts/smoke/panels/catalog.mjs";
import { createExample } from "../scripts/smoke/panels/example.mjs";

const { values } = parseArgs({
  options: {
    viewer: { type: "string", default: "target/release/Oxitone.app" },
    only: { type: "string" },
    reference: { type: "string" },
    rounds: { type: "string", default: "1" },
    gallery: { type: "boolean" },
    oxp: { type: "boolean" },
    pages: { type: "boolean" },
    transitions: { type: "boolean" },
    stack: { type: "boolean" },
    narrow: { type: "boolean" },
    passive: { type: "boolean", default: false },
    forced: { type: "boolean", default: false },
    stress: { type: "boolean", default: false },
  },
});
assert(
  [values.stress, values.forced, values.passive].filter(Boolean).length <= 1,
  "Choose one timing mode among --stress, --forced and --passive",
);
assert(!(values.narrow && values.stack), "The four-panel stack has its own window sizes");
const requestedHz = values.stress ? 120 : values.forced ? 60 : null;
assert(!(values.gallery && values.oxp), "Choose either --gallery or --oxp");
const standalone = values.oxp ? await import("../scripts/smoke/panels/oxp-project.mjs") : null;
assert(!values.pages || values.gallery, "--pages requires --gallery");
assert(!values.stack || !(values.oxp || values.gallery), "--stack uses a dedicated four-panel project");
const available = values.stack
  ? ["wavetable", "eq", "tape", "spectrum"]
  : values.pages
    ? Object.keys(instrumentPages)
    : (standalone?.pairs.flat() ?? devices);
const ids = values.only?.split(",") ?? available;
assert(ids.length && ids.every((id) => available.includes(id)) && new Set(ids).size === ids.length);
const rounds = Number(values.rounds);
assert(Number.isSafeInteger(rounds) && rounds > 0, "--rounds requires a positive integer");
const viewer = resolve(values.viewer);
const app = join(viewer, "Contents");
const cli = join(app, "Resources/cli");
process.env.OXITONE_NATIVE_PATH = join(app, "Resources/oxitone-native.node");
process.env.OXITONE_VST3_HOST_PATH = join(app, "Helpers/oxitone-vst3-host");
process.env.OXITONE_NO_UPDATE_CHECK = "1";
process.env.OXITONE_PREVIEW_SIMULATED = "1";

const packed = standalone ? await standalone.packPanels(resolve("target/oxp-panels/plugins")) : null;

// Do not infer a binding from row order. A layout change can put a different
// control first on the same page, invalidating the paired gesture measurement.
const pageParameters = {
  wavetable: { shaping: "filter.cutoff", modulation: "amp.attack", curves: "lfo3.beats" },
  additive: { modulation: "amp.attack" },
  noise: { motion: "sweep.beats", modulation: "amp.attack" },
  drumkit: { tops: "hat.level" },
};

function sample(id, viewer, work, original, page, binding) {
  const app = join(viewer, "Contents");
  const cli = join(app, "Resources/cli");
  const path = join(work, id + "-probe.oxi");
  writeFileSync(path, original);
  const result = spawnSync(join(app, "Helpers/node"), [join(cli, "dist/index.js"), "daw", path, "--viewer", viewer], {
    cwd: work,
    env: {
      HOME: work,
      TMPDIR: work,
      PATH: "/usr/bin:/bin:/usr/sbin:/sbin",
      OXITONE_NATIVE_PATH: join(app, "Resources/oxitone-native.node"),
      OXITONE_VST3_HOST_PATH: join(app, "Helpers/oxitone-vst3-host"),
      OXITONE_NO_UPDATE_CHECK: "1",
      RUST_BACKTRACE: "1",
      OXITONE_PREVIEW_SIMULATED: "1",
      OXITONE_PREVIEW_CAPTURE: join(work, id + ".png"),
      OXITONE_PREVIEW_CAPTURE_LAYOUT: "performance",
      OXITONE_PREVIEW_CAPTURE_DEVICE: id,
      ...(values.transitions ? { OXITONE_PREVIEW_CAPTURE_PANEL_TRANSITIONS: "1" } : {}),
      ...(values.stack ? { OXITONE_PREVIEW_CAPTURE_PANEL_STACK: "1" } : {}),
      ...(values.narrow ? { OXITONE_PREVIEW_CAPTURE_PLUGIN_SIZE: "440x540" } : {}),
      ...(page ? { OXITONE_PREVIEW_CAPTURE_PAGE: page } : {}),
      ...(binding ? { OXITONE_PREVIEW_CAPTURE_PANEL_PARAMETER: binding } : {}),
      ...(values.passive ? { OXITONE_PREVIEW_CAPTURE_BACKGROUND: "1" } : {}),
      OXITONE_PREVIEW_CAPTURE_PANEL_TIMING: values.stress
        ? "stress"
        : values.forced
          ? "forced"
          : values.passive
            ? "passive"
            : "1",
      OXITONE_PREVIEW_APPEARANCE: "dark",
      OXITONE_PREVIEW_CAPTURE_SIZE: "1440x920",
    },
    encoding: "utf8",
    timeout: 40_000,
    stdio: ["ignore", "pipe", "pipe"],
  });
  const log = result.stderr ?? "";
  assert.equal(result.status, 0, result.error?.message ?? log);
  assert(readFileSync(path).equals(original), "Escape should leave the project byte-for-byte intact");
  const timings = log.match(/^Panel timings (.+)$/m);
  assert(timings, log);
  const report = JSON.parse(timings[1]);
  assert.equal(report.id, id);
  if (values.transitions) {
    assert.equal(report.windowTransitions, true);
    assert.equal(report.returnedToOrigin, true);
    assert.match(log, /^Panel return drag verified · /m);
    assert.equal(log.match(/^Panel transition verified/gm)?.length, 4);
  }
  if (values.stack) {
    assert.equal(report.stacked, true);
    assert.match(log, /^Panel stack verified · 4 visible/m);
    if (values.transitions) assert.match(log, /^Panel stack transport verified/m);
  }
  if (values.narrow) assert.deepEqual(report.panelSize, [440, 540]);
  if (page) assert.equal(report.page, page);
  if (binding) assert.equal(report.parameter, binding, "Unexpected gesture binding");
  assert.equal(report.forcedRedraw, requestedHz !== null);
  assert.equal(report.requestedHz, requestedHz);
  assert.equal(report.inactiveLimitRemovedForProbe, values.stress || values.passive);
  if (values.passive) assert.equal(report.passive, true);
  assert.equal(report.drag.dispatchMs.count, 80);
  assert.equal(report.xruns, 0);
  assert.equal(report.faults, 0);
  for (const phase of [report.idle, report.playback, report.drag]) {
    assert(phase.intervalMs.count > 0, "No display ticks. Run on a visible desktop.");
    assert.equal(phase.renderMs.count, phase.intervalMs.count + 1);
    if (values.passive) assert.equal(phase.activePaints, 0, "Passive panel became active");
    else if (requestedHz === null) assert(phase.activePaints > 0, "Panel window never became active");
  }
  assert(report.drag.inputToPaintMs.count > 0, "The parameter never reached paint");
  return report;
}

function log(label, data) {
  const ms = (n) => n.toFixed(2);
  const { idle, playback, drag } = data;
  console.error(
    label,
    data.id,
    data.page,
    data.parameter,
    "p95 ms",
    "idle",
    ms(idle.renderMs.p95),
    "rebuilds",
    idle.panelRenders,
    "play",
    ms(playback.renderMs.p95),
    "drag",
    ms(drag.renderMs.p95),
    "response",
    ms(drag.inputToPaintMs.p95),
    "max gap",
    ms(drag.intervalMs.max),
  );
}

const results = [];
const reference = [];
const errors = [];
const failedAttempts = [];

function failure(id, error, page, round, stage = "fixture") {
  const interrupted = error.message.match(
    /No display ticks|Panel window never became active|Passive panel became active/u,
  );
  const snapshot = error.message.match(/^Panel audio (.+)$/mu);
  const audio = snapshot ? JSON.parse(snapshot[1]) : undefined;
  const reason = interrupted?.[0] ?? (audio?.end.xruns ? "Underrun" : "Capture failed");
  failedAttempts.push({ id, page, round, stage, reason, audio });
  if (!errors.includes(id)) errors.push(id);
  console.error(id, page ?? "main", round ?? "fixture", stage, error.message);
  // A missing display cannot be fixed by opening the remaining windows.
  // Keep the completed pairs in the report and still fail the command.
  return Boolean(interrupted);
}
devicesLoop: for (const [index, id] of ids.entries()) {
  const root = mkdtempSync(join(realpathSync(tmpdir()), "oxitone-panel-"));
  try {
    // The empty routing matrix has no continuous control. Its source chooser and
    // route transactions run in smoke-builtin-panels.mjs --edit-panel.
    const pages = values.pages
      ? Object.keys(instrumentPages[id])
          .slice(1)
          .filter((page) => page !== "matrix")
      : standalone
        ? (await standalone.readPanel(packed.plugins[id])).pages.map((p) => p.id)
        : [null];
    const fixture = values.stack
      ? await createExample("spectrum", root, cli, ["eq", "tape"])
      : standalone
        ? await standalone.createStandalone(id, root, cli, packed.plugins)
        : values.gallery
          ? verifiedImage(id, "dark").replace(/\.png$/u, ".oxi")
          : await createExample(id, root, cli);
    const original = readFileSync(fixture);
    for (const page of pages) {
      for (let i = 0; i < rounds; i++) {
        const variants = [["current", viewer, results]];
        if (values.reference) {
          variants.push(["reference", resolve(values.reference), reference]);
          if ((index + i) % 2 === 0) variants.reverse();
        }
        let stage = "binding";
        try {
          const binding = values.pages ? pageParameters[id]?.[page] : undefined;
          if (values.pages) assert(binding, "No gesture binding for this page");
          const pair = variants.map(([label, binary, rows]) => {
            stage = label;
            const work = mkdtempSync(join(root, label + "-"));
            const data = sample(id, binary, work, original, page, binding);
            return { label, data, rows };
          });
          stage = "comparison";
          for (const { data } of pair) {
            assert.equal(data.parameter, pair[0].data.parameter, "Compared different controls");
          }
          for (const { label, data, rows } of pair) {
            rows.push({ ...data, round: i + 1 });
            log(label, data);
          }
        } catch (error) {
          if (failure(id, error, page, i + 1, stage)) break devicesLoop;
        }
      }
    }
  } catch (error) {
    failure(id, error);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}
console.log(
  JSON.stringify({ cpu: cpus()[0].model, os: release(), results, reference, errors, failedAttempts }, null, 2),
);
if (errors.length) process.exitCode = 1;
