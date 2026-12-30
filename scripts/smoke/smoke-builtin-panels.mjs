import { execFile } from "node:child_process";
import { copyFile, mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

import {
  checkDevices,
  graphParameters,
  panelChanges,
  checkedSections,
  cleanPlayback,
  effects,
  instrumentPages,
  instruments,
  visualizers,
} from "./panels/catalog.mjs";
import { createExample } from "./panels/example.mjs";
import { panelProject, prepareSample } from "./panels/project.mjs";
import {
  checkMappedBank,
  checkSavedFilter,
  checkSavedParameters,
  checkSavedSynth,
  panelSnapshot,
} from "./panels/reopen.mjs";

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
const resizing = args.includes("--resize");
const bank = args.includes("--bank");
const editing = args.includes("--edit");
const panelEditing = args.includes("--edit-panel");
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
if (!only && release && !live) {
  const { builtinCatalogPlugins } = await import(
    pathToFileURL(join(cli, "dist/source/plugins/builtin-catalog.js")).href
  );
  checkDevices(builtinCatalogPlugins());
}
const cases = panelEditing
  ? (only ?? Object.keys(panelChanges))
  : bank
    ? (only ?? ["drumkit", "multisampler"])
    : graphEditing
      ? (only ?? Object.keys(graphParameters))
      : synthEditing
        ? ["wavetable"]
        : editing
          ? ["filter"]
          : (only ?? (live ? visualizers : [...effects, ...instruments, ...visualizers]));
if (
  panelEditing &&
  (graphEditing ||
    bank ||
    editing ||
    synthEditing ||
    live ||
    page ||
    cases.some((name) => !Object.hasOwn(panelChanges, name)))
) {
  throw new Error("Select --edit-panel alone with " + Object.keys(panelChanges).join(", "));
}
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
if (resizing && (editing || panelEditing || graphEditing || bank || synthEditing || live || page || narrow || laptop))
  throw new Error("--resize checks every page on the regular desktop, independently of other editing scenarios.");
const validPages = Object.keys(instrumentPages[cases[0]] ?? {});
if (page && (editing || synthEditing || cases.length !== 1 || !validPages.includes(page)))
  throw new Error("Select a valid page for a single multi-page instrument with --only=<name>");
const output = resolve(
  "target/builtin-panels",
  panelEditing
    ? "panel-edit-" + theme + (narrow ? "-narrow" : laptop ? "-laptop" : "")
    : graphEditing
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
            (resizing ? "-resize" : "") +
            (page ? "-" + page : ""),
);
await mkdir(output, { recursive: true });
const failures = [];
const root = await mkdtemp(join(tmpdir(), "oxitone-builtin-panels-"));
try {
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(sdk, join(root, "node_modules/@oxitone/core"), "dir");
  const hash = await prepareSample(root);
  const gallery = release && !panelEditing && !editing && !synthEditing && !graphEditing && !bank;
  for (const name of cases) {
    const instrument = instruments.includes(name);
    const entry = gallery ? await createExample(name, root, cli) : join(root, name + ".ts");
    const outputFile = join(output, name + ".png");
    await rm(outputFile, { force: true });
    if (!gallery) await writeFile(entry, panelProject(name, hash, { bank, graphEditing }));
    const original = gallery ? await readFile(entry) : null;
    const before = panelEditing || graphEditing ? await panelSnapshot(ProjectDocument, entry) : null;
    const result = await promisify(execFile)(node, [join(cli, "dist/index.js"), "daw", entry, "--viewer", viewer], {
      env: {
        ...process.env,
        OXITONE_NO_UPDATE_CHECK: "1",
        OXITONE_PREVIEW_SIMULATED: "1",
        ...(live ? { OXITONE_PREVIEW_CAPTURE_LAYOUT: "performance" } : {}),
        ...(panelEditing ? { OXITONE_PREVIEW_CAPTURE_PANEL_EDITS: "1" } : {}),
        ...(bank ? { OXITONE_PREVIEW_CAPTURE_BANK: "1" } : {}),
        ...(resizing ? { OXITONE_PREVIEW_CAPTURE_RESIZE: "1" } : {}),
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
      !panelEditing &&
      !graphEditing &&
      !synthEditing &&
      !checkedSections(name, result.stderr, false, page !== validPages[0] ? page : undefined)
    )
      throw new Error(result.stderr);
    if (bank) {
      if (!result.stderr.includes("Sample bank verified · 24 slots")) throw new Error(result.stderr);
      checkMappedBank(await panelSnapshot(ProjectDocument, entry), name);
    }
    if (graphEditing) {
      if (
        narrow &&
        ["eq", "dynamic-eq", "noise"].includes(name) &&
        !result.stderr.includes("Compact graph selection verified")
      )
        throw new Error(result.stderr);
      if (!result.stderr.includes("Graph editing passed:") || result.stderr.includes("Control text overflow"))
        throw new Error(result.stderr);
      if (
        ["eq", "dynamic-eq", "filter", "compressor"].includes(name) &&
        !result.stderr.includes("Graph values visible")
      )
        throw new Error(result.stderr);
      if (["eq", "dynamic-eq", "filter"].includes(name) && !result.stderr.includes("Output spectrum toggle verified"))
        throw new Error(result.stderr);
      if (name === "tape" && !result.stderr.includes("Tape speed menu verified")) throw new Error(result.stderr);
      if (narrow && name === "tape" && !result.stderr.includes("Compact tape navigation verified"))
        throw new Error(result.stderr);
    }
    if (
      panelEditing &&
      (!result.stderr.includes("Panel edit verified") || result.stderr.includes("Control text overflow"))
    )
      throw new Error(result.stderr);
    if (panelEditing || graphEditing) {
      const ids = (panelEditing ? panelChanges : graphParameters)[name];
      const kind = instrument ? "instrument" : "effect";
      checkSavedParameters(before, await panelSnapshot(ProjectDocument, entry), { name, ids, kind });
    }
    if (synthEditing) {
      if (laptop && !result.stderr.includes("Three visible oscillators and level controls verified"))
        throw new Error(result.stderr);
      if (!result.stderr.includes("Synth editing passed: waveform picker, slice selection"))
        throw new Error(result.stderr);
      checkSavedSynth(await panelSnapshot(ProjectDocument, entry));
    }
    if (editing) {
      if (!result.stderr.includes("Builtin panel editing passed")) throw new Error(result.stderr);
      checkSavedFilter(await panelSnapshot(ProjectDocument, entry));
      await writeFile(join(output, "saved.ts.txt"), await readFile(entry, "utf8"));
    }
    if (original) {
      if (!original.equals(await readFile(entry))) throw new Error("Capture edited the example " + name);
      await copyFile(entry, join(output, name + ".oxi"));
    }
    if (
      resizing &&
      (!result.stderr.includes("Resize checked") || /Control (text overflow|outside frame)/u.test(result.stderr))
    ) {
      failures.push(name);
      console.error("FAIL " + outputFile + ".log");
      continue;
    }
    console.log("PASS " + name + " · " + outputFile);
  }
  if (failures.length) throw new Error("Resize checks failed for " + failures.join(", "));
} finally {
  await rm(root, { recursive: true, force: true });
}
