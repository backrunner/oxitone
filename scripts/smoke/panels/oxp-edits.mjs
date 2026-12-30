/** Real OXP panels, native clicks and moves, an isolated .oxi and a second instance. */
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFile, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { createStandalone, packPanels, pairs } from "./oxp-project.mjs";
import { checkSavedParameters, panelSnapshot } from "./reopen.mjs";

const viewer = resolve("target/release/Oxitone.app");
const app = join(viewer, "Contents");
const cli = join(app, "Resources/cli");
const node = join(app, "Helpers/node");
process.env.OXITONE_NATIVE_PATH = join(app, "Resources/oxitone-native.node");
process.env.OXITONE_VST3_HOST_PATH = join(app, "Helpers/oxitone-vst3-host");
const { ProjectDocument } = await import(pathToFileURL(join(cli, "dist/source/index.js")).href);
const output = resolve("target/oxp-panels/edits");
await mkdir(output, { recursive: true });
const { plugins } = await packPanels(resolve("target/oxp-panels/plugins"));

const changed = {
  "oxitone.bitwave": ["dutyA", "vibratoRate", "warmth"],
  "oxitone.patina": ["driveMode", "driveDb"],
  "example.drums": ["kickTune"],
  "fixture.gain": ["gain"],
};

async function check(id, source, directory, narrow) {
  const name = id + (narrow ? "-narrow" : "-desktop");
  const entry = join(directory, name + ".oxi");
  await copyFile(source, entry);
  const kind = pairs.some(([synth]) => synth === id) ? "instrument" : "effect";
  const before = await panelSnapshot(ProjectDocument, entry);
  const result = spawnSync(node, [join(cli, "dist/index.js"), "daw", entry, "--viewer", viewer], {
    cwd: directory,
    encoding: "utf8",
    env: {
      ...process.env,
      HOME: directory,
      TMPDIR: directory,
      OXITONE_NO_UPDATE_CHECK: "1",
      OXITONE_PREVIEW_SIMULATED: "1",
      OXITONE_PREVIEW_CAPTURE: join(output, name + ".png"),
      OXITONE_PREVIEW_APPEARANCE: narrow ? "light" : "dark",
      OXITONE_PREVIEW_CAPTURE_BUILTIN: kind,
      OXITONE_PREVIEW_CAPTURE_PANEL_EDITS: "1",
      ...(narrow ? { OXITONE_PREVIEW_CAPTURE_PLUGIN_SIZE: "410x540" } : {}),
    },
    timeout: 60000,
  });
  const log = result.stderr ?? "";
  await writeFile(join(output, name + ".log"), log);
  assert.equal(result.status, 0, result.error?.message ?? log.slice(-2000));
  assert.match(log, /Panel edit verified · \d+ actions · saved/);
  assert.match(log, /Preview capture saved/);
  assert.doesNotMatch(log, /Control text overflow/);
  const after = await panelSnapshot(ProjectDocument, entry);
  checkSavedParameters(before, after, { name, ids: changed[id], kind });
  console.log("PASS", name, ...changed[id]);
}

for (const id of pairs.flat()) {
  const root = await mkdtemp(join(tmpdir(), "oxitone-oxp-edits-"));
  try {
    const entry = await createStandalone(id, root, cli, plugins, { peer: true });
    for (const narrow of [false, true]) await check(id, entry, root, narrow);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
}
