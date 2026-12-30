/** Native generator form and keyboard scenarios. Only static metadata is installed. */
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    viewer: { type: "string", default: "target/release/Oxitone.app" },
    only: { type: "string" },
  },
});
const viewer = resolve(values.viewer);
const app = join(viewer, "Contents");
const cli = join(app, "Resources/cli");
const output = resolve("target/generator-panels");
const modes = [
  "form",
  "edit",
  "split",
  "retake",
  "large",
  "destination",
  "jobs",
  "takes",
  "empty",
  "empty-connect",
  "empty-stdio",
];
const subset = values.only?.split(",") ?? modes;
assert(subset.length && subset.every((mode) => modes.includes(mode)));
const root = await mkdtemp(join(tmpdir(), "oxitone-generator-ui-"));
const entry = join(root, "song.ts");
const source = `import { Project, wavetable } from "@oxitone/core";
const project = new Project({ name: "Generators", sampleRate: 48000, blockSize: 128 });
const keys = project.addChannel({ name: "Keys", instrument: wavetable() });
project.addTrack("Piano").use(keys);
export default project;
`;

async function capture(mode, narrow) {
  const name = mode + (narrow ? "-narrow" : "-desktop");
  const config = join(
    root,
    mode.startsWith("empty") ? "empty.json" : mode === "large" ? "large.json" : "generators.json",
  );
  const original = await readFile(config, "utf8");
  const result = spawnSync(join(app, "Helpers/node"), [join(cli, "dist/index.js"), "daw", entry, "--viewer", viewer], {
    cwd: root,
    env: {
      HOME: root,
      TMPDIR: root,
      PATH: "/usr/bin:/bin:/usr/sbin:/sbin",
      RUST_BACKTRACE: "1",
      OXITONE_MCP_CONFIG: config,
      OXITONE_NATIVE_PATH: join(app, "Resources/oxitone-native.node"),
      OXITONE_VST3_HOST_PATH: join(app, "Helpers/oxitone-vst3-host"),
      OXITONE_NO_UPDATE_CHECK: "1",
      OXITONE_PREVIEW_SIMULATED: "1",
      OXITONE_PREVIEW_CAPTURE_BACKGROUND: "1",
      OXITONE_PREVIEW_CAPTURE: join(output, name + ".png"),
      OXITONE_PREVIEW_CAPTURE_GENERATOR: mode,
      OXITONE_PREVIEW_APPEARANCE: narrow ? "light" : "dark",
      ...(narrow ? { OXITONE_PREVIEW_CAPTURE_PLUGIN_SIZE: "410x540" } : {}),
    },
    encoding: "utf8",
    timeout: 45000,
  });
  const log = result.stderr ?? "";
  await writeFile(join(output, name + ".log"), log);
  assert.equal(result.status, 0, result.error?.message ?? log.slice(-1700));
  assert.match(log, /Generator form verified · no jobs · unchanged project/);
  const { renderMs } = JSON.parse(log.match(/^Generator paint timings (.+)$/m)?.[1] ?? "null");
  assert(renderMs.count > 0 && renderMs.max > 0, "missing native generator paint");
  assert.match(log, /Preview capture saved/);
  assert.equal(await readFile(entry, "utf8"), source);
  assert.equal(await readFile(config, "utf8"), original);
  console.log(name, "verified");
}

try {
  await mkdir(output, { recursive: true });
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(join(cli, "node_modules/@oxitone/core"), join(root, "node_modules/@oxitone/core"), "dir");
  const manifest = JSON.parse(await readFile(resolve("plugins/ace-music-v1/oxitone-generators.json"), "utf8"));
  // Never direct a test to the user's local service.
  manifest.generators[0].transport.url = "http://127.0.0.1:1/mcp";
  await writeFile(join(root, "generators.json"), JSON.stringify(manifest));
  const large = structuredClone(manifest);
  large.generators[0].actions[0].fields = Array.from({ length: 32 }, (_, index) => ({
    id: "choice" + index,
    kind: "select",
    label: "Selector " + (index + 1),
    options: Array.from({ length: 64 }, (_, i) => "Option " + String(i + 1).padStart(2, "0")),
  }));
  await writeFile(join(root, "large.json"), JSON.stringify(large));
  await writeFile(join(root, "empty.json"), JSON.stringify({ formatVersion: 1, generators: [] }));
  await writeFile(entry, source);
  for (const mode of subset) {
    for (const narrow of [false, true]) await capture(mode, narrow);
  }
} finally {
  await rm(root, { recursive: true, force: true });
}
