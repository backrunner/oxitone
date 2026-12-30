/** Exercise the host's generic controls and parameter inspector with an actual dense descriptor. */
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { configureVst3Plugin } from "../../../packages/vst3/dist/index.js";
import { configurationFixture } from "../../vst3/transport-fixture.mjs";

const profile = process.argv.includes("--profile");
const armed = process.argv.includes("--armed");
assert(!(profile && armed));
const viewer = resolve(process.env.OXITONE_INSPECT_VIEWER ?? "target/release/Oxitone.app");
const app = join(viewer, "Contents");
const cli = join(app, "Resources/cli");
const hostPath = join(app, "Helpers/oxitone-vst3-host");
const output = resolve("target/inspect-panels");
await mkdir(output, { recursive: true });

async function fixture(root) {
  const source = {
    bundlePath: await configurationFixture(root),
    classId: "6E33225254224A00AA69301AF3187982",
    allowPlugins: "any",
  };
  const metadata = await configureVst3Plugin(source, {}, { hostPath });
  assert.equal(metadata.parameters.length, 4096);
  const registration = { registrationVersion: 1, source, helperPath: hostPath, metadata };
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(join(cli, "node_modules/@oxitone/core"), join(root, "node_modules/@oxitone/core"), "dir");
  await writeFile(join(root, "registration.json"), JSON.stringify(registration));
  const entry = join(root, "song.ts");
  await writeFile(
    entry,
    `import { Project, wavetable } from "@oxitone/core";
import registration from "./registration.json";
const project = new Project({ name: "Inspector", sampleRate: 48000, blockSize: 128 });
project.registerVst3(registration);
const channel = project.addChannel({ name: "Keys", instrument: wavetable() });
channel.addEffect({
  pluginId: "vst3.${source.classId.toLowerCase()}",
  pluginVersion: "0.0.0+${metadata.sha256}",
  parameters: { "4095": 0.375 },
  state: registration.metadata.configuration,
});
project.addTrack("Piano").use(channel);
export default project;
`,
  );
  return entry;
}

async function capture(entry, target, narrow) {
  const name = target + (narrow ? "-narrow" : "-desktop") + (profile ? "-profile" : armed ? "-armed" : "");
  const started = performance.now();
  const result = spawnSync(join(app, "Helpers/node"), [join(cli, "dist/index.js"), "daw", entry, "--viewer", viewer], {
    env: {
      ...process.env,
      OXITONE_NATIVE_PATH: join(app, "Resources/oxitone-native.node"),
      OXITONE_VST3_HOST_PATH: hostPath,
      OXITONE_NO_UPDATE_CHECK: "1",
      OXITONE_PREVIEW_SIMULATED: "1",
      OXITONE_PREVIEW_CAPTURE_BACKGROUND: "1",
      OXITONE_PREVIEW_CAPTURE: join(output, name + ".png"),
      OXITONE_PREVIEW_CAPTURE_BUILTIN: target,
      OXITONE_PREVIEW_CAPTURE_INSPECT: profile ? "profile" : armed ? "armed" : "1",
      OXITONE_PREVIEW_APPEARANCE: narrow ? "light" : "dark",
      ...(narrow ? { OXITONE_PREVIEW_CAPTURE_PLUGIN_SIZE: "410x540" } : {}),
    },
    timeout: 90000,
    encoding: "utf8",
    maxBuffer: 4 * 1024 * 1024,
  });
  const log = result.stderr ?? "";
  await writeFile(join(output, name + ".log"), log);
  assert.equal(result.status, 0, result.error?.message ?? log.slice(-1900));
  assert.match(log, /Preview capture saved/);
  if (!profile) assert.match(log, /Parameter browser verified/);
  const timing = JSON.parse(log.match(/Parameter layout timings (.+)/)?.[1] ?? "{}");
  assert(timing.count > 0 && Number.isFinite(timing.p95));
  const controls = log.match(/Parameter viewport · (\d+) declared · (\d+) controls/);
  if (target === "effect") {
    assert.equal(controls[1], "4096");
    if (!profile) {
      assert.ok(Number(controls[2]) > 0 && Number(controls[2]) < 48);
      if (armed) {
        assert.match(log, /Arm parameter · step 8/);
      } else {
        assert.match(log, /Arming verified by numeric ID/);
        assert.match(log, /Covered panel restored with keyboard focus/);
      }
    }
  }
  console.log(name, Math.round(performance.now() - started), "ms", controls[0], "CPU p95", timing.p95.toFixed(2), "ms");
}

const root = await mkdtemp(join(tmpdir(), "oxitone-inspect-"));
try {
  const entry = await fixture(root);
  await capture(entry, "effect", false);
  if (!profile) {
    await capture(entry, "effect", true);
    if (!armed) for (const narrow of [false, true]) await capture(entry, "instrument", narrow);
  }
} finally {
  await rm(root, { recursive: true, force: true });
}
