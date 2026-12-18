import { execFile } from "node:child_process";
import { copyFile, mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

import { checkedSections, cleanPlayback, effects, instruments, visualizers } from "./panels/catalog.mjs";
import { createExample } from "./panels/example.mjs";
import { panelProject, prepareSample } from "./panels/project.mjs";

const args = process.argv.slice(2);
const live = args.includes("--live");
const release = live || args.includes("--release");
const viewer = resolve(release ? "target/release/Oxitone.app" : "target/debug/Oxitone Preview.app");
// Keep a gallery tied to one build, even when the workspace SDK is being rebuilt.
const app = join(viewer, "Contents");
const cli = release ? join(app, "Resources/cli") : resolve("packages/cli");
const sdk = release ? join(cli, "node_modules/@oxitone/core") : resolve("packages/core");
const node = release ? join(app, "Helpers/node") : process.execPath;
if (release) {
  process.env.OXITONE_NATIVE_PATH = join(app, "Resources/oxitone-native.node");
  process.env.OXITONE_VST3_HOST_PATH = join(app, "Helpers/oxitone-vst3-host");
}
const { ProjectDocument } = await import(pathToFileURL(join(cli, "dist/source/index.js")).href);
const bank = args.includes("--bank");
const editing = args.includes("--edit");
const graphEditing = args.includes("--edit-graph");
const synthEditing = args.includes("--edit-synth");
const theme = args.includes("--light") ? "light" : "dark";
const narrow = args.includes("--narrow");
const laptop = args.includes("--laptop");
const only = args
  .find((a) => a.startsWith("--only="))
  ?.slice(7)
  .split(",");
const page = args.find((a) => a.startsWith("--page="))?.slice(7);
const graphParameters = {
  oscilloscope: ["triggerLevel"],
  loudness: ["targetLufs"],
  sampler: ["start", "rootKey", "amp.decay", "amp.sustain"],
  drumkit: ["kick.level", "tone"],
  eq: ["band2.freqHz", "band2.gainDb", "band2.q"],
  "dynamic-eq": ["band2.freqHz", "band2.gainDb", "band2.q"],
  noise: ["filter.cutoff", "filter.resonance"],
  filter: ["cutoffHz", "resonance"],
  wavetable: ["amp.decay", "amp.sustain", "amp.release"],
  compressor: ["thresholdDb", "makeupDb", "kneeDb", "attackMs", "releaseMs"],
  delay: ["stereoOffset", "feedback"],
  tape: ["wow", "flutter", "speed"],
  reverb: ["decaySeconds", "damping"],
};
const cases = bank
  ? (only ?? ["drumkit", "multisampler"])
  : graphEditing
    ? (only ?? Object.keys(graphParameters))
    : synthEditing
      ? ["wavetable"]
      : editing
        ? ["filter"]
        : (only ?? (live ? visualizers : [...effects, ...instruments, ...visualizers]));
if (
  bank &&
  (page ||
    editing ||
    graphEditing ||
    synthEditing ||
    live ||
    cases.some((id) => !["drumkit", "multisampler"].includes(id)))
)
  throw new Error("--bank runs the drumkit and multisampler fixtures on their main page.");
if (live && (editing || graphEditing || synthEditing || cases.some((name) => !visualizers.includes(name))))
  throw new Error("--live is for the five audio analyzers.");
for (const name of cases)
  if (![...effects, ...instruments, ...visualizers].includes(name)) throw new Error("Unknown builtin " + name);
if (graphEditing && cases.some((name) => !Object.hasOwn(graphParameters, name)))
  throw new Error("Graph editing capture supports " + Object.keys(graphParameters).join(", "));
const validPages = {
  wavetable: ["sound", "shaping", "modulation", "curves", "matrix"],
  additive: ["spectrum", "modulation"],
  noise: ["generator", "motion", "modulation"],
  drumkit: ["kit", "tops"],
};
if (page && (editing || synthEditing || cases.length !== 1 || !(validPages[cases[0]] ?? []).includes(page)))
  throw new Error("Select a valid page for a single multi-page instrument with --only=<name>");
const output = resolve(
  "target/builtin-panels",
  graphEditing
    ? "graph-" + theme
    : synthEditing
      ? laptop
        ? "synth-editing-laptop"
        : "synth-editing"
      : editing
        ? "editing"
        : (live ? "live-" : release ? "release-" : "") +
          theme +
          (narrow ? "-narrow" : "") +
          (laptop ? "-laptop" : "") +
          (bank ? "-bank" : "") +
          (page ? "-" + page : ""),
);
await mkdir(output, { recursive: true });
const root = await mkdtemp(join(tmpdir(), "oxitone-builtin-panels-"));
try {
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(sdk, join(root, "node_modules/@oxitone/core"), "dir");
  const hash = await prepareSample(root);
  const gallery = release && !editing && !synthEditing && !graphEditing && !bank;
  for (const name of cases) {
    const instrument = instruments.includes(name);
    const entry = gallery ? await createExample(name, root, cli) : join(root, name + ".ts");
    const outputFile = join(output, name + ".png");
    await rm(outputFile, { force: true });
    if (!gallery) await writeFile(entry, panelProject(name, hash, { bank, graphEditing }));
    const original = gallery ? await readFile(entry) : null;
    const result = await promisify(execFile)(node, [join(cli, "dist/index.js"), "daw", entry, "--viewer", viewer], {
      env: {
        ...process.env,
        OXITONE_NO_UPDATE_CHECK: "1",
        OXITONE_PREVIEW_SIMULATED: "1",
        ...(live ? { OXITONE_PREVIEW_CAPTURE_LAYOUT: "performance" } : {}),
        ...(bank ? { OXITONE_PREVIEW_CAPTURE_BANK: "1" } : {}),
        OXITONE_PREVIEW_CAPTURE: outputFile,
        OXITONE_PREVIEW_APPEARANCE: theme,
        OXITONE_PREVIEW_CAPTURE_SIZE: laptop ? "1060x720" : "1440x920",
        OXITONE_PREVIEW_CAPTURE_BUILTIN: live
          ? "analyzer"
          : graphEditing
            ? instrument
              ? "graph-instrument"
              : "graph-effect"
            : synthEditing
              ? "synth"
              : editing
                ? "edit"
                : instrument
                  ? "instrument"
                  : "effect",
        ...(graphEditing && name === "wavetable"
          ? { OXITONE_PREVIEW_CAPTURE_PAGE: "modulation" }
          : page
            ? { OXITONE_PREVIEW_CAPTURE_PAGE: page }
            : {}),
        ...(narrow ? { OXITONE_PREVIEW_CAPTURE_PLUGIN_SIZE: "440x540" } : {}),
      },
      signal: AbortSignal.timeout(120_000),
      maxBuffer: 1024 * 1024,
    }).catch(async (error) => {
      await writeFile(outputFile + ".log", error.stderr ?? String(error));
      throw error;
    });
    await writeFile(outputFile + ".log", result.stderr);
    if (!result.stderr.includes("Preview capture saved")) throw new Error(result.stderr);
    if (live && !cleanPlayback(result.stderr)) throw new Error(result.stderr);
    if (["sampler", "slicer", "convolver"].includes(name) && !result.stderr.includes("Prepared sample strip verified"))
      throw new Error(result.stderr);
    if (
      narrow &&
      !graphEditing &&
      !synthEditing &&
      (!page || page === validPages[name]?.[0]) &&
      !checkedSections(name, result.stderr)
    )
      throw new Error(result.stderr);
    if (bank) {
      if (!result.stderr.includes("Sample bank verified · 24 slots")) throw new Error(result.stderr);
      const reopened = await ProjectDocument.open({ entry });
      try {
        const { channels, samples } = reopened.frame.snapshot;
        const { resources } = channels[0].instrument;
        const key = name === "drumkit" ? "pad_0" : "region_23";
        if (
          Object.keys(resources).length !== 24 ||
          resources[key] !== samples[0].id ||
          Object.values(resources).filter((id) => id === samples[0].id).length !== 1
        )
          throw new Error("A mapped sample assignment did not survive reopening in isolation");
      } finally {
        reopened.close();
      }
    }
    if (graphEditing) {
      if (
        narrow &&
        ["eq", "dynamic-eq", "noise"].includes(name) &&
        !result.stderr.includes("Compact graph selection verified")
      )
        throw new Error(result.stderr);
      if (!result.stderr.includes("Graph editing passed:")) throw new Error(result.stderr);
      if (["eq", "dynamic-eq", "filter"].includes(name) && !result.stderr.includes("Output spectrum toggle verified"))
        throw new Error(result.stderr);
      if (name === "tape" && !result.stderr.includes("Tape speed menu verified")) throw new Error(result.stderr);
      if (narrow && name === "tape" && !result.stderr.includes("Compact tape navigation verified"))
        throw new Error(result.stderr);
      const reopened = await ProjectDocument.open({ entry });
      try {
        const [first, second] = reopened.frame.snapshot.channels;
        const ids = graphParameters[name];
        const edited = instrument ? first.instrument : first.effectChain[0];
        const untouched = instrument ? second.instrument : second.effectChain[0];
        if (
          ids.some(
            (id) => !Number.isFinite(edited.parameters[id]) || edited.parameters[id] === untouched.parameters[id],
          )
        )
          throw new Error("Graph edit did not survive source reopen or changed both instances");
      } finally {
        reopened.close();
      }
    }
    if (synthEditing) {
      if (laptop && !result.stderr.includes("Three visible oscillators and level controls verified"))
        throw new Error(result.stderr);
      if (!result.stderr.includes("Synth editing passed: waveform picker, slice selection"))
        throw new Error(result.stderr);
      const reopened = await ProjectDocument.open({ entry });
      try {
        const [first, second] = reopened.frame.snapshot.channels;
        const parameters = first.instrument.parameters;
        if (
          parameters["oscA.wavetable"] !== 4 ||
          parameters["oscA.bank"] !== 2 ||
          Math.abs(parameters["oscA.position"] - 0.2) > 0.001 ||
          (second.instrument.parameters["oscA.bank"] ?? 0) !== 0 ||
          (second.instrument.parameters["oscA.position"] ?? 0) !== 0
        )
          throw new Error("Synth edits did not survive source reopen or changed another instance");
      } finally {
        reopened.close();
      }
    }
    if (editing) {
      if (!result.stderr.includes("Builtin panel editing passed")) throw new Error(result.stderr);
      const reopened = await ProjectDocument.open({ entry });
      try {
        const [first, second] = reopened.frame.snapshot.channels;
        if (
          !(first.effectChain[0].parameters.cutoffHz > 1000) ||
          first.effectChain[0].mix !== 0.7 ||
          first.effectChain[0].bypass !== true ||
          second.effectChain[0].parameters.cutoffHz !== 1000
        ) {
          throw new Error("Panel edit did not survive source reopen");
        }
      } finally {
        reopened.close();
      }
      await writeFile(join(output, "saved.ts.txt"), await readFile(entry, "utf8"));
    }
    if (original) {
      if (!original.equals(await readFile(entry))) throw new Error("Capture edited the example " + name);
      await copyFile(entry, join(output, name + ".oxi"));
    }
    console.log("PASS " + name + " · " + outputFile);
  }
} finally {
  await rm(root, { recursive: true, force: true });
}
