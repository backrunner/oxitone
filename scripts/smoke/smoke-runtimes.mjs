import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const packages = fileURLToPath(new URL("../../packages/", import.meta.url));
const cli = join(packages, "cli/dist/index.js");
const runner = new URL("../../packages/cli/dist/preview/runner.js", import.meta.url).href;
const commands = {
  node: [process.execPath],
  bun: ["bun", "run", "--bun"],
  deno: [
    "deno",
    "run",
    "--node-modules-dir=manual",
    "--no-lock",
    "--no-prompt",
    "--allow-read",
    "--allow-write",
    "--allow-env",
    "--allow-ffi",
    "--allow-run",
    "--allow-sys",
    "--deny-net",
  ],
};

function prepare(cwd, runtime) {
  const modules = join(cwd, "node_modules");
  mkdirSync(join(modules, "@oxitone"), { recursive: true });
  for (const [name, directory] of [
    ["oxitone", "sdk"],
    ["@oxitone/cli", "cli"],
    ["@oxitone/midi", "midi"],
    ["@oxitone/soundpacks", "soundpacks"],
    ["@oxitone/web", "web"],
  ]) {
    symlinkSync(join(packages, directory), join(modules, name), "dir");
  }
  writeFileSync(join(cwd, "package.json"), JSON.stringify({ type: "module" }));
  const dependency = join(modules, "voice");
  mkdirSync(dependency);
  writeFileSync(
    join(dependency, "package.json"),
    JSON.stringify({
      name: "voice",
      type: "module",
      exports: { bun: "./bun.ts", deno: "./deno.ts", default: "./node.ts" },
    }),
  );
  for (const host of Object.keys(commands))
    writeFileSync(
      join(dependency, `${host}.ts`),
      `export { pitch } from './pitch.js'; export const host: string = '${host}';`,
    );
  writeFileSync(
    join(dependency, "pitch.ts"),
    "import settings from 'voice-settings'; export const pitch: number = settings.pitch;",
  );
  const settings = join(modules, "voice-settings");
  mkdirSync(settings);
  writeFileSync(join(settings, "package.json"), JSON.stringify({ name: "voice-settings", main: "index.cjs" }));
  writeFileSync(join(settings, "index.cjs"), "const name = './settings'; module.exports = require(name + '.json');");
  writeFileSync(join(settings, "settings.json"), '{"pitch":65}');
  writeFileSync(
    join(cwd, "song.ts"),
    `
import { Project, chord, wavetable, PROTOCOL_VERSION } from "oxitone";
import { getProtocolVersion } from "${runtime === "deno" ? "npm:oxitone" : "oxitone"}";
import { pitch, host } from "voice";
if (host !== "${runtime}" || !process.versions[host]) throw Error("wrong runtime or package export: " + host);
if (globalThis.Deno?.permissions.querySync({name:"net"}).state === "granted") throw Error("worker gained network permission");
if (getProtocolVersion() !== PROTOCOL_VERSION) throw Error("worker loaded the wrong native protocol");
const project = new Project({ name: "Runtime phrase", seed: 7 });
const channel = project.addChannel({ instrument: wavetable() });
const root: number = pitch;
project.addTrack("Keys").use(channel).pattern(chord(root, "major")).at({ bar: 1 });
export default project;
`,
  );
  copyFileSync(new URL("./fixtures/runtime-consumer.mjs", import.meta.url), join(cwd, "consumer.mjs"));
}

const selected = process.argv.length > 2 ? process.argv.slice(2) : Object.keys(commands);
const root = realpathSync(mkdtempSync(join(tmpdir(), "oxitone runtimes-")));
let reference;
let starterWav;
let lastArchive;
try {
  for (const runtime of selected) {
    const [binary, ...flags] = commands[runtime];
    const cwd = join(root, runtime);
    mkdirSync(cwd);
    const run = (...args) => execFileSync(binary, [...flags, ...args], { cwd, stdio: "inherit", timeout: 60_000 });
    // Exercise the bundled SDK before any local package links exist.
    run(cli, "init", "starter");
    run(cli, "project", "check", "starter", "--json");
    run(cli, "render", "starter/src/song.ts", "starter.wav");
    const rendered = readFileSync(join(cwd, "starter.wav"));
    assert.equal(rendered.toString("ascii", 0, 4), "RIFF");
    if (starterWav) assert.deepEqual(rendered, starterWav);
    starterWav = rendered;
    // Each runtime writes a fresh solid archive and reads the previous runtime's output.
    const archive = join(cwd, "First light 夜.oxi");
    run(cli, "pack", "starter", "-o", archive);
    run(cli, "unpack", lastArchive ?? archive, "restored");
    for (const file of ["oxitone.json", "src/song.ts"])
      assert.deepEqual(readFileSync(join(cwd, "restored", file)), readFileSync(join(cwd, "starter", file)));
    run(cli, "render", archive, "single.wav");
    assert.deepEqual(readFileSync(join(cwd, "single.wav")), rendered);
    lastArchive = archive;
    prepare(cwd, runtime);
    run(cli, "build", "song.ts", "-o", "project.mjs");
    run("consumer.mjs", runtime, runner);
    if (runtime === "deno") {
      execFileSync(
        binary,
        [
          "run",
          "--node-modules-dir=manual",
          "--no-lock",
          "--no-prompt",
          "--allow-read",
          "--deny-env",
          "--deny-ffi",
          "-",
        ],
        {
          cwd,
          stdio: ["pipe", "inherit", "inherit"],
          timeout: 10_000,
          input: `import assert from "node:assert/strict";
import { Project, createEngine } from "oxitone";
assert.equal(new Project({name: "pure"}).snapshot().name, "pure");
assert.throws(() => createEngine({audioBackend: "simulated"}), {code: "AssetUnavailable", message: /--allow-ffi/});`,
        },
      );
    }
    run(cli, "export-midi", "saved", "cli.mid");
    run(cli, "render", "saved", "cli.wav");
    const midi = readFileSync(join(cwd, "sdk.mid"));
    const wav = readFileSync(join(cwd, "cli.wav"));
    assert.deepEqual(midi, readFileSync(join(cwd, "cli.mid")));
    assert.equal(wav.toString("ascii", 0, 4), "RIFF");
    if (reference) {
      assert.deepEqual(midi, reference.midi);
      assert.deepEqual(wav, reference.wav);
    }
    reference = { midi, wav };
  }
} finally {
  rmSync(root, { recursive: true, force: true });
}
