/** Exercise packed declarative layouts over the actual TS project / Preview bridge. */
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { packPanels, pairs, readPanel } from "./oxp-project.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const viewer = join(root, "target/release/Oxitone Preview.app");
const output = join(root, "target/oxp-panels");
const { plugins } = await packPanels(join(output, "plugins"));

function source(ids) {
  const registrations = ids.map((id) => ({
    path: plugins[id].path,
    expectedOxpHash: plugins[id].oxpSha256,
    expectedBinaryHash: plugins[id].binarySha256,
  }));
  const [instrument, effect] = ids.map((id) => ({
    pluginId: id,
    pluginVersion: plugins[id].pluginVersion,
    parameters: {},
  }));
  return `import { Project } from "../../packages/core/dist/index.js";
export default function createProject() {
  const p = new Project({ name: "OXP", sampleRate: 48000, blockSize: 128 })
    .withLoadBuiltins(false).withPluginPolicy("any");
  for (const registration of ${JSON.stringify(registrations)}) p.withOxpRegistration(registration);
  const channel = p.addChannel(${JSON.stringify({ name: "Studio", instrument, effectChain: [effect] })});
  p.addTrack("Studio").use(channel);
  return p;
}
`;
}

function frame(entry, id, slot, panel, page, mode, section) {
  const narrow = mode === "light-narrow";
  const name = [id, page.id, mode].join("-") + (section ? "-group-" + section : "");
  const path = join(output, name + ".png");
  rmSync(path, { force: true });
  const result = spawnSync(process.execPath, ["packages/cli/dist/index.js", "preview", entry, "--viewer", viewer], {
    cwd: root,
    env: {
      ...process.env,
      OXITONE_PREVIEW_SIMULATED: "1",
      OXITONE_NO_UPDATE_CHECK: "1",
      OXITONE_PREVIEW_APPEARANCE: narrow ? "light" : "dark",
      OXITONE_PREVIEW_CAPTURE_SIZE: mode === "dark-laptop" ? "1060x720" : "1440x920",
      OXITONE_PREVIEW_CAPTURE: path,
      OXITONE_PREVIEW_CAPTURE_PLUGIN: slot,
      OXITONE_PREVIEW_CAPTURE_PAGE: page.id,
      OXITONE_PREVIEW_CAPTURE_WATCH: "1",
      ...(section ? { OXITONE_PREVIEW_CAPTURE_SECTION: String(section) } : {}),
      ...(narrow ? { OXITONE_PREVIEW_CAPTURE_PLUGIN_SIZE: "410x540" } : {}),
    },
    encoding: "utf8",
    timeout: 45_000,
  });
  const log = result.stdout + result.stderr;
  writeFileSync(join(output, name + ".log"), log);
  assert.equal(result.status, 0, result.error?.message ?? log.slice(-1800));
  assert.ok(log.includes("Preview plugin-window smoke passed"), log.slice(-1800));
  const state = [...log.matchAll(/Preview panel-watch state (\{[^\n]+\})/g)].at(-1);
  assert.ok(state, name + " was not observed");
  const active = JSON.parse(state[1]).windows.find((w) => w.pluginId === id);
  assert.equal(active.uiError, null);
  assert.equal(active.title, panel.title);
  assert.equal(active.page, page.id);
  assert.ok(readFileSync(path).subarray(1, 4).equals(Buffer.from("PNG")));

  const layout = log.match(/^Preview panel geometry (.+)$/m);
  assert.ok(layout, name + " has no geometry");
  const geometry = JSON.parse(layout[1]);
  const { sections } = geometry;
  assert.equal(geometry.pluginId, id);
  assert.equal(geometry.section, section);
  assert.equal(geometry.scroll, 0, name + " requires scrolling");
  assert.doesNotMatch(log, /Control text overflow/);
  const groups = sections ? [page.groups[section]] : page.groups;
  const controls = groups.flatMap((group) => group.controls.filter((c) => "parameter" in c));
  const choices = controls.filter((c) => c.kind === "choice");
  assert.ok(log.includes(`Control text measured · ${controls.length} controls · ${choices.length} choices`), name);
  console.log("PASS", name, controls.length, "controls");
  return sections;
}

const failures = [];
async function capture(entry, id, slot) {
  const panel = await readPanel(plugins[id]);
  assert.equal(panel.pluginId, id);
  for (const page of panel.pages) {
    for (const mode of ["dark", "dark-laptop", "light-narrow"]) {
      try {
        const count = frame(entry, id, slot, panel, page, mode, 0);
        for (let i = 1; i < count; ++i) frame(entry, id, slot, panel, page, mode, i);
      } catch (error) {
        const which = [id, page.id, mode].join("-");
        failures.push(which);
        console.error("FAIL", which, error.message);
      }
    }
  }
}

mkdirSync(output, { recursive: true });
const work = mkdtempSync(join(root, "target/oxp-window-"));
try {
  const entry = join(work, "project.ts");
  for (const ids of pairs) {
    writeFileSync(entry, source(ids));
    await capture(entry, ids[0], "instrument");
    await capture(entry, ids[1], "effect");
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
assert.deepEqual(failures, [], "OXP panel checks failed");
